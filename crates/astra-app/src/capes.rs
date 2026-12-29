//! Capes page: Astra's cape collection. The catalog comes from GitHub Pages (new capes need no
//! client release), the player's choice is stored by the Astra cape service and shown in game by
//! Cape Provider (animated capes too). The 3D preview wears the selected cape on the player's own
//! skin, turned to show the back, and plays animated capes frame by frame.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use astra_core::auth::{self, AuthError, Restored};
use astra_core::capes::{self, Cape, SelectError, Texture};
use iced::widget::{
    Space, button, column, container, image, pick_list, row, scrollable, shader, stack, text,
    text_input, toggler,
};
use iced::{Center, Element, Fill, Task};

use crate::icon::{Icon, icon};
use crate::instances::ui;
use crate::route::Route;
use crate::skin::{SkinState, SkinView};
use crate::theme::{self, color, size, space};
use crate::widget;

const COLUMNS: usize = 3;
const PREVIEW_WIDTH: f32 = 320.0;
/// The figure shows its back (where the cape is), slightly turned.
const BACK_VIEW: f32 = std::f32::consts::PI;
/// How long a cape counts as new after its publication date.
const NEW_DAYS: i64 = 30;
/// Thumbnail size in the gallery (the outer face of the cape, 10 × 16 cape pixels).
const THUMB: (f32, f32) = (60.0, 96.0);

#[derive(Debug, Clone)]
pub enum Message {
    Catalog(Result<Vec<Cape>, String>),
    Texture(String, Result<Arc<Texture>, String>),
    Frames(String, Result<Option<Vec<Texture>>, String>),
    Current(Result<Option<String>, String>),
    Retry,
    Search(String),
    Category(Option<String>),
    Filter(Filter),
    Sort(Sort),
    Select(String),
    Favorite(String),
    Wear(Option<String>),
    Worn(Option<String>, Result<(), String>),
    DismissError,
    /// Also show capes of other services (OptiFine, MinecraftCapes, LabyMod, Cosmetica).
    Foreign(bool),
    /// Show (true) or hide the Astra badge at the own name for other Astra players.
    Presence(bool),
    /// Copies the Cape Provider line for friends without Astra.
    CopyShare,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    None,
    SessionExpired,
    Notice(&'static str, String),
    /// The services switch changed: store it in the launcher config.
    Foreign(bool),
    /// The favourites changed: store them in the launcher config.
    Favorites(Vec<String>),
    /// The Astra badge switch changed: store it in the launcher config.
    Presence(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    Animated,
    Static,
    Favorites,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    /// The curated order of the catalog.
    #[default]
    Featured,
    Newest,
    Name,
}

impl Sort {
    const ALL: [Sort; 3] = [Sort::Featured, Sort::Newest, Sort::Name];
}

impl std::fmt::Display for Sort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Sort::Featured => "Empfohlen",
            Sort::Newest => "Neueste zuerst",
            Sort::Name => "Name A–Z",
        })
    }
}

/// Category choice in the drop-down; `None` = all categories.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CategoryChoice(Option<String>);

impl std::fmt::Display for CategoryChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.as_deref().unwrap_or("Alle Kategorien"))
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Catalog {
    Loading,
    Ready(Vec<Cape>),
    Failed,
}

/// A texture with its gallery thumbnail.
struct Art {
    texture: Arc<Texture>,
    thumb: image::Handle,
    hd: bool,
}

impl Art {
    fn new(texture: Arc<Texture>) -> Self {
        let (w, h, face) = outer_face(&texture);
        Self {
            hd: texture.width > 64,
            thumb: image::Handle::from_rgba(w, h, face),
            texture,
        }
    }
}

pub struct State {
    cache_dir: std::path::PathBuf,
    root: std::path::PathBuf,
    catalog: Catalog,
    textures: HashMap<String, Art>,
    /// Frames of animated capes (loaded after their still texture).
    frames: HashMap<String, Vec<Art>>,
    /// What the service says the player wears; `None` inside = no cape. Outer `None` = unknown.
    current: Option<Option<String>>,
    selected: Option<String>,
    search: String,
    category: Option<String>,
    filter: Filter,
    sort: Sort,
    favorites: Vec<String>,
    /// The choice being sent (`Some(None)` = taking the cape off).
    busy: Option<Option<String>>,
    error: Option<String>,
    loaded: bool,
    foreign: bool,
    /// Other Astra players see the Astra badge at the own name.
    presence: bool,
    /// Today as days since 1970 (for "new" badges).
    today: i64,
}

impl State {
    pub fn new(
        paths: &astra_core::Paths,
        foreign: bool,
        favorites: Vec<String>,
        presence: bool,
    ) -> Self {
        let today = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| (d.as_secs() / 86_400) as i64);
        Self {
            cache_dir: paths.cache_dir(),
            root: paths.root.clone(),
            catalog: Catalog::Loading,
            textures: HashMap::new(),
            frames: HashMap::new(),
            current: None,
            selected: None,
            search: String::new(),
            category: None,
            filter: Filter::All,
            sort: Sort::Featured,
            favorites,
            busy: None,
            error: None,
            loaded: false,
            foreign,
            presence,
            today,
        }
    }

    /// Loads catalog and the player's cape when the page opens (once; Retry reloads).
    pub fn enter(&mut self, uuid: Option<&str>) -> Task<Message> {
        if self.loaded {
            return Task::none();
        }
        self.loaded = true;
        self.catalog = Catalog::Loading;
        let cache = self.cache_dir.clone();
        let catalog = Task::perform(
            async move { capes::catalog(&cache).await },
            Message::Catalog,
        );
        let current = match uuid {
            Some(id) => {
                let id = id.to_owned();
                Task::perform(async move { capes::current(&id).await }, Message::Current)
            }
            None => Task::none(),
        };
        Task::batch([catalog, current])
    }

    /// After sign-in: what this player wears (only if the page was opened already).
    pub fn account_changed(&self, uuid: &str) -> Task<Message> {
        if !self.loaded {
            return Task::none();
        }
        let id = uuid.to_owned();
        Task::perform(async move { capes::current(&id).await }, Message::Current)
    }

    /// Whether the page shows something that moves (the app then ticks the clock).
    pub fn animating(&self) -> bool {
        !self.frames.is_empty()
    }

    fn list(&self) -> &[Cape] {
        match &self.catalog {
            Catalog::Ready(list) => list,
            _ => &[],
        }
    }

    fn visible(&self) -> Vec<&Cape> {
        let q = self.search.trim().to_lowercase();
        let mut list: Vec<&Cape> = self
            .list()
            .iter()
            .filter(|c| self.category.as_ref().is_none_or(|k| &c.category == k))
            .filter(|c| match self.filter {
                Filter::All => true,
                Filter::Animated => c.animation.is_some(),
                Filter::Static => c.animation.is_none(),
                Filter::Favorites => self.favorites.contains(&c.id),
            })
            .filter(|c| {
                q.is_empty()
                    || c.name.to_lowercase().contains(&q)
                    || c.description.to_lowercase().contains(&q)
                    || c.category.to_lowercase().contains(&q)
            })
            .collect();
        match self.sort {
            Sort::Featured => {}
            // Stable: capes of the same day keep the curated order.
            Sort::Newest => list.sort_by(|a, b| b.added.cmp(&a.added)),
            Sort::Name => list.sort_by_key(|c| c.name.to_lowercase()),
        }
        list
    }

    fn cape(&self, id: &str) -> Option<&Cape> {
        self.list().iter().find(|c| c.id == id)
    }

    fn is_new(&self, c: &Cape) -> bool {
        days(&c.added).is_some_and(|d| (0..=NEW_DAYS).contains(&(self.today - d)))
    }

    fn worn(&self, c: &Cape) -> bool {
        self.current
            .as_ref()
            .is_some_and(|w| w.as_deref() == Some(c.id.as_str()))
    }

    /// The picture of a cape at this moment: the running frame of an animated cape, otherwise
    /// (or before its frames arrived, or with animations off) the still texture.
    fn art(&self, id: &str, clock: Option<Duration>) -> Option<&Art> {
        let frames = self.frames.get(id).filter(|f| !f.is_empty());
        match (
            frames,
            clock,
            self.cape(id).and_then(|c| c.animation.as_ref()),
        ) {
            (Some(f), Some(t), Some(a)) => {
                let i = (t.as_millis() / u128::from(a.frame_ms.max(1))) as usize % f.len();
                f.get(i)
            }
            _ => self.textures.get(id),
        }
    }

    pub fn update(&mut self, message: Message, uuid: Option<&str>) -> (Task<Message>, Outcome) {
        match message {
            Message::Catalog(Ok(list)) => {
                // Textures load in parallel; each card fills in as its texture arrives.
                let tasks = list
                    .iter()
                    .filter(|c| !self.textures.contains_key(&c.id))
                    .map(|c| {
                        let (cape, cache) = (c.clone(), self.cache_dir.clone());
                        let id = c.id.clone();
                        Task::perform(
                            async move { capes::texture(&cape, &cache).await.map(Arc::new) },
                            move |r| Message::Texture(id.clone(), r),
                        )
                    })
                    .collect::<Vec<_>>();
                if self.selected.is_none() {
                    self.selected = self
                        .current
                        .clone()
                        .flatten()
                        .or_else(|| list.first().map(|c| c.id.clone()));
                }
                self.catalog = Catalog::Ready(list);
                return (Task::batch(tasks), Outcome::None);
            }
            Message::Catalog(Err(e)) => {
                tracing::warn!("cape catalog unavailable: {e}");
                self.catalog = Catalog::Failed;
            }
            Message::Texture(id, Ok(t)) => {
                self.textures.insert(id.clone(), Art::new(t));
                // Animated capes: the frames follow the still (which shows meanwhile).
                if let Some(cape) = self.cape(&id).filter(|c| c.animation.is_some()).cloned() {
                    let cache = self.cache_dir.clone();
                    return (
                        Task::perform(
                            async move { capes::frames(&cape, &cache).await },
                            move |r| Message::Frames(id.clone(), r),
                        ),
                        Outcome::None,
                    );
                }
            }
            Message::Texture(id, Err(e)) => tracing::warn!("cape texture {id} unavailable: {e}"),
            Message::Frames(id, Ok(Some(frames))) => {
                let art = frames.into_iter().map(|f| Art::new(Arc::new(f))).collect();
                self.frames.insert(id, art);
            }
            Message::Frames(_, Ok(None)) => {}
            // The still texture stays: the cape just does not move here.
            Message::Frames(id, Err(e)) => tracing::warn!("cape frames {id} unavailable: {e}"),
            Message::Current(Ok(cape)) => {
                if self.selected.is_none() || !matches!(self.catalog, Catalog::Ready(_)) {
                    self.selected.clone_from(&cape);
                }
                self.current = Some(cape);
            }
            Message::Current(Err(e)) => tracing::warn!("current cape unknown: {e}"),
            Message::Retry => {
                self.loaded = false;
                return (self.enter(uuid), Outcome::None);
            }
            Message::Search(s) => self.search = s,
            Message::Category(c) => self.category = c,
            Message::Filter(f) => self.filter = f,
            Message::Sort(s) => self.sort = s,
            Message::Select(id) => self.selected = Some(id),
            Message::Favorite(id) => {
                if let Some(i) = self.favorites.iter().position(|f| *f == id) {
                    self.favorites.remove(i);
                } else {
                    self.favorites.push(id);
                }
                return (Task::none(), Outcome::Favorites(self.favorites.clone()));
            }
            Message::Wear(choice) => {
                if self.busy.is_some() {
                    return (Task::none(), Outcome::None);
                }
                self.busy = Some(choice.clone());
                self.error = None;
                let root = self.root.clone();
                let sent = choice.clone();
                return (
                    Task::perform(
                        async move {
                            let session = match auth::restore(&root).await {
                                Restored::Session(s) => s,
                                Restored::Failed(_, AuthError::Network(_)) => {
                                    return Err(
                                        "Keine Verbindung. Prüfe deine Internetverbindung."
                                            .to_string(),
                                    );
                                }
                                _ => return Err(EXPIRED.to_string()),
                            };
                            capes::select(&session, sent.as_deref()).await.map_err(|e| match e {
                                SelectError::Auth(AuthError::Expired) => EXPIRED.to_string(),
                                SelectError::Auth(AuthError::Network(_)) | SelectError::Network(_) => {
                                    "Der Cape-Dienst ist gerade nicht erreichbar. Versuche es gleich noch einmal.".to_string()
                                }
                                SelectError::Auth(e) => format!("Mojang hat die Anfrage abgelehnt ({e:?})."),
                                SelectError::Refused(m) => m,
                            })
                        },
                        move |r| Message::Worn(choice.clone(), r),
                    ),
                    Outcome::None,
                );
            }
            Message::Worn(choice, Ok(())) => {
                self.busy = None;
                let name = choice
                    .as_deref()
                    .and_then(|id| self.cape(id))
                    .map(|c| c.name.clone());
                self.current = Some(choice);
                return (
                    Task::none(),
                    Outcome::Notice(
                        if name.is_some() {
                            "Cape angelegt"
                        } else {
                            "Cape abgelegt"
                        },
                        match name {
                            Some(n) => format!(
                                "Du trägst jetzt „{n}“. Andere sehen es mit dem Mod Cape Provider."
                            ),
                            None => "Du trägst kein Astra-Cape mehr.".into(),
                        },
                    ),
                );
            }
            Message::Worn(_, Err(e)) => {
                self.busy = None;
                let expired = e == EXPIRED;
                self.error = Some(e);
                if expired {
                    return (Task::none(), Outcome::SessionExpired);
                }
            }
            Message::DismissError => self.error = None,
            Message::Foreign(on) => {
                self.foreign = on;
                return (Task::none(), Outcome::Foreign(on));
            }
            Message::Presence(on) => {
                self.presence = on;
                return (Task::none(), Outcome::Presence(on));
            }
            Message::CopyShare => {
                return (
                    iced::clipboard::write(share_entry()),
                    Outcome::Notice(
                        "Kopiert",
                        "Deine Freunde fügen das in Cape Provider unter config/cape-provider/config.json bei „remoteCustomProviders“ ein.".into(),
                    ),
                );
            }
        }
        (Task::none(), Outcome::None)
    }

    /// `clock`: time since the app started, `None` with animations switched off (stills only).
    pub fn view<'a>(
        &'a self,
        skin: &'a SkinState,
        uuid: Option<&'a str>,
        pulse: f32,
        clock: Option<Duration>,
    ) -> Element<'a, Message> {
        let header = column![
            text(Route::Capes.label())
                .size(size::SECTION)
                .font(theme::FONT_SEMIBOLD),
            text("Die Astra-Cape-Sammlung. Wähle ein Design, sieh es dir in 3D an und lege es an – andere Spieler sehen es im Spiel mit dem Mod Cape Provider, animierte Capes inklusive.")
                .size(size::BODY)
                .color(color::TEXT_SECONDARY),
        ]
        .spacing(space::SM);

        let mut gallery = column![].spacing(space::MD);
        if let Some(e) = &self.error {
            gallery = gallery.push(error_banner(e));
        }
        gallery = gallery.push(match &self.catalog {
            Catalog::Loading => grid((0..6).map(|_| skeleton_card(pulse)).collect()),
            Catalog::Failed => widget::state_card(
                Icon::WifiOff,
                color::WARN,
                "Capes konnten nicht geladen werden",
                "Keine Verbindung zum Cape-Katalog. Prüfe deine Internetverbindung.",
                Some((Icon::Refresh, "Erneut versuchen", Message::Retry)),
            ),
            Catalog::Ready(_) => {
                let visible = self.visible();
                if visible.is_empty() {
                    self.empty_state()
                } else {
                    grid(
                        visible
                            .into_iter()
                            .map(|c| self.card(c, uuid, clock))
                            .collect(),
                    )
                }
            }
        });
        gallery = gallery.push(self.visibility());

        let body = row![
            self.preview(skin, uuid, clock),
            // The toolbar stays in place; only the cards scroll (with room for the scrollbar).
            column![
                self.toolbar(),
                scrollable(container(gallery).padding(iced::padding::right(space::LG)))
                    .height(Fill)
                    .width(Fill),
            ]
            .spacing(space::MD)
            .width(Fill)
        ]
        .spacing(space::XL)
        .height(Fill);

        container(column![header, body].spacing(space::XL).max_width(1100.0))
            .center_x(Fill)
            .padding([space::X3, space::XXL])
            .height(Fill)
            .into()
    }

    /// Search, category and order on top; the kind filter and the result count below.
    fn toolbar(&self) -> Element<'_, Message> {
        let mut categories: Vec<String> = self.list().iter().map(|c| c.category.clone()).collect();
        categories.sort();
        categories.dedup();
        let choices: Vec<CategoryChoice> = std::iter::once(CategoryChoice(None))
            .chain(categories.into_iter().map(|c| CategoryChoice(Some(c))))
            .collect();
        let search = text_input("Name, Stil oder Kategorie suchen", &self.search)
            .on_input(Message::Search)
            .padding(10)
            .size(size::SMALL)
            .style(theme::input)
            .width(Fill);
        let category = pick_list(choices, Some(CategoryChoice(self.category.clone())), |c| {
            Message::Category(c.0)
        })
        .padding(10)
        .text_size(size::SMALL)
        .style(theme::select)
        .menu_style(theme::select_menu)
        .width(170);
        let sort = pick_list(Sort::ALL, Some(self.sort), Message::Sort)
            .padding(10)
            .text_size(size::SMALL)
            .style(theme::select)
            .menu_style(theme::select_menu)
            .width(160);

        let filter = |label: &str, f: Filter| {
            (
                label.to_string(),
                self.filter == f,
                Some(Message::Filter(f)),
            )
        };
        let total = self.list().len();
        let shown = self.visible().len();
        let count = if total == 0 {
            String::new()
        } else if shown == total {
            format!("{total} Capes")
        } else {
            format!("{shown} von {total}")
        };
        column![
            row![search, category, sort]
                .spacing(space::SM)
                .align_y(Center),
            row![
                container(ui::segments(vec![
                    filter("Alle", Filter::All),
                    filter("Animiert", Filter::Animated),
                    filter("Statisch", Filter::Static),
                    filter("Favoriten", Filter::Favorites),
                ]))
                .width(380),
                Space::new().width(Fill),
                text(count).size(size::SMALL).color(color::TEXT_MUTED),
            ]
            .align_y(Center),
        ]
        .spacing(space::SM)
        .into()
    }

    fn empty_state(&self) -> Element<'_, Message> {
        if self.filter == Filter::Favorites && self.favorites.is_empty() {
            return widget::state_card(
                Icon::Star,
                color::ACCENT,
                "Noch keine Favoriten",
                "Markiere Capes in der Vorschau mit dem Stern – sie erscheinen dann hier.",
                None,
            );
        }
        widget::state_card(
            Icon::Search,
            color::ACCENT,
            "Keine passenden Capes",
            "Versuche einen anderen Suchbegriff oder setze die Filter zurück.",
            None,
        )
    }

    fn card<'a>(
        &'a self,
        c: &'a Cape,
        uuid: Option<&str>,
        clock: Option<Duration>,
    ) -> Element<'a, Message> {
        let worn = self.worn(c);
        let locked =
            uuid.is_some_and(|u| !c.allowed(u)) || (uuid.is_none() && c.access != "everyone");
        let art: Element<'a, Message> = match self.art(&c.id, clock) {
            Some(a) => image(a.thumb.clone())
                .filter_method(if a.hd {
                    image::FilterMethod::Linear
                } else {
                    image::FilterMethod::Nearest
                })
                .width(THUMB.0)
                .height(THUMB.1)
                .into(),
            None => widget::skeleton(THUMB.0, THUMB.1, 4.0, 0.3),
        };
        // Badges on the picture: new on the left; animated and favourite on the right.
        let mut left = row![];
        if self.is_new(c) {
            left = left.push(widget::tag("Neu"));
        }
        let mut right = row![].spacing(4);
        if c.animation.is_some() {
            right = right.push(icon(Icon::Sparkles, 14.0, color::ACCENT));
        }
        if self.favorites.contains(&c.id) {
            right = right.push(icon(Icon::StarFilled, 14.0, color::ACCENT));
        }
        let picture = stack![
            container(art).center_x(Fill).padding([space::SM, 0.0]),
            row![left, Space::new().width(Fill), right],
        ];
        // State in words, not only colour.
        let state: Element<'a, Message> = if worn {
            row![
                icon(Icon::Check, 12.0, color::OK),
                text("Angelegt").size(size::CAPTION).color(color::OK)
            ]
            .spacing(4)
            .align_y(Center)
            .into()
        } else if locked {
            row![
                icon(Icon::Lock, 12.0, color::TEXT_MUTED),
                text("Nicht freigeschaltet")
                    .size(size::CAPTION)
                    .color(color::TEXT_MUTED)
            ]
            .spacing(4)
            .align_y(Center)
            .into()
        } else {
            text(if c.animation.is_some() {
                format!("{} · Animiert", c.category)
            } else {
                c.category.clone()
            })
            .size(size::CAPTION)
            .color(color::TEXT_MUTED)
            .into()
        };
        button(
            column![
                picture,
                text(c.name.as_str())
                    .size(size::SMALL)
                    .font(theme::FONT_SEMIBOLD),
                state,
            ]
            .spacing(space::XS)
            .align_x(Center),
        )
        .padding(space::MD)
        .width(Fill)
        .style(theme::tile(self.selected.as_deref() == Some(c.id.as_str())))
        .on_press(Message::Select(c.id.clone()))
        .into()
    }

    fn preview<'a>(
        &'a self,
        skin: &'a SkinState,
        uuid: Option<&'a str>,
        clock: Option<Duration>,
    ) -> Element<'a, Message> {
        let selected = self.selected.as_deref().and_then(|id| self.cape(id));
        let figure: Element<'a, Message> = match skin {
            SkinState::Ready(s) => shader(SkinView {
                skin: Arc::clone(s),
                cape: selected
                    .and_then(|c| self.art(&c.id, clock))
                    .map(|a| Arc::clone(&a.texture)),
                turn: BACK_VIEW,
            })
            .width(Fill)
            .height(320)
            .into(),
            _ => container(widget::skeleton(120, 240, 12.0, 0.3))
                .center_x(Fill)
                .height(320)
                .into(),
        };
        let mut info = column![].spacing(space::SM).align_x(Center);
        if let Some(c) = selected {
            let favorite = self.favorites.contains(&c.id);
            info = info.push(
                row![
                    text(c.name.as_str())
                        .size(size::TITLE)
                        .font(theme::FONT_SEMIBOLD),
                    ui::icon_button(
                        if favorite {
                            Icon::StarFilled
                        } else {
                            Icon::Star
                        },
                        if favorite {
                            "Aus Favoriten entfernen"
                        } else {
                            "Zu Favoriten"
                        },
                        Message::Favorite(c.id.clone()),
                    ),
                ]
                .spacing(space::XS)
                .align_y(Center),
            );
            let mut tags = row![widget::tag(c.category.as_str())].spacing(space::XS);
            if c.animation.is_some() {
                tags = tags.push(widget::tag("Animiert"));
            }
            if self.is_new(c) {
                tags = tags.push(widget::tag("Neu"));
            }
            info = info.push(tags);
            if !c.description.is_empty() {
                info = info.push(
                    text(c.description.as_str())
                        .size(size::SMALL)
                        .color(color::TEXT_SECONDARY)
                        .center(),
                );
            }
            let byline = match (c.author.is_empty(), date_label(&c.added)) {
                (false, Some(d)) => format!("Von {} · {d}", c.author),
                (false, None) => format!("Von {}", c.author),
                (true, Some(d)) => d,
                (true, None) => String::new(),
            };
            if !byline.is_empty() {
                info = info.push(text(byline).size(size::CAPTION).color(color::TEXT_MUTED));
            }
            let worn = self.worn(c);
            let allowed = uuid.is_some_and(|u| c.allowed(u));
            let action: Element<'a, Message> = if uuid.is_none() {
                text("Melde dich an, um Capes anzulegen.")
                    .size(size::SMALL)
                    .color(color::TEXT_MUTED)
                    .into()
            } else if worn {
                ui::secondary(
                    None,
                    if self.busy == Some(None) {
                        "Wird abgelegt …"
                    } else {
                        "Cape ablegen"
                    },
                    self.busy.is_none().then_some(Message::Wear(None)),
                )
            } else if !allowed {
                row![
                    icon(Icon::Lock, 14.0, color::TEXT_MUTED),
                    text("Dieses Cape ist nicht für dein Konto freigeschaltet.")
                        .size(size::SMALL)
                        .color(color::TEXT_MUTED)
                ]
                .spacing(6)
                .align_y(Center)
                .into()
            } else {
                let busy_here = self
                    .busy
                    .as_ref()
                    .is_some_and(|b| b.as_deref() == Some(c.id.as_str()));
                ui::action(
                    Icon::Check,
                    if busy_here {
                        "Wird angelegt …"
                    } else {
                        "Cape anlegen"
                    },
                    self.busy
                        .is_none()
                        .then(|| Message::Wear(Some(c.id.clone()))),
                )
            };
            info = info.push(Space::new().height(space::XS)).push(action);
        }
        let hint = text("Ziehen zum Drehen · Rückansicht")
            .size(size::CAPTION)
            .color(color::TEXT_MUTED);
        let visibility = text("Im Spiel sichtbar mit Fabric + Cape Provider und Astra Capes (Astra Mods installieren beides). Forge/NeoForge: nur hier in der Vorschau.")
            .size(size::CAPTION)
            .color(color::TEXT_MUTED)
            .center();
        container(
            column![
                stack![figure, container(hint).align_bottom(320).center_x(Fill)],
                info,
                Space::new().height(Fill),
                visibility,
            ]
            .spacing(space::MD)
            .align_x(Center)
            .height(Fill),
        )
        .padding(space::LG)
        .width(PREVIEW_WIDTH)
        .height(Fill)
        .style(theme::card)
        .into()
    }

    /// Who sees which capes: the services switch and the line for friends without Astra.
    fn visibility(&self) -> Element<'_, Message> {
        let heading = |t: &'static str| text(t).size(size::BODY).font(theme::FONT_SEMIBOLD);
        let note = |t: &'static str| text(t).size(size::SMALL).color(color::TEXT_SECONDARY);
        let foreign = row![
            column![
                heading("Capes anderer Dienste anzeigen"),
                note("Zeigt im Spiel zusätzlich Capes von OptiFine, MinecraftCapes, LabyMod und Cosmetica. Astra-Capes haben Vorrang. Gilt ab dem nächsten Start einer Instanz."),
            ]
            .spacing(space::XS)
            .width(Fill),
            toggler(self.foreign).on_toggle(Message::Foreign),
        ]
        .spacing(space::LG)
        .align_y(Center);
        let share = row![
            column![
                heading("Für Freunde ohne Astra"),
                note("Wer den Mod Cape Provider nutzt, sieht dein Astra-Cape auch ohne Astra Client – animiert, mit dieser Zeile in seiner Cape-Provider-Konfiguration."),
            ]
            .spacing(space::XS)
            .width(Fill),
            widget::secondary_button(Icon::FileText, "Zeile kopieren", Message::CopyShare),
        ]
        .spacing(space::LG)
        .align_y(Center);
        let presence = row![
            column![
                heading("Als Astra-Spieler erkennbar"),
                note("Andere Astra-Spieler sehen im Spiel ✦ Astra an deinem Namen und in der Tabliste, solange du mit Astra spielst. Übertragen wird nur „spielt gerade mit Astra“."),
            ]
            .spacing(space::XS)
            .width(Fill),
            toggler(self.presence).on_toggle(Message::Presence),
        ]
        .spacing(space::LG)
        .align_y(Center);
        container(column![foreign, presence, share].spacing(space::MD))
            .padding(space::LG)
            .style(theme::card)
            .into()
    }
}

/// The `remoteCustomProviders` entry for Cape Provider, as one line of JSON.
fn share_entry() -> String {
    astra_core::astra_mods::cape_provider_remote_entry().to_string()
}

const EXPIRED: &str = "Deine Anmeldung ist abgelaufen. Melde dich erneut an.";

/// The outer side of the cape (what others see): 10×16 cape pixels at the texture's own
/// resolution (an HD cape keeps its detail). Returns width, height and RGBA.
fn outer_face(t: &Texture) -> (u32, u32, Vec<u8>) {
    let s = (t.width / 64).max(1) as usize;
    let (w, h) = (10 * s, 16 * s);
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let start = ((s + y) * t.width as usize + s) * 4;
        match t.rgba.get(start..start + w * 4) {
            Some(row) => out.extend_from_slice(row),
            None => out.resize(out.len() + w * 4, 0),
        }
    }
    (w as u32, h as u32, out)
}

/// Days since 1970 of a `YYYY-MM-DD` date (proleptic Gregorian calendar).
fn days(date: &str) -> Option<i64> {
    let mut parts = date.splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Howard Hinnant's days_from_civil.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// `2026-12-11` → `11.12.2026`.
fn date_label(date: &str) -> Option<String> {
    days(date)?;
    let mut p = date.splitn(3, '-');
    let (y, m, d) = (p.next()?, p.next()?, p.next()?);
    Some(format!("{d}.{m}.{y}"))
}

fn grid(cards: Vec<Element<'_, Message>>) -> Element<'_, Message> {
    let mut rows = column![].spacing(space::MD);
    let mut cards = cards.into_iter().peekable();
    while cards.peek().is_some() {
        let mut r = row![].spacing(space::MD);
        for _ in 0..COLUMNS {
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
            widget::skeleton(THUMB.0, THUMB.1, 4.0, pulse),
            widget::skeleton(90, 12, 6.0, pulse)
        ]
        .spacing(space::SM)
        .align_x(Center),
    )
    .center_x(Fill)
    .padding(space::MD)
    .style(theme::card)
    .into()
}

fn error_banner(e: &str) -> Element<'_, Message> {
    container(
        row![
            icon(Icon::TriangleAlert, 16.0, color::WARN),
            text(e).size(size::SMALL).width(Fill),
            ui::icon_button(Icon::X, "Ausblenden", Message::DismissError),
        ]
        .spacing(space::SM)
        .align_y(Center),
    )
    .padding([space::XS, space::MD])
    .style(theme::inline_error)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cape(id: &str, category: &str, access: &str) -> Cape {
        Cape {
            id: id.into(),
            name: id.to_uppercase(),
            description: String::new(),
            category: category.into(),
            texture: format!("textures/{id}.png"),
            access: access.into(),
            owners: vec!["me".into()],
            author: String::new(),
            added: String::new(),
            animation: None,
        }
    }

    fn animated(id: &str, added: &str) -> Cape {
        Cape {
            added: added.into(),
            animation: Some(capes::Animation {
                texture: format!("textures/{id}.anim.png"),
                frames: 2,
                frame_ms: 100,
            }),
            ..cape(id, "Kosmos", "everyone")
        }
    }

    fn state() -> State {
        State::new(
            &astra_core::Paths {
                root: std::env::temp_dir().join("astra-capes-page"),
            },
            false,
            Vec::new(),
            true,
        )
    }

    fn ids(s: &State) -> Vec<&str> {
        s.visible().iter().map(|c| c.id.as_str()).collect()
    }

    fn tex(v: u8) -> Texture {
        Texture {
            rgba: vec![v; 64 * 32 * 4],
            width: 64,
            height: 32,
        }
    }

    #[test]
    fn services_switch_reports_to_the_app_and_share_line_is_valid_json() {
        let mut s = state();
        let (_, out) = s.update(Message::Foreign(true), Some("me"));
        assert_eq!(out, Outcome::Foreign(true));
        let (_, out) = s.update(Message::Presence(false), Some("me"));
        assert_eq!(out, Outcome::Presence(false));
        assert!(!s.presence);
        assert!(s.foreign);
        let line = share_entry();
        assert!(
            line.starts_with('{')
                && line.contains(r#""id":"astra""#)
                && line.contains("/v1/animated/$id")
                && line.contains(r#""textureResolverId":"sprite""#)
        );
        let (_, out) = s.update(Message::CopyShare, Some("me"));
        assert!(matches!(out, Outcome::Notice("Kopiert", _)));
    }

    #[test]
    fn filters_by_category_and_search_and_selects_the_worn_cape() {
        let mut s = state();
        let _ = s.update(Message::Current(Ok(Some("nebula".into()))), Some("me"));
        let _ = s.update(
            Message::Catalog(Ok(vec![
                cape("astra", "Astra", "everyone"),
                cape("nebula", "Astra", "everyone"),
                cape("winter", "Saison", "everyone"),
            ])),
            Some("me"),
        );
        assert_eq!(s.selected.as_deref(), Some("nebula"));
        let _ = s.update(Message::Category(Some("Saison".into())), None);
        assert_eq!(s.visible().len(), 1);
        let _ = s.update(Message::Category(None), None);
        let _ = s.update(Message::Search("ebul".into()), None);
        assert_eq!(ids(&s), ["nebula"]);
        // The category is searchable too.
        let _ = s.update(Message::Search("saison".into()), None);
        assert_eq!(ids(&s), ["winter"]);
    }

    #[test]
    fn kind_filter_favorites_and_sorting() {
        let mut s = state();
        let _ = s.update(
            Message::Catalog(Ok(vec![
                cape("zeta", "Astra", "everyone"),
                animated("nova", "2026-12-11"),
                animated("komet", "2026-11-02"),
                cape("alpha", "Astra", "everyone"),
            ])),
            Some("me"),
        );
        let _ = s.update(Message::Filter(Filter::Animated), None);
        assert_eq!(ids(&s), ["nova", "komet"]);
        let _ = s.update(Message::Filter(Filter::Static), None);
        assert_eq!(ids(&s), ["zeta", "alpha"]);

        let _ = s.update(Message::Filter(Filter::Favorites), None);
        assert!(s.visible().is_empty());
        let (_, out) = s.update(Message::Favorite("komet".into()), None);
        assert_eq!(out, Outcome::Favorites(vec!["komet".into()]));
        assert_eq!(ids(&s), ["komet"]);
        let (_, out) = s.update(Message::Favorite("komet".into()), None);
        assert_eq!(
            out,
            Outcome::Favorites(Vec::new()),
            "a second click removes it"
        );

        let _ = s.update(Message::Filter(Filter::All), None);
        let _ = s.update(Message::Sort(Sort::Newest), None);
        assert_eq!(ids(&s), ["nova", "komet", "zeta", "alpha"]);
        let _ = s.update(Message::Sort(Sort::Name), None);
        assert_eq!(ids(&s), ["alpha", "komet", "nova", "zeta"]);
    }

    #[test]
    fn animated_capes_play_their_frames_and_fall_back_to_the_still() {
        let mut s = state();
        let _ = s.update(Message::Catalog(Ok(vec![animated("nova", "")])), Some("me"));
        let _ = s.update(Message::Texture("nova".into(), Ok(Arc::new(tex(1)))), None);
        let still = |s: &State, t| s.art("nova", t).unwrap().texture.rgba[0];
        // Before the frames arrive the still shows, also while the clock runs.
        assert_eq!(still(&s, Some(Duration::from_millis(150))), 1);
        assert!(!s.animating());
        let _ = s.update(
            Message::Frames("nova".into(), Ok(Some(vec![tex(10), tex(20)]))),
            None,
        );
        assert!(s.animating());
        assert_eq!(still(&s, Some(Duration::ZERO)), 10);
        assert_eq!(still(&s, Some(Duration::from_millis(150))), 20);
        assert_eq!(still(&s, Some(Duration::from_millis(250))), 10, "loops");
        // Animations off (reduced motion): the still texture.
        assert_eq!(still(&s, None), 1);
    }

    #[test]
    fn new_badge_and_dates() {
        assert_eq!(days("1970-01-01"), Some(0));
        assert_eq!(days("2026-12-11"), Some(20_798));
        assert_eq!(
            days("2024-03-01").unwrap() - days("2024-02-28").unwrap(),
            2,
            "leap year"
        );
        assert_eq!(days("gestern"), None);
        assert_eq!(days("2026-13-01"), None);
        assert_eq!(date_label("2026-12-11").as_deref(), Some("11.12.2026"));
        let mut s = state();
        s.today = days("2026-12-20").unwrap();
        assert!(s.is_new(&animated("a", "2026-12-11")));
        assert!(!s.is_new(&animated("b", "2026-10-01")));
        assert!(!s.is_new(&animated("c", "")));
    }

    #[test]
    fn wearing_is_one_request_at_a_time_and_success_updates_the_state() {
        let mut s = state();
        let _ = s.update(
            Message::Catalog(Ok(vec![cape("astra", "Astra", "everyone")])),
            Some("me"),
        );
        let _ = s.update(Message::Wear(Some("astra".into())), Some("me"));
        assert!(s.busy.is_some());
        // A second click while busy sends nothing.
        let before = s.busy.clone();
        let _ = s.update(Message::Wear(None), Some("me"));
        assert_eq!(s.busy, before);
        let (_, out) = s.update(Message::Worn(Some("astra".into()), Ok(())), Some("me"));
        assert!(matches!(out, Outcome::Notice("Cape angelegt", _)));
        assert_eq!(s.current, Some(Some("astra".into())));
        let (_, out) = s.update(Message::Worn(None, Err(EXPIRED.into())), Some("me"));
        assert_eq!(out, Outcome::SessionExpired);
    }

    #[test]
    fn outer_face_reads_standard_and_hd_textures() {
        let mut t = tex(0);
        t.rgba[(64 + 1) * 4..(64 + 1) * 4 + 4].copy_from_slice(&[1, 2, 3, 255]);
        let (w, h, face) = outer_face(&t);
        assert_eq!((w, h), (10, 16));
        assert_eq!(&face[..4], &[1, 2, 3, 255]);
        let hd = Texture {
            rgba: vec![9; 256 * 128 * 4],
            width: 256,
            height: 128,
        };
        let (w, h, face) = outer_face(&hd);
        assert_eq!((w, h), (40, 64), "HD keeps its detail");
        assert_eq!(face.len(), 40 * 64 * 4);
    }
}
