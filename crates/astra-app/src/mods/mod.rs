//! Mods page (Phase 9): every mod on Modrinth, searched and filtered across all instances.
//! "Installieren" never guesses an instance: a dialog asks for the target and shows, per
//! instance, whether the mod is installed, has an update or does not fit. Installation reuses
//! the instance browser's plan (dependencies, conflicts) and `modrinth::install`.

mod picker;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use astra_core::Paths;
use astra_core::instance::{Instance, Loader};
use astra_core::modrinth::{self, Hit, Page, Query, Sort};
use iced::widget::{
    Space, column, container, image, pick_list, row, scrollable, stack, text, text_input,
};
use iced::{Center, Element, Fill, Task};

use crate::icon::{Icon, icon};
use crate::instances::browser::{clip, downloads};
use crate::instances::ui;
use crate::route::Route;
use crate::theme::{self, color, size, space};
use crate::widget;

pub use picker::Picker;

const DEBOUNCE: Duration = Duration::from_millis(300);
const CONTENT_MAX_WIDTH: f32 = 1040.0;
/// Loaders a mod can be filtered by (Vanilla has no mods).
const LOADERS: [Loader; 4] = [
    Loader::Fabric,
    Loader::Quilt,
    Loader::Forge,
    Loader::NeoForge,
];
const ALL_VERSIONS: &str = "Alle Versionen";
const ALL_CATEGORIES: &str = "Alle Kategorien";
const ALL_LOADERS: &str = "Alle Modloader";

#[derive(Debug, Clone)]
pub enum Message {
    Text(String),
    Search(u64),
    Results(u64, bool, Result<Page, String>),
    More,
    Sort(Sort),
    Version(String),
    Loader(String),
    Category(String),
    ResetFilters,
    Tags(Result<(Vec<String>, Vec<String>), String>),
    Icon(String, Option<image::Handle>),
    /// Open the "which instance?" dialog for this hit.
    Install(String),
    Picker(picker::Message),
}

#[derive(Debug, Clone, PartialEq)]
enum Results {
    Idle,
    Loading,
    Ready(Vec<Hit>, usize),
    Failed,
}

pub struct State {
    text: String,
    sort: Sort,
    version: Option<String>,
    loader: Option<Loader>,
    category: Option<String>,
    versions: Vec<String>,
    categories: Vec<String>,
    results: Results,
    loading_more: bool,
    generation: u64,
    icons: HashMap<String, image::Handle>,
    pub picker: Option<Picker>,
    cache_dir: PathBuf,
}

/// What `App` has to do after a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    None,
    /// Files in an instance changed: reload the instance list.
    Changed,
    Navigate(Route),
}

impl State {
    pub fn new(paths: &Paths) -> Self {
        Self {
            text: String::new(),
            sort: Sort::Relevance,
            version: None,
            loader: None,
            category: None,
            versions: Vec::new(),
            categories: Vec::new(),
            results: Results::Idle,
            loading_more: false,
            generation: 0,
            icons: HashMap::new(),
            picker: None,
            cache_dir: paths.cache_dir(),
        }
    }

    /// First visit: load the filter lists and the most relevant mods. Later visits keep the
    /// results and filters (back navigation restores the state).
    pub fn enter(&mut self) -> Task<Message> {
        if self.results != Results::Idle {
            return Task::none();
        }
        let tags = Task::perform(
            async {
                let (v, c) = futures::join!(modrinth::game_versions(), modrinth::categories());
                Ok((v?, c?))
            },
            Message::Tags,
        );
        Task::batch([tags, self.search(false)])
    }

    fn query(&self, offset: usize) -> Query {
        Query {
            kind: astra_core::instance::content::Kind::Mod,
            text: self.text.clone(),
            minecraft: self.version.clone(),
            loader: self.loader,
            sort: self.sort,
            offset,
            category: self.category.clone(),
        }
    }

    fn search(&mut self, more: bool) -> Task<Message> {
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
                                .and_then(|b| crate::widget::thumbnail(&b, 112));
                            (url, icon)
                        },
                        |(u, b)| Message::Icon(u, b),
                    )
                }),
        )
    }

    fn filtered(&self) -> bool {
        self.version.is_some() || self.loader.is_some() || self.category.is_some()
    }

    pub fn update(&mut self, message: Message, instances: &[Instance]) -> (Task<Message>, Outcome) {
        match message {
            Message::Text(t) => {
                self.text = t;
                self.generation += 1;
                let generation = self.generation;
                return (
                    Task::perform(tokio::time::sleep(DEBOUNCE), move |()| {
                        Message::Search(generation)
                    }),
                    Outcome::None,
                );
            }
            Message::Search(generation) => {
                if generation == self.generation {
                    return (self.search(false), Outcome::None);
                }
            }
            Message::Results(generation, more, result) => {
                // A newer search replaced this one: its answer is dropped.
                if generation != self.generation {
                    return (Task::none(), Outcome::None);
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
                        return (icons, Outcome::None);
                    }
                    Err(e) => {
                        tracing::warn!("modrinth search failed: {e}");
                        if !more {
                            self.results = Results::Failed;
                        }
                    }
                }
            }
            Message::More => return (self.search(true), Outcome::None),
            Message::Sort(s) => {
                self.sort = s;
                return (self.search(false), Outcome::None);
            }
            Message::Version(v) => {
                self.version = (v != ALL_VERSIONS).then_some(v);
                return (self.search(false), Outcome::None);
            }
            Message::Loader(l) => {
                self.loader = LOADERS.into_iter().find(|x| x.label() == l);
                return (self.search(false), Outcome::None);
            }
            Message::Category(c) => {
                self.category = (c != ALL_CATEGORIES)
                    .then(|| {
                        self.categories
                            .iter()
                            .find(|n| category_label(n) == c)
                            .cloned()
                    })
                    .flatten();
                return (self.search(false), Outcome::None);
            }
            Message::ResetFilters => {
                (self.version, self.loader, self.category) = (None, None, None);
                return (self.search(false), Outcome::None);
            }
            Message::Tags(Ok((versions, categories))) => {
                self.versions = versions;
                self.categories = categories;
            }
            // Without the lists the filters stay at "Alle"; search still works.
            Message::Tags(Err(e)) => tracing::warn!("modrinth tags unavailable: {e}"),
            Message::Icon(url, Some(handle)) => {
                self.icons.insert(url, handle);
            }
            Message::Icon(..) => {}
            Message::Install(project) => {
                let Results::Ready(hits, _) = &self.results else {
                    return (Task::none(), Outcome::None);
                };
                if let Some(hit) = hits.iter().find(|h| h.project_id == project) {
                    let icon = hit
                        .icon_url
                        .as_ref()
                        .and_then(|u| self.icons.get(u))
                        .cloned();
                    let (p, task) = Picker::open(hit.clone(), icon, instances);
                    self.picker = Some(p);
                    return (task.map(Message::Picker), Outcome::None);
                }
            }
            Message::Picker(picker::Message::Close) => self.picker = None,
            // No instance yet: instances are created on Profile only.
            Message::Picker(picker::Message::CreateInstance) => {
                self.picker = None;
                return (Task::none(), Outcome::Navigate(Route::Profile));
            }
            Message::Picker(m) => {
                if let Some(p) = &mut self.picker {
                    let (task, changed) = p.update(m);
                    let outcome = if changed {
                        Outcome::Changed
                    } else {
                        Outcome::None
                    };
                    return (task.map(Message::Picker), outcome);
                }
            }
        }
        (Task::none(), Outcome::None)
    }

    /// Esc: closes the dialog step by step. `true` when something was closed.
    pub fn escape(&mut self) -> bool {
        let Some(p) = &mut self.picker else {
            return false;
        };
        if !p.escape() {
            self.picker = None;
        }
        true
    }

    pub fn overlay(&self) -> Option<Element<'_, Message>> {
        self.picker
            .as_ref()
            .map(|p| ui::modal(p.view().map(Message::Picker), 620.0))
    }

    pub fn view(&self, pulse: f32) -> Element<'_, Message> {
        let header = column![
            text(Route::Mods.label())
                .size(size::SECTION)
                .font(theme::FONT_SEMIBOLD),
            text("Alle Mods von Modrinth – finden, prüfen und mit einem Klick in eine Instanz installieren.")
                .size(size::BODY)
                .color(color::TEXT_SECONDARY),
        ]
        .spacing(space::SM);

        // The icon sits inside the field; it draws nothing interactive, so clicks reach the input.
        let search = stack![
            text_input("Mods suchen, z. B. Sodium, Create, JEI …", &self.text)
                .on_input(Message::Text)
                .padding(iced::Padding {
                    left: 44.0,
                    ..iced::Padding::from(12.0)
                })
                .size(size::BODY)
                .style(theme::input)
                .width(Fill),
            container(icon(Icon::Search, 18.0, color::TEXT_MUTED))
                .padding(iced::Padding {
                    left: space::LG,
                    ..iced::Padding::ZERO
                })
                .center_y(Fill),
        ];

        let versions: Vec<String> = std::iter::once(ALL_VERSIONS.to_string())
            .chain(self.versions.iter().cloned())
            .collect();
        let categories: Vec<String> = std::iter::once(ALL_CATEGORIES.to_string())
            .chain(self.categories.iter().map(|c| category_label(c)))
            .collect();
        let loaders: Vec<String> = std::iter::once(ALL_LOADERS.to_string())
            .chain(LOADERS.iter().map(|l| l.label().to_string()))
            .collect();
        let select = |options: Vec<String>, selected: String, on: fn(String) -> Message| {
            pick_list(options, Some(selected), on)
                .padding([8.0, 12.0])
                .text_size(size::SMALL)
                .style(theme::select)
                .menu_style(theme::select_menu)
        };
        let mut filters = row![
            select(
                loaders,
                self.loader
                    .map_or_else(|| ALL_LOADERS.into(), |l| l.label().to_string()),
                Message::Loader
            ),
            select(
                versions,
                self.version.clone().unwrap_or_else(|| ALL_VERSIONS.into()),
                Message::Version
            ),
            select(
                categories,
                self.category
                    .as_deref()
                    .map_or_else(|| ALL_CATEGORIES.into(), category_label),
                Message::Category
            ),
            Space::new().width(Fill),
            text("Sortieren")
                .size(size::CAPTION)
                .color(color::TEXT_MUTED),
            pick_list(Sort::ALL, Some(self.sort), Message::Sort)
                .padding([8.0, 12.0])
                .text_size(size::SMALL)
                .style(theme::select)
                .menu_style(theme::select_menu),
        ]
        .spacing(space::SM)
        .align_y(Center);
        if self.filtered() {
            filters = filters.push(ui::icon_button(
                Icon::X,
                "Filter zurücksetzen",
                Message::ResetFilters,
            ));
        }

        let count = match &self.results {
            Results::Ready(_, total) => format!("{} Mods", group_digits(*total)),
            Results::Loading | Results::Idle => "Wird gesucht …".into(),
            Results::Failed => String::new(),
        };

        scrollable(
            container(
                column![
                    header,
                    column![
                        search,
                        filters,
                        text(count).size(size::CAPTION).color(color::TEXT_MUTED)
                    ]
                    .spacing(space::MD),
                    self.results_view(pulse),
                ]
                .spacing(space::XL)
                .max_width(CONTENT_MAX_WIDTH),
            )
            .center_x(Fill)
            .padding([space::X3, space::XXL]),
        )
        .height(Fill)
        .into()
    }

    fn results_view(&self, pulse: f32) -> Element<'_, Message> {
        match &self.results {
            Results::Idle | Results::Loading => {
                grid((0..6).map(|_| skeleton_card(pulse)).collect())
            }
            Results::Failed => widget::state_card(
                Icon::WifiOff,
                color::WARN,
                "Modrinth nicht erreichbar",
                "Die Mods konnten nicht geladen werden. Prüfe deine Internetverbindung.",
                Some((
                    Icon::Refresh,
                    "Erneut versuchen",
                    Message::Search(self.generation),
                )),
            ),
            Results::Ready(hits, _) if hits.is_empty() => widget::state_card(
                Icon::Search,
                color::ACCENT,
                "Keine passenden Mods",
                if self.filtered() {
                    "Versuche einen anderen Suchbegriff oder setze die Filter zurück."
                } else {
                    "Versuche einen anderen Suchbegriff, zum Beispiel den englischen Namen."
                },
                self.filtered()
                    .then_some((Icon::X, "Filter zurücksetzen", Message::ResetFilters)),
            ),
            Results::Ready(hits, total) => {
                let mut list =
                    column![grid(hits.iter().map(|h| self.card(h)).collect())].spacing(space::LG);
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
                        .center_x(Fill),
                    );
                }
                list.into()
            }
        }
    }

    fn card<'a>(&'a self, h: &'a Hit) -> Element<'a, Message> {
        let thumb: Element<'a, Message> = match h.icon_url.as_ref().and_then(|u| self.icons.get(u))
        {
            Some(handle) => image(handle.clone())
                .width(56)
                .height(56)
                .border_radius(12.0)
                .into(),
            None => container(icon(Icon::Package, 22.0, color::TEXT_MUTED))
                .center(56)
                .style(theme::icon_tile)
                .into(),
        };
        let title = column![
            text(h.title.as_str())
                .size(size::BODY)
                .font(theme::FONT_SEMIBOLD),
            text(format!("von {}", h.author))
                .size(size::CAPTION)
                .color(color::TEXT_MUTED),
        ]
        .spacing(2)
        .width(Fill);

        let mut tags = row![].spacing(6).align_y(Center);
        for l in h.loaders() {
            tags = tags.push(ui::meta_chip(loader_label(l).to_string(), color::ACCENT));
        }
        if let Some(range) = version_range(&h.versions) {
            tags = tags.push(ui::meta_chip(range, color::TEXT_SECONDARY));
        }

        let mut stats = row![
            icon(Icon::Download, 12.0, color::TEXT_MUTED),
            text(downloads(h.downloads))
                .size(size::CAPTION)
                .color(color::TEXT_MUTED),
        ]
        .spacing(4)
        .align_y(Center);
        let updated = updated_label(&h.date_modified);
        if !updated.is_empty() {
            stats = stats.push(
                text(format!("·  {updated}"))
                    .size(size::CAPTION)
                    .color(color::TEXT_MUTED),
            );
        }

        container(
            column![
                row![thumb, title].spacing(space::MD).align_y(Center),
                text(clip(&h.description, 120))
                    .size(size::SMALL)
                    .color(color::TEXT_SECONDARY)
                    .height(40),
                tags,
                row![
                    stats,
                    Space::new().width(Fill),
                    ui::action(
                        Icon::Download,
                        "Installieren",
                        Some(Message::Install(h.project_id.clone()))
                    ),
                ]
                .align_y(Center),
            ]
            .spacing(space::MD),
        )
        .padding(space::LG)
        .width(Fill)
        .style(theme::card)
        .into()
    }
}

fn grid(cards: Vec<Element<'_, Message>>) -> Element<'_, Message> {
    let mut rows = column![].spacing(space::MD);
    let mut cards = cards.into_iter().peekable();
    while cards.peek().is_some() {
        let mut r = row![].spacing(space::MD);
        for _ in 0..2 {
            r = r.push(match cards.next() {
                Some(c) => container(c).width(Fill),
                None => container(Space::new()).width(Fill),
            });
        }
        rows = rows.push(r);
    }
    rows.into()
}

fn skeleton_card<'a>(pulse: f32) -> Element<'a, Message> {
    container(
        column![
            row![
                widget::skeleton(56, 56, 12.0, pulse),
                column![
                    widget::skeleton(160, 14, 6.0, pulse),
                    widget::skeleton(90, 10, 6.0, pulse)
                ]
                .spacing(space::SM)
            ]
            .spacing(space::MD)
            .align_y(Center),
            widget::skeleton(Fill, 12, 6.0, pulse),
            widget::skeleton(260, 12, 6.0, pulse),
            widget::skeleton(Fill, 36, 10.0, pulse),
        ]
        .spacing(space::MD),
    )
    .padding(space::LG)
    .width(Fill)
    .style(theme::card)
    .into()
}

/// Newest and oldest supported version, e.g. "1.20.1 – 26.3". Modrinth lists release
/// versions before snapshots, so only release-looking entries are used.
fn version_range(versions: &[String]) -> Option<String> {
    let releases: Vec<&String> = versions
        .iter()
        .filter(|v| v.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
        .collect();
    let (first, last) = (releases.first()?, releases.last()?);
    Some(if first == last {
        (*first).clone()
    } else {
        format!("{first} – {last}")
    })
}

fn loader_label(l: &str) -> &str {
    match l {
        "fabric" => "Fabric",
        "quilt" => "Quilt",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        other => other,
    }
}

/// German names for Modrinth's mod categories; unknown ones keep their (capitalised) name.
fn category_label(name: &str) -> String {
    let known = match name {
        "adventure" => "Abenteuer",
        "cursed" => "Kurios",
        "decoration" => "Dekoration",
        "economy" => "Wirtschaft",
        "equipment" => "Ausrüstung",
        "food" => "Essen",
        "game-mechanics" => "Spielmechanik",
        "library" => "Bibliothek",
        "magic" => "Magie",
        "management" => "Verwaltung",
        "minigame" => "Minispiele",
        "mobs" => "Kreaturen",
        "optimization" => "Optimierung",
        "social" => "Sozial",
        "storage" => "Lagerung",
        "technology" => "Technik",
        "transportation" => "Transport",
        "utility" => "Werkzeuge",
        "worldgen" => "Weltgenerierung",
        _ => "",
    };
    if known.is_empty() {
        let mut c = name.chars();
        c.next()
            .map(|f| f.to_uppercase().chain(c).collect())
            .unwrap_or_default()
    } else {
        known.to_string()
    }
}

/// "Aktualisiert 12. Nov. 2025" from an RFC 3339 timestamp.
fn updated_label(iso: &str) -> String {
    let day = astra_core::news::date_label(iso);
    match iso.get(0..4) {
        Some(year) if !day.is_empty() => format!("Aktualisiert {day} {year}"),
        _ => String::new(),
    }
}

/// "12.345" for counts.
fn group_digits(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_range_skips_snapshots() {
        let v = |s: &[&str]| s.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            version_range(&v(&["1.20.1", "1.21.4", "24w14a", "26.3"])).as_deref(),
            Some("1.20.1 – 26.3")
        );
        assert_eq!(version_range(&v(&["1.21.4"])).as_deref(), Some("1.21.4"));
        assert_eq!(version_range(&v(&["24w14a"])), None);
    }

    #[test]
    fn categories_get_german_names() {
        assert_eq!(category_label("optimization"), "Optimierung");
        assert_eq!(category_label("new-thing"), "New-thing");
        assert_eq!(
            updated_label("2025-11-12T13:40:34Z"),
            "Aktualisiert 12. Nov. 2025"
        );
        assert_eq!(group_digits(1234567), "1.234.567");
    }

    #[test]
    fn category_filter_round_trips_through_its_label() {
        let mut s = State::new(&Paths {
            root: std::env::temp_dir().join("astra-mods-test"),
        });
        s.categories = vec!["optimization".into(), "magic".into()];
        let _ = s.update(Message::Category("Optimierung".into()), &[]);
        assert_eq!(s.category.as_deref(), Some("optimization"));
        let _ = s.update(Message::Category(ALL_CATEGORIES.into()), &[]);
        assert_eq!(s.category, None);
    }
}
