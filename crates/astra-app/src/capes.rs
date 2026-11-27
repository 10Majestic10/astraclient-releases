//! Capes page (Phase 9): Astra's own cape designs. The catalog comes from GitHub Pages (new
//! capes need no client release), the player's choice is stored by the Astra cape service and
//! shown in game by Cape Provider + Astra Capes. The 3D preview wears the selected cape on the
//! player's own skin, turned to show the back.

use std::collections::HashMap;
use std::sync::Arc;

use astra_core::auth::{self, AuthError, Restored};
use astra_core::capes::{self, Cape, SelectError, Texture};
use iced::widget::{
    Space, button, column, container, image, row, scrollable, shader, stack, text, text_input,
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

#[derive(Debug, Clone)]
pub enum Message {
    Catalog(Result<Vec<Cape>, String>),
    Texture(String, Result<Arc<Texture>, String>),
    Current(Result<Option<String>, String>),
    Retry,
    Search(String),
    Category(Option<String>),
    Select(String),
    Wear(Option<String>),
    Worn(Option<String>, Result<(), String>),
    DismissError,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    None,
    SessionExpired,
    Notice(&'static str, String),
}

#[derive(Debug, Clone, PartialEq)]
enum Catalog {
    Loading,
    Ready(Vec<Cape>),
    Failed,
}

pub struct State {
    cache_dir: std::path::PathBuf,
    root: std::path::PathBuf,
    catalog: Catalog,
    textures: HashMap<String, (Arc<Texture>, image::Handle)>,
    /// What the service says the player wears; `None` inside = no cape. Outer `None` = unknown.
    current: Option<Option<String>>,
    selected: Option<String>,
    search: String,
    category: Option<String>,
    /// The choice being sent (`Some(None)` = taking the cape off).
    busy: Option<Option<String>>,
    error: Option<String>,
    loaded: bool,
}

impl State {
    pub fn new(paths: &astra_core::Paths) -> Self {
        Self {
            cache_dir: paths.cache_dir(),
            root: paths.root.clone(),
            catalog: Catalog::Loading,
            textures: HashMap::new(),
            current: None,
            selected: None,
            search: String::new(),
            category: None,
            busy: None,
            error: None,
            loaded: false,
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

    fn visible(&self) -> Vec<&Cape> {
        let Catalog::Ready(list) = &self.catalog else {
            return Vec::new();
        };
        let q = self.search.trim().to_lowercase();
        list.iter()
            .filter(|c| self.category.as_ref().is_none_or(|k| &c.category == k))
            .filter(|c| {
                q.is_empty()
                    || c.name.to_lowercase().contains(&q)
                    || c.description.to_lowercase().contains(&q)
            })
            .collect()
    }

    fn cape(&self, id: &str) -> Option<&Cape> {
        match &self.catalog {
            Catalog::Ready(list) => list.iter().find(|c| c.id == id),
            _ => None,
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
                        Task::perform(
                            async move { capes::texture(&cape, &cache).await.map(Arc::new) },
                            {
                                let id = c.id.clone();
                                move |r| Message::Texture(id.clone(), r)
                            },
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
                let thumb = image::Handle::from_rgba(10, 16, outer_face(&t));
                self.textures.insert(id, (t, thumb));
            }
            Message::Texture(id, Err(e)) => tracing::warn!("cape texture {id} unavailable: {e}"),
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
            Message::Select(id) => self.selected = Some(id),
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
                                "Du trägst jetzt „{n}“. Andere sehen es mit Cape Provider und Astra Capes."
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
        }
        (Task::none(), Outcome::None)
    }

    pub fn view<'a>(
        &'a self,
        skin: &'a SkinState,
        uuid: Option<&'a str>,
        pulse: f32,
    ) -> Element<'a, Message> {
        let header = column![
            text(Route::Capes.label())
                .size(size::SECTION)
                .font(theme::FONT_SEMIBOLD),
            text("Eigene Astra-Capes. Wähle ein Design, sieh es dir in 3D an und lege es an – andere Spieler sehen es im Spiel mit Cape Provider.")
                .size(size::BODY)
                .color(color::TEXT_SECONDARY),
        ]
        .spacing(space::SM);

        let mut categories: Vec<String> = match &self.catalog {
            Catalog::Ready(list) => list.iter().map(|c| c.category.clone()).collect(),
            _ => Vec::new(),
        };
        categories.dedup();
        categories.sort();
        categories.dedup();
        let mut segments = vec![(
            "Alle".to_string(),
            self.category.is_none(),
            Some(Message::Category(None)),
        )];
        segments.extend(categories.into_iter().map(|c| {
            (
                c.clone(),
                self.category.as_ref() == Some(&c),
                Some(Message::Category(Some(c))),
            )
        }));
        let tools = row![
            ui::segments(segments),
            Space::new().width(Fill),
            text_input("Capes durchsuchen", &self.search)
                .on_input(Message::Search)
                .padding(10)
                .size(size::SMALL)
                .style(theme::input)
                .width(240),
        ]
        .spacing(space::MD)
        .align_y(Center);

        let mut gallery = column![tools].spacing(space::MD);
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
                    widget::state_card(
                        Icon::Search,
                        color::ACCENT,
                        "Keine passenden Capes",
                        "Versuche einen anderen Suchbegriff oder wähle „Alle“.",
                        None,
                    )
                } else {
                    grid(visible.into_iter().map(|c| self.card(c, uuid)).collect())
                }
            }
        });

        let body = row![
            self.preview(skin, uuid),
            scrollable(gallery).height(Fill).width(Fill)
        ]
        .spacing(space::XL)
        .height(Fill);

        container(column![header, body].spacing(space::XL).max_width(1100.0))
            .center_x(Fill)
            .padding([space::X3, space::XXL])
            .height(Fill)
            .into()
    }

    fn card<'a>(&'a self, c: &'a Cape, uuid: Option<&str>) -> Element<'a, Message> {
        let worn = self
            .current
            .as_ref()
            .is_some_and(|w| w.as_deref() == Some(c.id.as_str()));
        let locked =
            uuid.is_some_and(|u| !c.allowed(u)) || (uuid.is_none() && c.access != "everyone");
        let art: Element<'a, Message> = match self.textures.get(&c.id) {
            Some((_, thumb)) => image(thumb.clone())
                .filter_method(image::FilterMethod::Nearest)
                .width(50)
                .height(80)
                .into(),
            None => widget::skeleton(50, 80, 4.0, 0.3),
        };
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
            text(c.category.as_str())
                .size(size::CAPTION)
                .color(color::TEXT_MUTED)
                .into()
        };
        button(
            column![
                container(art).center_x(Fill).padding([space::SM, 0.0]),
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

    fn preview<'a>(&'a self, skin: &'a SkinState, uuid: Option<&'a str>) -> Element<'a, Message> {
        let selected = self.selected.as_deref().and_then(|id| self.cape(id));
        let figure: Element<'a, Message> = match skin {
            SkinState::Ready(s) => shader(SkinView {
                skin: Arc::clone(s),
                cape: selected
                    .and_then(|c| self.textures.get(&c.id))
                    .map(|(t, _)| Arc::clone(t)),
                turn: BACK_VIEW,
            })
            .width(Fill)
            .height(340)
            .into(),
            _ => container(widget::skeleton(120, 240, 12.0, 0.3))
                .center_x(Fill)
                .height(340)
                .into(),
        };
        let mut info = column![].spacing(space::SM).align_x(Center);
        if let Some(c) = selected {
            info = info.push(
                text(c.name.as_str())
                    .size(size::TITLE)
                    .font(theme::FONT_SEMIBOLD),
            );
            if !c.description.is_empty() {
                info = info.push(
                    text(c.description.as_str())
                        .size(size::SMALL)
                        .color(color::TEXT_SECONDARY)
                        .center(),
                );
            }
            let worn = self
                .current
                .as_ref()
                .is_some_and(|w| w.as_deref() == Some(c.id.as_str()));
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
                stack![figure, container(hint).align_bottom(340).center_x(Fill)],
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
}

const EXPIRED: &str = "Deine Anmeldung ist abgelaufen. Melde dich erneut an.";

/// The outer side of the cape (what others see): 10×16 in the 64×32 layout, at any resolution.
fn outer_face(t: &Texture) -> Vec<u8> {
    let scale = (t.width / 64).max(1) as usize;
    let mut out = Vec::with_capacity(10 * 16 * 4);
    for y in 0..16 {
        for x in 0..10 {
            let (sx, sy) = ((1 + x) * scale, (1 + y) * scale);
            let i = (sy * t.width as usize + sx) * 4;
            out.extend_from_slice(t.rgba.get(i..i + 4).unwrap_or(&[0, 0, 0, 0]));
        }
    }
    out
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
            widget::skeleton(50, 80, 4.0, pulse),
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
        }
    }

    fn state() -> State {
        State::new(&astra_core::Paths {
            root: std::env::temp_dir().join("astra-capes-page"),
        })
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
        let _ = s.update(Message::Search("ast".into()), None);
        assert_eq!(
            s.visible()
                .iter()
                .map(|c| c.id.as_str())
                .collect::<Vec<_>>(),
            ["astra"]
        );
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
        let mut t = Texture {
            rgba: vec![0; 64 * 32 * 4],
            width: 64,
            height: 32,
        };
        t.rgba[(64 + 1) * 4..(64 + 1) * 4 + 4].copy_from_slice(&[1, 2, 3, 255]);
        assert_eq!(&outer_face(&t)[..4], &[1, 2, 3, 255]);
        let hd = Texture {
            rgba: vec![9; 128 * 64 * 4],
            width: 128,
            height: 64,
        };
        assert_eq!(outer_face(&hd).len(), 10 * 16 * 4);
    }
}
