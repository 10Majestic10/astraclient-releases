//! Modrinth browser: search mods, resource packs, shaders and datapacks, filtered by the
//! instance's Minecraft version and loader, and install them with their required dependencies.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use astra_core::Paths;
use astra_core::instance::content::{self, Kind};
use astra_core::instance::{Instance, Loader};
use astra_core::modrinth::{self, Hit, Page, Plan, Query, Sort};
use futures::SinkExt;
use iced::widget::{Space, column, container, image, pick_list, row, scrollable, text, text_input};
use iced::{Center, Element, Fill, Length, Task};

use super::detail::kind_icon;
use super::ui;
use crate::icon::{Icon, icon};
use crate::theme::{self, color, size, space};
use crate::widget;

const DEBOUNCE: Duration = Duration::from_millis(300);

#[derive(Debug, Clone)]
pub enum Message {
    Kind(Kind),
    Text(String),
    Search(u64),
    Results(u64, bool, Result<Page, String>),
    More,
    Sort(Sort),
    MatchVersion(bool),
    MatchLoader(bool),
    World(String),
    Icon(String, Option<image::Handle>),
    Installed(Kind, HashSet<String>),
    Install(String),
    Planned(String, Result<Plan, String>),
    /// `true`: replace installed dependencies that do not fit.
    ConfirmInstall(bool),
    CancelInstall,
    Progress(String, f32),
    InstallDone(String, Result<(), String>),
    Close,
}

#[derive(Debug, Clone, PartialEq)]
enum Results {
    Loading,
    Ready(Vec<Hit>, usize),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
enum Install {
    Planning,
    Installing(f32),
    Failed(String),
}

pub struct Browser {
    instance: Instance,
    kind: Kind,
    text: String,
    sort: Sort,
    match_version: bool,
    match_loader: bool,
    worlds: Vec<String>,
    world: Option<String>,
    results: Results,
    loading_more: bool,
    generation: u64,
    icons: HashMap<String, image::Handle>,
    installed: HashSet<String>,
    installing: HashMap<String, Install>,
    confirm: Option<(String, Plan)>,
    cache_dir: PathBuf,
}

impl Browser {
    pub fn new(inst: &Instance, kind: Kind, paths: &Paths) -> (Self, Task<Message>) {
        let worlds = content::worlds(&inst.game_dir());
        let mut b = Self {
            instance: inst.clone(),
            kind,
            text: String::new(),
            sort: Sort::Relevance,
            match_version: true,
            match_loader: true,
            world: worlds.first().cloned(),
            worlds,
            results: Results::Loading,
            loading_more: false,
            generation: 0,
            icons: HashMap::new(),
            installed: HashSet::new(),
            installing: HashMap::new(),
            confirm: None,
            cache_dir: paths.cache_dir(),
        };
        let task = Task::batch([b.search(false), b.scan_installed()]);
        (b, task)
    }

    fn supported(&self) -> bool {
        match self.kind {
            Kind::Mod => self.instance.config.loader != Loader::Vanilla,
            Kind::Shader => matches!(
                self.instance.config.loader,
                Loader::Fabric | Loader::Quilt | Loader::NeoForge
            ),
            Kind::Datapack => !self.worlds.is_empty(),
            Kind::ResourcePack => true,
        }
    }

    fn query(&self, offset: usize) -> Query {
        Query {
            kind: self.kind,
            text: self.text.clone(),
            minecraft: self
                .match_version
                .then(|| self.instance.config.minecraft.clone()),
            loader: self.match_loader.then_some(self.instance.config.loader),
            sort: self.sort,
            offset,
            category: None,
        }
    }

    fn search(&mut self, more: bool) -> Task<Message> {
        if !self.supported() {
            return Task::none();
        }
        self.generation += 1;
        let generation = self.generation;
        let offset = match (&self.results, more) {
            (Results::Ready(hits, _), true) => hits.len(),
            _ => 0,
        };
        if more {
            self.loading_more = true;
        } else {
            self.results = Results::Loading;
        }
        let q = self.query(offset);
        Task::perform(async move { modrinth::search(&q).await }, move |r| {
            Message::Results(generation, more, r)
        })
    }

    fn scan_installed(&self) -> Task<Message> {
        let (dir, kind) = (self.instance.game_dir(), self.kind);
        Task::perform(
            async move {
                modrinth::installed(&dir, &[kind])
                    .await
                    .map(|m| m.into_keys().collect())
                    .unwrap_or_default()
            },
            move |set| Message::Installed(kind, set),
        )
    }

    fn fetch_icons(&self, hits: &[Hit]) -> Task<Message> {
        Task::batch(
            hits.iter()
                .filter_map(|h| h.icon_url.clone())
                .filter(|u| !self.icons.contains_key(u))
                .map(|url| {
                    let cache = self.cache_dir.clone();
                    Task::perform(
                        async move {
                            let icon = modrinth::icon(&url, &cache)
                                .await
                                .and_then(|b| crate::widget::thumbnail(&b, 96));
                            (url, icon)
                        },
                        |(u, b)| Message::Icon(u, b),
                    )
                }),
        )
    }

    fn install(&mut self, project: String, plan: Plan, replace: bool) -> Task<Message> {
        self.installing
            .insert(project.clone(), Install::Installing(0.0));
        let dir = self.instance.game_dir();
        let world = (self.kind == Kind::Datapack)
            .then(|| self.world.clone())
            .flatten();
        Task::run(
            iced::stream::channel(
                16,
                async move |mut tx: futures::channel::mpsc::Sender<Message>| {
                    let progress = tx.clone();
                    let pid = project.clone();
                    let report = move |done: u64, total: u64| {
                        if total > 0 {
                            let _ = progress.clone().try_send(Message::Progress(
                                pid.clone(),
                                done as f32 / total as f32,
                            ));
                        }
                    };
                    let result =
                        modrinth::install(&plan, &dir, world.as_deref(), replace, &report).await;
                    let _ = tx.send(Message::InstallDone(project, result)).await;
                },
            ),
            std::convert::identity,
        )
    }

    /// Returns `true` when files in the instance changed.
    pub fn update(&mut self, message: Message, _paths: &Paths) -> (Task<Message>, bool) {
        match message {
            Message::Kind(k) => {
                if k != self.kind {
                    self.kind = k;
                    self.installed.clear();
                    return (
                        Task::batch([self.search(false), self.scan_installed()]),
                        false,
                    );
                }
            }
            Message::Text(t) => {
                self.text = t;
                self.generation += 1;
                let generation = self.generation;
                return (
                    Task::perform(tokio::time::sleep(DEBOUNCE), move |()| {
                        Message::Search(generation)
                    }),
                    false,
                );
            }
            Message::Search(generation) => {
                if generation == self.generation {
                    return (self.search(false), false);
                }
            }
            Message::Results(generation, more, result) => {
                if generation != self.generation {
                    return (Task::none(), false);
                }
                self.loading_more = false;
                match result {
                    Ok(page) => {
                        let icons = self.fetch_icons(&page.hits);
                        if more && let Results::Ready(hits, total) = &mut self.results {
                            hits.extend(page.hits);
                            *total = page.total;
                        } else {
                            self.results = Results::Ready(page.hits, page.total);
                        }
                        return (icons, false);
                    }
                    Err(e) => {
                        tracing::warn!("modrinth search failed: {e}");
                        self.results = Results::Failed(e);
                    }
                }
            }
            Message::More => return (self.search(true), false),
            Message::Sort(s) => {
                self.sort = s;
                return (self.search(false), false);
            }
            Message::MatchVersion(on) => {
                self.match_version = on;
                return (self.search(false), false);
            }
            Message::MatchLoader(on) => {
                self.match_loader = on;
                return (self.search(false), false);
            }
            Message::World(w) => self.world = Some(w),
            Message::Icon(url, Some(handle)) => {
                self.icons.insert(url, handle);
            }
            Message::Icon(..) => {}
            Message::Installed(kind, set) => {
                if kind == self.kind {
                    self.installed.extend(set);
                }
            }
            Message::Install(project) => {
                self.installing.insert(project.clone(), Install::Planning);
                let (kind, cfg, dir) = (
                    self.kind,
                    self.instance.config.clone(),
                    self.instance.game_dir(),
                );
                let pid = project.clone();
                return (
                    Task::perform(
                        async move {
                            // What is installed right now, mods included (dependencies are mods).
                            let installed = modrinth::installed(&dir, &[Kind::Mod, kind]).await?;
                            modrinth::plan(&pid, kind, &cfg, &installed).await
                        },
                        move |r| Message::Planned(project.clone(), r),
                    ),
                    false,
                );
            }
            Message::Planned(project, Ok(plan)) => {
                // Nothing to decide (dependencies already installed): no question.
                if plan.is_simple() {
                    return (self.install(project, plan, false), false);
                }
                self.installing.remove(&project);
                self.confirm = Some((project, plan));
            }
            Message::Planned(project, Err(e)) => {
                self.installing.insert(project, Install::Failed(e));
            }
            Message::ConfirmInstall(replace) => {
                if let Some((project, plan)) = self.confirm.take() {
                    return (self.install(project, plan, replace), false);
                }
            }
            Message::CancelInstall => self.confirm = None,
            Message::Progress(project, f) => {
                self.installing.insert(project, Install::Installing(f));
            }
            Message::InstallDone(project, Ok(())) => {
                self.installing.remove(&project);
                self.installed.insert(project);
                return (self.scan_installed(), true);
            }
            Message::InstallDone(project, Err(e)) => {
                self.installing.insert(project, Install::Failed(e));
            }
            Message::Close => {}
        }
        (Task::none(), false)
    }

    pub fn view(&self) -> Element<'_, Message> {
        let cfg = &self.instance.config;
        let header = ui::header(
            "Inhalte hinzufügen",
            Some(format!(
                "Für {} · {} · Minecraft {}",
                cfg.name,
                cfg.loader.label(),
                cfg.minecraft
            )),
            None,
            Message::Close,
        );
        if let Some((_, plan)) = &self.confirm {
            return container(
                column![
                    header,
                    ui::plan_review(plan, Message::CancelInstall, Message::ConfirmInstall)
                ]
                .spacing(space::XL),
            )
            .padding(space::XXL)
            .into();
        }

        let tabs = ui::segments(
            Kind::ALL
                .iter()
                .map(|&k| {
                    (
                        k.label().to_string(),
                        k == self.kind,
                        Some(Message::Kind(k)),
                    )
                })
                .collect(),
        );
        let search = row![
            text_input(
                &format!("{} auf Modrinth suchen", self.kind.label()),
                &self.text
            )
            .on_input(Message::Text)
            .padding(10)
            .size(size::BODY)
            .style(theme::input)
            .width(Fill),
            pick_list(Sort::ALL, Some(self.sort), Message::Sort)
                .padding(10)
                .text_size(size::SMALL)
                .style(theme::select)
                .menu_style(theme::select_menu),
        ]
        .spacing(space::SM)
        .align_y(Center);

        let mut filters = row![
            text("Filter").size(size::CAPTION).color(color::TEXT_MUTED),
            ui::chip(
                format!("Minecraft {}", cfg.minecraft),
                self.match_version,
                Message::MatchVersion(!self.match_version)
            ),
        ]
        .spacing(space::SM)
        .align_y(Center);
        let loader_chip = match self.kind {
            Kind::Mod if cfg.loader != Loader::Vanilla => Some(cfg.loader.label().to_string()),
            Kind::Shader if self.supported() => Some("Iris".to_string()),
            _ => None,
        };
        if let Some(label) = loader_chip {
            filters = filters.push(ui::chip(
                label,
                self.match_loader,
                Message::MatchLoader(!self.match_loader),
            ));
        }
        if self.kind == Kind::Datapack && !self.worlds.is_empty() {
            filters = filters.push(Space::new().width(Fill)).push(
                row![
                    text("Welt").size(size::CAPTION).color(color::TEXT_MUTED),
                    pick_list(self.worlds.clone(), self.world.clone(), Message::World)
                        .padding([6.0, 10.0])
                        .text_size(size::SMALL)
                        .style(theme::select)
                        .menu_style(theme::select_menu),
                ]
                .spacing(space::SM)
                .align_y(Center),
            );
        }

        column![
            container(column![header, tabs, search, filters].spacing(space::LG)).padding(
                iced::Padding {
                    top: space::XXL,
                    right: space::XXL,
                    bottom: 0.0,
                    left: space::XXL
                }
            ),
            scrollable(container(self.results_view()).padding([0.0, space::XXL]))
                .height(Length::Fixed(440.0)),
            Space::new().height(space::LG),
        ]
        .spacing(space::LG)
        .into()
    }

    fn results_view(&self) -> Element<'_, Message> {
        if !self.supported() {
            let (title, body) = match self.kind {
                Kind::Mod => (
                    "Vanilla unterstützt keine Mods",
                    "Wähle in den Einstellungen der Instanz einen Modloader.",
                ),
                Kind::Shader => (
                    "Shader brauchen Iris",
                    "Iris gibt es für Fabric, Quilt und NeoForge. Ändere den Modloader in den Einstellungen.",
                ),
                _ => (
                    "Noch keine Welt",
                    "Datapacks gehören zu einer Welt. Erstelle im Spiel zuerst eine Welt.",
                ),
            };
            return widget::state_card(kind_icon(self.kind), color::ACCENT, title, body, None);
        }
        match &self.results {
            Results::Loading => column((0..5).map(|_| ui::skeleton_hit()))
                .spacing(space::SM)
                .into(),
            Results::Failed(_) => widget::state_card(
                Icon::WifiOff,
                color::WARN,
                "Modrinth nicht erreichbar",
                "Die Suche konnte nicht geladen werden. Prüfe deine Internetverbindung.",
                Some((
                    Icon::Refresh,
                    "Erneut versuchen",
                    Message::Search(self.generation),
                )),
            ),
            Results::Ready(hits, _) if hits.is_empty() => {
                let action = self.match_version.then_some((
                    Icon::Search,
                    "Ohne Versionsfilter suchen",
                    Message::MatchVersion(false),
                ));
                widget::state_card(
                    Icon::Search,
                    color::ACCENT,
                    "Keine Treffer",
                    "Versuche einen anderen Suchbegriff oder lockere die Filter.",
                    action,
                )
            }
            Results::Ready(hits, total) => {
                let mut list = column(hits.iter().map(|h| self.hit(h))).spacing(space::SM);
                if hits.len() < *total {
                    list = list.push(
                        container(ui::secondary(
                            None,
                            if self.loading_more {
                                "Wird geladen …"
                            } else {
                                "Mehr laden"
                            },
                            (!self.loading_more).then_some(Message::More),
                        ))
                        .center_x(Fill)
                        .padding(space::SM),
                    );
                }
                list.into()
            }
        }
    }

    fn hit<'a>(&'a self, h: &'a Hit) -> Element<'a, Message> {
        let thumb: Element<'a, Message> = match h.icon_url.as_ref().and_then(|u| self.icons.get(u))
        {
            Some(handle) => image(handle.clone())
                .width(48)
                .height(48)
                .border_radius(10.0)
                .into(),
            None => container(icon(kind_icon(self.kind), 20.0, color::TEXT_MUTED))
                .center(48)
                .style(theme::icon_tile)
                .into(),
        };
        let action: Element<'a, Message> = if self.installed.contains(&h.project_id) {
            row![
                icon(Icon::Check, 16.0, color::OK),
                text("Installiert").size(size::SMALL).color(color::OK)
            ]
            .spacing(6)
            .align_y(Center)
            .into()
        } else {
            match self.installing.get(&h.project_id) {
                Some(Install::Planning) => ui::status("Wird geprüft …"),
                Some(Install::Installing(f)) => {
                    ui::status(format!("Wird installiert … {:.0} %", f * 100.0))
                }
                Some(Install::Failed(e)) => column![
                    ui::action(
                        Icon::Download,
                        "Erneut",
                        Some(Message::Install(h.project_id.clone()))
                    ),
                    text(e.as_str())
                        .size(size::CAPTION)
                        .color(color::ERROR)
                        .width(200),
                ]
                .spacing(4)
                .align_x(iced::alignment::Horizontal::Right)
                .into(),
                None => ui::action(
                    Icon::Download,
                    "Installieren",
                    Some(Message::Install(h.project_id.clone())),
                ),
            }
        };
        container(
            row![
                thumb,
                column![
                    row![
                        text(h.title.as_str())
                            .size(size::BODY)
                            .font(theme::FONT_SEMIBOLD),
                        text(format!("von {}", h.author))
                            .size(size::CAPTION)
                            .color(color::TEXT_MUTED),
                    ]
                    .spacing(space::SM)
                    .align_y(Center),
                    text(clip(&h.description, 160))
                        .size(size::SMALL)
                        .color(color::TEXT_SECONDARY),
                    row![
                        icon(Icon::Download, 12.0, color::TEXT_MUTED),
                        text(downloads(h.downloads))
                            .size(size::CAPTION)
                            .color(color::TEXT_MUTED)
                    ]
                    .spacing(4)
                    .align_y(Center),
                ]
                .spacing(4)
                .width(Fill),
                action,
            ]
            .spacing(space::MD)
            .align_y(Center),
        )
        .padding(space::MD)
        .style(theme::card)
        .into()
    }
}

pub(crate) fn clip(s: &str, max: usize) -> String {
    if s.chars().count() > max {
        format!("{} …", s.chars().take(max).collect::<String>().trim_end())
    } else {
        s.to_owned()
    }
}

/// "1,2 Mio. Downloads", "12.345 Downloads".
pub(crate) fn downloads(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1} Mio. Downloads", n as f64 / 1e6)
            .replace('.', ",")
            .replace(",0 ", " ")
            .replacen("Mio,", "Mio.", 1)
    } else {
        let s = n.to_string();
        let mut out = String::new();
        for (i, c) in s.chars().enumerate() {
            if i > 0 && (s.len() - i).is_multiple_of(3) {
                out.push('.');
            }
            out.push(c);
        }
        format!("{out} Downloads")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_counts_are_german() {
        assert_eq!(downloads(12_345), "12.345 Downloads");
        assert_eq!(downloads(999), "999 Downloads");
        assert_eq!(downloads(1_250_000), "1,2 Mio. Downloads");
        assert_eq!(downloads(3_000_000), "3 Mio. Downloads");
    }
}
