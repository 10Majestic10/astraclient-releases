//! Instance view: header with play/settings, launch errors, and the installed content in four
//! categories (Mods, Resourcepacks, Shader, Datapacks) with enable/disable and remove.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use astra_core::Paths;
use astra_core::instance::content::{self, Item, Kind};
use astra_core::instance::{Instance, InstanceConfig, Loader};
use astra_core::modrinth;
use iced::widget::{
    Space, button, column, container, image, row, scrollable, text, text_input, toggler,
};
use iced::{Center, Element, Fill, Task};

use super::{Message as Parent, State, ui};
use crate::icon::{Icon, icon};
use crate::model::{Account, Model};
use crate::theme::{self, color, size, space};
use crate::widget;

#[derive(Debug, Clone)]
pub enum Message {
    Tab(Kind),
    Loaded(
        u64,
        HashMap<Kind, Vec<(Item, Option<image::Handle>)>>,
        Vec<String>,
    ),
    Filter(String),
    Toggle(Item, bool),
    AskRemove(Item),
    CancelRemove,
    ConfirmRemove,
    Done(Result<(), String>),
    Settings,
    Browse,
    InstallIris,
    IrisInstalled(Result<(), String>),
    Updates(u64, Result<Vec<modrinth::Update>, String>),
    Update(PathBuf),
    UpdateAll,
    Updated(Vec<PathBuf>, Result<(), String>),
}

pub enum Action {
    Settings,
    Browse(Kind),
    /// Files changed: refresh the instance list (mod counts).
    Changed,
    Toast(&'static str, String),
    Notice(&'static str, String),
}

struct Row {
    item: Item,
    icon: Option<image::Handle>,
}

pub struct Detail {
    pub id: String,
    game_dir: PathBuf,
    loader: Loader,
    config: InstanceConfig,
    tab: Kind,
    items: Option<HashMap<Kind, Vec<Row>>>,
    worlds: Vec<String>,
    filter: String,
    confirm: Option<Item>,
    installing_iris: bool,
    /// Newer compatible versions of installed mods, by file.
    updates: HashMap<PathBuf, modrinth::Update>,
    updating: HashSet<PathBuf>,
    /// Drops scan results that arrive after a newer scan was started.
    generation: u64,
}

impl Detail {
    pub fn new(inst: &Instance) -> (Self, Task<Message>) {
        let mut d = Self {
            id: inst.id.clone(),
            game_dir: inst.game_dir(),
            loader: inst.config.loader,
            config: inst.config.clone(),
            tab: Kind::Mod,
            items: None,
            worlds: Vec::new(),
            filter: String::new(),
            confirm: None,
            installing_iris: false,
            updates: HashMap::new(),
            updating: HashSet::new(),
            generation: 0,
        };
        let task = d.refresh();
        (d, task)
    }

    /// Rescans all categories off the UI thread.
    pub fn refresh(&mut self) -> Task<Message> {
        self.generation += 1;
        let (generation, dir) = (self.generation, self.game_dir.clone());
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let items = Kind::ALL
                        .iter()
                        .map(|&k| {
                            // Icons shrunk here, off the UI thread (jar icons are often 512 px).
                            let list = content::scan(&dir, k)
                                .into_iter()
                                .map(|i| {
                                    let icon = i
                                        .icon
                                        .as_deref()
                                        .and_then(|b| crate::widget::thumbnail(b, 80));
                                    (i, icon)
                                })
                                .collect();
                            (k, list)
                        })
                        .collect();
                    (items, content::worlds(&dir))
                })
                .await
                .unwrap_or_default()
            },
            move |(items, worlds)| Message::Loaded(generation, items, worlds),
        )
    }

    /// Asks Modrinth for newer versions of the installed mods (exactly this version + loader).
    fn check_updates(&self) -> Task<Message> {
        if self.loader == Loader::Vanilla {
            return Task::none();
        }
        let (generation, dir, cfg) = (self.generation, self.game_dir.clone(), self.config.clone());
        Task::perform(
            async move { modrinth::updates(&dir, &cfg).await },
            move |r| Message::Updates(generation, r),
        )
    }

    /// Applies updates one after another (they may share dependencies).
    fn run_updates(&mut self, updates: Vec<modrinth::Update>) -> Task<Message> {
        if updates.is_empty() {
            return Task::none();
        }
        let paths: Vec<PathBuf> = updates.iter().map(|u| u.installed.path.clone()).collect();
        self.updating.extend(paths.iter().cloned());
        let (dir, cfg) = (self.game_dir.clone(), self.config.clone());
        Task::perform(
            async move {
                for u in &updates {
                    modrinth::apply_update(u, &dir, &cfg, &|_, _| {}).await?;
                }
                Ok(())
            },
            move |r| Message::Updated(paths.clone(), r),
        )
    }

    /// Picks up changed settings (loader, version) after the list was reloaded.
    pub fn sync(&mut self, inst: &Instance) {
        self.loader = inst.config.loader;
        self.config = inst.config.clone();
    }

    /// Closes the innermost thing; `false` if there was nothing (then the view itself closes).
    pub fn escape(&mut self) -> bool {
        self.confirm.take().is_some()
    }

    pub fn update(&mut self, message: Message, _paths: &Paths) -> (Task<Message>, Option<Action>) {
        match message {
            Message::Tab(k) => {
                self.tab = k;
                self.filter.clear();
            }
            Message::Loaded(generation, items, worlds) => {
                if generation == self.generation {
                    self.worlds = worlds;
                    self.items = Some(
                        items
                            .into_iter()
                            .map(|(k, list)| {
                                let rows = list
                                    .into_iter()
                                    .map(|(item, icon)| Row { icon, item })
                                    .collect();
                                (k, rows)
                            })
                            .collect(),
                    );
                    return (self.check_updates(), None);
                }
            }
            Message::Updates(generation, result) => {
                if generation == self.generation {
                    match result {
                        Ok(list) => {
                            self.updates = list
                                .into_iter()
                                .map(|u| (u.installed.path.clone(), u))
                                .collect();
                        }
                        // Offline or Modrinth down: simply no update hints.
                        Err(e) => tracing::warn!("update check failed: {e}"),
                    }
                }
            }
            Message::Update(path) => {
                let Some(u) = self.updates.get(&path).cloned() else {
                    return (Task::none(), None);
                };
                return (self.run_updates(vec![u]), None);
            }
            Message::UpdateAll => {
                let all: Vec<modrinth::Update> = self
                    .updates
                    .values()
                    .filter(|u| !self.updating.contains(&u.installed.path))
                    .cloned()
                    .collect();
                return (self.run_updates(all), None);
            }
            Message::Updated(paths, result) => {
                for p in &paths {
                    self.updating.remove(p);
                }
                let action = match result {
                    Ok(()) => Action::Notice(
                        if paths.len() == 1 {
                            "Mod aktualisiert"
                        } else {
                            "Mods aktualisiert"
                        },
                        String::new(),
                    ),
                    Err(e) => Action::Toast("Update fehlgeschlagen", e),
                };
                return (self.refresh(), Some(action));
            }
            Message::Filter(f) => self.filter = f,
            Message::Toggle(item, on) => {
                let task = Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            content::set_enabled(&item, on).map_err(|e| e.to_string())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::Done,
                );
                return (task, None);
            }
            Message::AskRemove(item) => self.confirm = Some(item),
            Message::CancelRemove => self.confirm = None,
            Message::ConfirmRemove => {
                let Some(item) = self.confirm.take() else {
                    return (Task::none(), None);
                };
                let task = Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            content::remove(&item).map_err(|e| e.to_string())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::Done,
                );
                return (task, None);
            }
            Message::Done(result) => {
                let action = match result {
                    Ok(()) => Action::Changed,
                    Err(e) => Action::Toast(
                        "Änderung nicht möglich",
                        format!(
                            "Die Datei konnte nicht geändert werden ({e}). Läuft das Spiel noch?"
                        ),
                    ),
                };
                return (self.refresh(), Some(action));
            }
            Message::Settings => return (Task::none(), Some(Action::Settings)),
            Message::Browse => return (Task::none(), Some(Action::Browse(self.tab))),
            Message::InstallIris => {
                self.installing_iris = true;
                let (dir, cfg) = (self.game_dir.clone(), self.config.clone());
                let task = Task::perform(
                    async move {
                        let installed = modrinth::installed(&dir, &[Kind::Mod]).await?;
                        let plan =
                            modrinth::plan(modrinth::IRIS, Kind::Mod, &cfg, &installed).await?;
                        modrinth::install(&plan, &dir, None, true, &|_, _| {}).await
                    },
                    Message::IrisInstalled,
                );
                return (task, None);
            }
            Message::IrisInstalled(result) => {
                self.installing_iris = false;
                let action = match result {
                    Ok(()) => Action::Changed,
                    Err(e) => Action::Toast("Iris nicht installiert", e),
                };
                return (self.refresh(), Some(action));
            }
        }
        (Task::none(), None)
    }

    fn iris_installed(&self) -> bool {
        self.rows(Kind::Mod).iter().any(|r| {
            r.item.enabled
                && (r.item.name.eq_ignore_ascii_case("iris")
                    || r.item.file_name.to_lowercase().starts_with("iris"))
        })
    }

    fn rows(&self, kind: Kind) -> &[Row] {
        self.items
            .as_ref()
            .and_then(|m| m.get(&kind))
            .map_or(&[], Vec::as_slice)
    }

    pub fn view<'a>(
        &'a self,
        inst: &'a Instance,
        model: &'a Model,
        state: &'a State,
    ) -> Element<'a, Parent> {
        let cfg = &inst.config;
        let wrap = |m: Message| Parent::Detail(m);
        let back = button(
            row![
                icon(Icon::ArrowLeft, 16.0, color::TEXT_SECONDARY),
                text("Profile")
                    .size(size::SMALL)
                    .color(color::TEXT_SECONDARY)
            ]
            .spacing(6)
            .align_y(Center),
        )
        .padding([6.0, space::SM])
        .style(theme::ghost)
        .on_press(Parent::Back);

        let loader = match (&cfg.loader, &cfg.loader_version) {
            (Loader::Vanilla, _) => "Vanilla".to_string(),
            (l, Some(v)) => format!("{} {v}", l.label()),
            (l, None) => l.label().to_string(),
        };
        let mut facts = Vec::new();
        if cfg.loader != Loader::Vanilla {
            facts.push(match inst.mods {
                1 => "1 Mod".to_string(),
                n => format!("{n} Mods"),
            });
        }
        facts.push(cfg.last_played.map_or("Noch nicht gespielt".into(), |t| {
            format!("Gespielt {}", super::list::ago(t))
        }));
        if cfg.play_seconds >= 60 {
            facts.push(format!("{} Spielzeit", duration(cfg.play_seconds)));
        }

        let signed_in = matches!(model.account, Account::SignedIn { .. });
        let play = ui::play_button(
            state.job(&inst.id),
            signed_in,
            Parent::Play(inst.id.clone()),
            Parent::Play(inst.id.clone()),
        );
        let head = row![
            ui::thumb(&inst.id, 64.0),
            column![
                text(cfg.name.as_str())
                    .size(size::SECTION)
                    .font(theme::FONT_SEMIBOLD),
                row![
                    ui::meta_chip(format!("Minecraft {}", cfg.minecraft), color::ACCENT),
                    ui::meta_chip(loader, color::ACCENT),
                ]
                .spacing(space::SM),
                text(facts.join("  ·  "))
                    .size(size::SMALL)
                    .color(color::TEXT_SECONDARY),
            ]
            .spacing(space::SM)
            .width(Fill),
            ui::icon_button(
                Icon::FolderOpen,
                "Ordner öffnen",
                Parent::OpenPath(inst.game_dir())
            ),
            ui::secondary(
                Some(Icon::Settings),
                "Einstellungen",
                Some(wrap(Message::Settings))
            ),
            play,
        ]
        .spacing(space::LG)
        .align_y(Center);

        let mut page = column![back, head].spacing(space::XL);
        if let Some(error) = state.errors.get(&inst.id) {
            page = page.push(ui::launch_error(
                error,
                Parent::DismissError(inst.id.clone()),
                error.log.clone().map(Parent::OpenPath),
            ));
        }

        let tabs = ui::segments(
            Kind::ALL
                .iter()
                .map(|&k| {
                    let label = match self.items.as_ref() {
                        Some(_) => tab_label(k, self.rows(k).len()),
                        None => k.label().to_string(),
                    };
                    (label, k == self.tab, Some(wrap(Message::Tab(k))))
                })
                .collect(),
        );
        let can_add = self.can_add();
        let toolbar = row![
            container(tabs).width(iced::Length::FillPortion(3)),
            text_input("In der Liste suchen", &self.filter)
                .on_input(|f| Parent::Detail(Message::Filter(f)))
                .padding(9)
                .size(size::SMALL)
                .width(iced::Length::FillPortion(2))
                .style(theme::input),
            ui::action(
                Icon::Plus,
                add_label(self.tab),
                can_add.then_some(wrap(Message::Browse))
            ),
        ]
        .spacing(space::MD)
        .align_y(Center);
        page = page.push(toolbar);
        let pending = self
            .updates
            .keys()
            .filter(|p| !self.updating.contains(*p))
            .count();
        if self.tab == Kind::Mod && pending > 0 {
            page = page.push(
                container(
                    row![
                        icon(Icon::Update, size::ICON, color::ACCENT),
                        text(match pending {
                            1 => "Für 1 Mod gibt es ein Update.".to_string(),
                            n => format!("Für {n} Mods gibt es Updates."),
                        })
                        .size(size::SMALL)
                        .width(Fill),
                        ui::secondary(
                            Some(Icon::Update),
                            "Alle aktualisieren",
                            Some(wrap(Message::UpdateAll))
                        ),
                    ]
                    .spacing(space::MD)
                    .align_y(Center),
                )
                .padding([space::SM, space::MD])
                .style(theme::card),
            );
        }

        page = page.push(self.list(state));
        scrollable(
            container(page.max_width(1040))
                .center_x(Fill)
                .padding([space::XXL, space::XXL]),
        )
        .height(Fill)
        .into()
    }

    fn can_add(&self) -> bool {
        match self.tab {
            Kind::Mod => self.loader != Loader::Vanilla,
            Kind::Shader => matches!(
                self.loader,
                Loader::Fabric | Loader::Quilt | Loader::NeoForge
            ),
            Kind::Datapack => !self.worlds.is_empty(),
            Kind::ResourcePack => true,
        }
    }

    fn list<'a>(&'a self, _state: &'a State) -> Element<'a, Parent> {
        let wrap = |m: Message| Parent::Detail(m);
        let Some(_) = &self.items else {
            return container(
                column((0..4).map(|_| {
                    row![
                        widget::skeleton(36, 36, 8.0, 0.3),
                        column![
                            widget::skeleton(180, 12, 6.0, 0.3),
                            widget::skeleton(120, 10, 6.0, 0.3)
                        ]
                        .spacing(6)
                    ]
                    .spacing(space::MD)
                    .into()
                }))
                .spacing(space::LG),
            )
            .padding(space::LG)
            .width(Fill)
            .style(theme::card)
            .into();
        };
        // Category-specific explanations instead of an empty list.
        type Blocker<'b> = (Icon, &'b str, String, Option<(Icon, &'b str, Parent)>);
        let blocker: Option<Blocker<'_>> = match self.tab {
            Kind::Mod if self.loader == Loader::Vanilla => Some((
                Icon::Package,
                "Vanilla unterstützt keine Mods",
                "Wechsle in den Einstellungen zu Fabric, Forge, NeoForge oder Quilt.".into(),
                Some((Icon::Settings, "Einstellungen", wrap(Message::Settings))),
            )),
            Kind::Shader if self.loader == Loader::Vanilla || self.loader == Loader::Forge => Some((
                Icon::Sparkles,
                "Shader brauchen Iris",
                format!(
                    "Iris gibt es für Fabric, Quilt und NeoForge – nicht für {}. Ändere den Modloader in den Einstellungen.",
                    self.loader.label()
                ),
                Some((Icon::Settings, "Einstellungen", wrap(Message::Settings))),
            )),
            Kind::Datapack if self.worlds.is_empty() => Some((
                Icon::Database,
                "Noch keine Welt",
                "Datapacks gehören zu einer Welt. Starte das Spiel und erstelle eine Welt, dann kannst du hier Datapacks hinzufügen.".into(),
                None,
            )),
            _ => None,
        };
        if let Some((i, title, body, action)) = blocker {
            return state_card(i, title, body, action);
        }
        let mut col = column![].spacing(2);
        if self.tab == Kind::Shader && !self.iris_installed() {
            col = col.push(
                container(
                    row![
                        icon(Icon::Sparkles, size::ICON, color::WARN),
                        column![
                            text("Iris fehlt")
                                .size(size::SMALL)
                                .font(theme::FONT_SEMIBOLD),
                            text("Shader-Pakete laufen nur mit dem Mod Iris (inklusive Sodium).")
                                .size(size::SMALL)
                                .color(color::TEXT_SECONDARY),
                        ]
                        .spacing(2)
                        .width(Fill),
                        ui::action(
                            Icon::Download,
                            if self.installing_iris {
                                "Wird installiert …"
                            } else {
                                "Iris installieren"
                            },
                            (!self.installing_iris).then_some(wrap(Message::InstallIris)),
                        ),
                    ]
                    .spacing(space::MD)
                    .align_y(Center),
                )
                .padding(space::MD)
                .style(theme::card),
            );
            col = col.push(Space::new().height(space::SM));
        }
        let needle = self.filter.to_lowercase();
        let rows: Vec<&Row> = self
            .rows(self.tab)
            .iter()
            .filter(|r| {
                needle.is_empty()
                    || r.item.name.to_lowercase().contains(&needle)
                    || r.item.file_name.to_lowercase().contains(&needle)
            })
            .collect();
        if rows.is_empty() {
            let body = if self.filter.is_empty() {
                format!(
                    "Füge {} direkt von Modrinth hinzu – passend zu dieser Instanz.",
                    self.tab.label()
                )
            } else {
                "Nichts gefunden. Prüfe die Schreibweise oder leere das Suchfeld.".to_string()
            };
            let action = (self.filter.is_empty() && self.can_add())
                .then(|| (Icon::Plus, add_label(self.tab), wrap(Message::Browse)));
            return col
                .push(state_card(
                    kind_icon(self.tab),
                    empty_title(self.tab),
                    body,
                    action,
                ))
                .into();
        }
        let mut list = column![].spacing(2);
        for r in rows {
            list = list.push(self.row(r));
        }
        col.push(container(list).padding(6).style(theme::card))
            .into()
    }

    fn row<'a>(&'a self, r: &'a Row) -> Element<'a, Parent> {
        let wrap = |m: Message| Parent::Detail(m);
        let item = &r.item;
        let thumb: Element<'a, Parent> = match &r.icon {
            Some(h) => image(h.clone())
                .width(36)
                .height(36)
                .filter_method(image::FilterMethod::Nearest)
                .border_radius(8.0)
                .into(),
            None => container(icon(kind_icon(self.tab), 16.0, color::TEXT_MUTED))
                .center(36)
                .style(theme::icon_tile)
                .into(),
        };
        let mut title = row![
            text(item.name.as_str())
                .size(size::BODY)
                .font(theme::FONT_MEDIUM)
        ]
        .spacing(space::SM)
        .align_y(Center);
        if let Some(v) = &item.version {
            title = title.push(
                text(v.as_str())
                    .size(size::CAPTION)
                    .color(color::TEXT_MUTED),
            );
        }
        if let Some(w) = &item.world {
            title = title.push(widget::tag(w.as_str()));
        }
        let sub = item
            .authors
            .clone()
            .map(|a| format!("von {a}"))
            .or_else(|| item.description.clone())
            .unwrap_or_else(|| item.file_name.clone());
        let mut line = row![
            thumb,
            column![
                title,
                text(first_line(&sub))
                    .size(size::CAPTION)
                    .color(color::TEXT_SECONDARY)
            ]
            .spacing(2)
            .width(Fill),
        ]
        .spacing(space::MD)
        .align_y(Center);
        // Only mods can be switched off by file name; packs are toggled inside the game.
        if self.tab == Kind::Mod {
            let it = item.clone();
            line = line.push(
                toggler(item.enabled).on_toggle(move |on| wrap(Message::Toggle(it.clone(), on))),
            );
        }
        if let Some(update) = self.updates.get(&item.path) {
            line = line.push(if self.updating.contains(&item.path) {
                Element::from(
                    row![
                        iced::widget::canvas(widget::Ring(0.3)).width(14).height(14),
                        text("Wird aktualisiert …")
                            .size(size::CAPTION)
                            .color(color::TEXT_SECONDARY),
                    ]
                    .spacing(6)
                    .align_y(Center),
                )
            } else {
                iced::widget::tooltip(
                    button(
                        row![
                            icon(Icon::Update, 14.0, color::ACCENT),
                            text(update.latest.version_number.as_str())
                                .size(size::CAPTION)
                                .font(theme::FONT_MEDIUM),
                        ]
                        .spacing(6)
                        .align_y(Center),
                    )
                    .padding([5.0, 10.0])
                    .style(theme::segment(true))
                    .on_press(wrap(Message::Update(item.path.clone()))),
                    container(
                        text(format!(
                            "Auf {} aktualisieren",
                            update.latest.version_number
                        ))
                        .size(size::CAPTION),
                    )
                    .padding([4.0, space::SM])
                    .style(theme::floating),
                    iced::widget::tooltip::Position::Top,
                )
                .into()
            });
        }
        line = line.push(ui::icon_button(
            Icon::Trash,
            "Entfernen",
            wrap(Message::AskRemove(item.clone())),
        ));
        container(line)
            .padding([space::SM, space::MD])
            .width(Fill)
            .into()
    }

    /// Remove confirmation.
    pub fn overlay<'a>(&'a self, _model: &'a Model) -> Option<Element<'a, Parent>> {
        let item = self.confirm.as_ref()?;
        let wrap = |m: Message| Parent::Detail(m);
        Some(
            container(
                column![
                    ui::header("Entfernen?", None, None, wrap(Message::CancelRemove)),
                    text(format!(
                        "„{}“ wird aus dieser Instanz gelöscht. Das lässt sich nicht rückgängig machen.",
                        item.name
                    ))
                    .size(size::BODY)
                    .color(color::TEXT_SECONDARY),
                    row![
                        Space::new().width(Fill),
                        ui::secondary(None, "Abbrechen", Some(wrap(Message::CancelRemove))),
                        button(
                            row![icon(Icon::Trash, 16.0, color::ERROR), text("Entfernen").size(size::SMALL).font(theme::FONT_SEMIBOLD)]
                                .spacing(space::SM)
                                .align_y(Center)
                        )
                        .padding([10.0, space::LG])
                        .style(theme::danger)
                        .on_press(wrap(Message::ConfirmRemove)),
                    ]
                    .spacing(space::SM),
                ]
                .spacing(space::XL),
            )
            .padding(space::XXL)
            .into(),
        )
    }
}

fn state_card<'a>(
    i: Icon,
    title: &'a str,
    body: String,
    action: Option<(Icon, &'a str, Parent)>,
) -> Element<'a, Parent> {
    let mut content = column![
        container(icon(i, size::ICON, color::ACCENT))
            .center(44)
            .style(theme::icon_badge(color::ACCENT)),
        Space::new().height(space::XS),
        text(title)
            .size(size::BODY)
            .font(theme::FONT_SEMIBOLD)
            .center(),
        text(body)
            .size(size::SMALL)
            .color(color::TEXT_SECONDARY)
            .center(),
    ]
    .spacing(space::SM)
    .align_x(Center)
    .width(Fill);
    if let Some((i, label, msg)) = action {
        content = content
            .push(Space::new().height(space::XS))
            .push(widget::secondary_button(i, label, msg));
    }
    container(content)
        .padding([28.0, space::XL])
        .width(Fill)
        .style(theme::card)
        .into()
}

fn tab_label(kind: Kind, n: usize) -> String {
    format!("{} {n}", kind.label())
}

fn add_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Mod => "Mods hinzufügen",
        Kind::ResourcePack => "Resourcepacks hinzufügen",
        Kind::Shader => "Shader hinzufügen",
        Kind::Datapack => "Datapacks hinzufügen",
    }
}

fn empty_title(kind: Kind) -> &'static str {
    match kind {
        Kind::Mod => "Noch keine Mods",
        Kind::ResourcePack => "Noch keine Resourcepacks",
        Kind::Shader => "Noch keine Shader",
        Kind::Datapack => "Noch keine Datapacks",
    }
}

pub fn kind_icon(kind: Kind) -> Icon {
    match kind {
        Kind::Mod => Icon::Package,
        Kind::ResourcePack => Icon::Image,
        Kind::Shader => Icon::Sparkles,
        Kind::Datapack => Icon::Database,
    }
}

fn first_line(s: &str) -> String {
    let line = s.lines().next().unwrap_or_default();
    if line.chars().count() > 110 {
        format!("{} …", line.chars().take(110).collect::<String>())
    } else {
        line.to_owned()
    }
}

fn duration(secs: u64) -> String {
    match secs {
        0..3600 => format!("{} Min.", secs / 60),
        _ => format!("{} Std.", secs / 3600),
    }
}
