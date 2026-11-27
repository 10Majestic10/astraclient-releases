//! Skins page (Phase 9): the player's skin library with a 3D preview. Activating a skin sets it
//! on the Minecraft account through Mojang's API, so every server and client shows it.
//! The skin currently on the account is recognised by its pixels and marked "Aktiv".

use std::path::PathBuf;
use std::sync::Arc;

use astra_core::auth::{self, AuthError, Profile, Restored};
use astra_core::skin::Skin;
use astra_core::skins::{self, Entry};
use iced::widget::{Space, button, column, container, image, row, scrollable, shader, stack, text};
use iced::{Center, Element, Fill, Task};

use crate::icon::{Icon, icon};
use crate::instances::ui;
use crate::route::Route;
use crate::skin::{SkinState, SkinView};
use crate::theme::{self, color, size, space};
use crate::widget;

const COLUMNS: usize = 4;
const PREVIEW_WIDTH: f32 = 300.0;

#[derive(Debug, Clone)]
pub enum Message {
    Loaded(Vec<(Entry, Vec<u8>)>),
    Add,
    Picked(Option<(String, Vec<u8>)>),
    Added(Result<Entry, String>),
    SaveCurrent,
    Select(String),
    Slim(bool),
    Activate,
    Activated(Result<Profile, AuthError>),
    Remove,
    ConfirmRemove,
    CancelRemove,
    Removed(Result<String, String>),
    DismissError,
}

/// What `App` has to do after a message.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    None,
    /// The account's skin changed: reload profile skin and avatar.
    ProfileChanged(Profile),
    SessionExpired,
    Notice(&'static str, String),
}

struct Item {
    entry: Entry,
    skin: Arc<Skin>,
    thumb: image::Handle,
}

impl Item {
    fn new(entry: Entry, rgba: Vec<u8>) -> Self {
        let thumb = image::Handle::from_rgba(16, 32, skins::front_view(&rgba, entry.slim));
        let skin = Arc::new(Skin {
            rgba,
            slim: entry.slim,
        });
        Self { entry, skin, thumb }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Busy {
    Adding,
    Activating,
    Removing,
}

pub struct State {
    root: PathBuf,
    items: Option<Vec<Item>>,
    selected: Option<String>,
    busy: Option<Busy>,
    confirm_remove: bool,
    error: Option<String>,
}

impl State {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            items: None,
            selected: None,
            busy: None,
            confirm_remove: false,
            error: None,
        }
    }

    /// Loads the library the first time the page opens.
    pub fn enter(&self) -> Task<Message> {
        if self.items.is_some() {
            return Task::none();
        }
        let root = self.root.clone();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    skins::list(&root)
                        .into_iter()
                        .filter_map(|e| {
                            let (_, skin) = skins::load(&root, &e).ok()?;
                            Some((e, skin.rgba))
                        })
                        .collect()
                })
                .await
                .unwrap_or_default()
            },
            Message::Loaded,
        )
    }

    fn selected(&self) -> Option<&Item> {
        let items = self.items.as_ref()?;
        self.selected
            .as_ref()
            .and_then(|id| items.iter().find(|i| &i.entry.id == id))
            .or(items.first())
    }

    fn is_active(item: &Item, account: Option<&Skin>) -> bool {
        account.is_some_and(|a| {
            a.slim == item.entry.slim && skins::same_pixels(&a.rgba, &item.skin.rgba)
        })
    }

    /// The account skin, if it is not in the library yet (offered as "Aktuellen Skin speichern").
    fn unsaved_account_skin<'a>(&self, account: Option<&'a Skin>) -> Option<&'a Skin> {
        let a = account?;
        let items = self.items.as_ref()?;
        (!items.iter().any(|i| Self::is_active(i, Some(a)))).then_some(a)
    }

    /// Esc closes the removal question. `true` when it did.
    pub fn escape(&mut self) -> bool {
        std::mem::take(&mut self.confirm_remove)
    }

    pub fn update(
        &mut self,
        message: Message,
        account: Option<&Skin>,
        signed_in: bool,
    ) -> (Task<Message>, Outcome) {
        match message {
            Message::Loaded(list) => {
                self.items = Some(
                    list.into_iter()
                        .map(|(e, rgba)| Item::new(e, rgba))
                        .collect(),
                );
            }
            Message::Add => {
                self.busy = Some(Busy::Adding);
                return (
                    Task::perform(
                        async {
                            let file = rfd::AsyncFileDialog::new()
                                .set_title("Skin hinzufügen")
                                .add_filter("Minecraft-Skin (PNG)", &["png"])
                                .pick_file()
                                .await?;
                            let name = file
                                .path()
                                .file_stem()
                                .map(|s| s.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            // Real skins are a few KB; a huge file is never read whole.
                            if std::fs::metadata(file.path()).map(|m| m.len()).unwrap_or(0)
                                > 512 * 1024
                            {
                                return Some((name, Vec::new()));
                            }
                            Some((name, file.read().await))
                        },
                        Message::Picked,
                    ),
                    Outcome::None,
                );
            }
            Message::Picked(None) => self.busy = None,
            Message::Picked(Some((name, bytes))) => {
                let root = self.root.clone();
                return (
                    Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                skins::add(&root, &bytes, &name, None)
                            })
                            .await
                            .map_err(|e| e.to_string())?
                        },
                        Message::Added,
                    ),
                    Outcome::None,
                );
            }
            Message::SaveCurrent => {
                if let Some(a) = account {
                    self.busy = Some(Busy::Adding);
                    let (root, rgba, slim) = (self.root.clone(), a.rgba.clone(), a.slim);
                    return (
                        Task::perform(
                            async move {
                                tokio::task::spawn_blocking(move || {
                                    skins::add_rgba(&root, &rgba, "Aktueller Skin", slim)
                                })
                                .await
                                .map_err(|e| e.to_string())?
                            },
                            Message::Added,
                        ),
                        Outcome::None,
                    );
                }
            }
            Message::Added(Ok(entry)) => {
                self.busy = None;
                self.error = None;
                self.selected = Some(entry.id.clone());
                self.items = None;
                return (self.enter(), Outcome::None);
            }
            Message::Added(Err(e)) => {
                self.busy = None;
                self.error = Some(e);
            }
            Message::Select(id) => {
                self.selected = Some(id);
                self.confirm_remove = false;
            }
            Message::Slim(slim) => {
                let Some(item) = self.selected() else {
                    return (Task::none(), Outcome::None);
                };
                let mut entry = item.entry.clone();
                if entry.slim == slim {
                    return (Task::none(), Outcome::None);
                }
                entry.slim = slim;
                let rgba = item.skin.rgba.clone();
                if let Err(e) = skins::update(&self.root, &entry) {
                    self.error = Some(e);
                    return (Task::none(), Outcome::None);
                }
                if let Some(items) = &mut self.items
                    && let Some(i) = items.iter_mut().find(|i| i.entry.id == entry.id)
                {
                    *i = Item::new(entry, rgba);
                }
            }
            Message::Activate => {
                let Some(item) = self.selected() else {
                    return (Task::none(), Outcome::None);
                };
                if !signed_in {
                    self.error = Some(
                        "Melde dich an, um deinen Skin auf deinem Minecraft-Konto zu ändern."
                            .into(),
                    );
                    return (Task::none(), Outcome::None);
                }
                let (root, entry) = (self.root.clone(), item.entry.clone());
                self.busy = Some(Busy::Activating);
                self.error = None;
                return (
                    Task::perform(
                        async move {
                            let session = match auth::restore(&root).await {
                                Restored::Session(s) => s,
                                Restored::Failed(_, e) => return Err(e),
                                Restored::NotSignedIn => return Err(AuthError::Expired),
                            };
                            let (png, _) = skins::load(&root, &entry).map_err(AuthError::Failed)?;
                            auth::set_skin(&session.minecraft_token, png, entry.slim).await
                        },
                        Message::Activated,
                    ),
                    Outcome::None,
                );
            }
            Message::Activated(Ok(profile)) => {
                self.busy = None;
                return (Task::none(), Outcome::ProfileChanged(profile));
            }
            Message::Activated(Err(e)) => {
                self.busy = None;
                tracing::warn!("skin change failed: {e:?}");
                if e == AuthError::Expired {
                    self.error =
                        Some("Deine Anmeldung ist abgelaufen. Melde dich erneut an.".into());
                    return (Task::none(), Outcome::SessionExpired);
                }
                self.error = Some(match e {
                    AuthError::Network(_) => {
                        "Mojang ist gerade nicht erreichbar. Prüfe deine Internetverbindung.".into()
                    }
                    AuthError::Failed(m) => m,
                    _ => "Der Skin konnte nicht gesetzt werden.".into(),
                });
            }
            Message::Remove => self.confirm_remove = true,
            Message::CancelRemove => self.confirm_remove = false,
            Message::ConfirmRemove => {
                self.confirm_remove = false;
                let Some(item) = self.selected() else {
                    return (Task::none(), Outcome::None);
                };
                let (root, id) = (self.root.clone(), item.entry.id.clone());
                self.busy = Some(Busy::Removing);
                return (
                    Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                skins::remove(&root, &id).map(|()| id)
                            })
                            .await
                            .map_err(|e| e.to_string())?
                        },
                        Message::Removed,
                    ),
                    Outcome::None,
                );
            }
            Message::Removed(Ok(id)) => {
                self.busy = None;
                if let Some(items) = &mut self.items {
                    items.retain(|i| i.entry.id != id);
                }
                self.selected = None;
                return (
                    Task::none(),
                    Outcome::Notice("Skin entfernt", "Der Skin wurde aus deiner Bibliothek entfernt. Dein Konto bleibt unverändert.".into()),
                );
            }
            Message::Removed(Err(e)) => {
                self.busy = None;
                self.error = Some(e);
            }
            Message::DismissError => self.error = None,
        }
        (Task::none(), Outcome::None)
    }

    pub fn view<'a>(&'a self, account: &'a SkinState, pulse: f32) -> Element<'a, Message> {
        let account_skin = match account {
            SkinState::Ready(s) => Some(s.as_ref()),
            _ => None,
        };
        let header = row![
            column![
                text(Route::Skins.label())
                    .size(size::SECTION)
                    .font(theme::FONT_SEMIBOLD),
                text("Deine Skins an einem Ort. Ein Klick wählt aus, „Aktivieren“ setzt den Skin auf deinem Minecraft-Konto.")
                    .size(size::BODY)
                    .color(color::TEXT_SECONDARY),
            ]
            .spacing(space::SM)
            .width(Fill),
            widget::primary_button(
                Some(Icon::Plus),
                "Skin hinzufügen",
                (self.busy.is_none()).then_some(Message::Add),
            ),
        ]
        .spacing(space::LG)
        .align_y(Center);

        let mut library = column![].spacing(space::MD);
        if let Some(e) = &self.error {
            library = library.push(error_banner(e));
        }
        if let Some(a) = self.unsaved_account_skin(account_skin) {
            library = library.push(save_current_banner(a, self.busy.is_none()));
        }
        library = library.push(match &self.items {
            None => grid((0..4).map(|_| skeleton_tile(pulse)).collect()),
            Some(items) if items.is_empty() => widget::state_card(
                Icon::Shirt,
                color::ACCENT,
                "Noch keine Skins",
                "Füge einen Skin als PNG-Datei hinzu (64 × 64 Pixel). Du findest Skins zum Beispiel auf NameMC oder gestaltest einen eigenen.",
                self.busy.is_none().then_some((Icon::Plus, "Skin hinzufügen", Message::Add)),
            ),
            Some(items) => {
                let selected = self.selected().map(|i| i.entry.id.as_str());
                grid(
                    items
                        .iter()
                        .map(|i| tile(i, selected == Some(i.entry.id.as_str()), Self::is_active(i, account_skin)))
                        .collect(),
                )
            }
        });

        let body = row![
            self.preview(account_skin),
            scrollable(library).height(Fill).width(Fill),
        ]
        .spacing(space::XL)
        .height(Fill);

        container(column![header, body].spacing(space::XL).max_width(1100.0))
            .center_x(Fill)
            .padding([space::X3, space::XXL])
            .height(Fill)
            .into()
    }

    fn preview<'a>(&'a self, account: Option<&'a Skin>) -> Element<'a, Message> {
        let Some(item) = self.selected() else {
            return container(
                text("Wähle oder füge einen Skin hinzu, um ihn hier in 3D zu sehen.")
                    .size(size::SMALL)
                    .color(color::TEXT_MUTED)
                    .center(),
            )
            .center_x(PREVIEW_WIDTH)
            .center_y(Fill)
            .style(theme::card)
            .into();
        };
        let active = Self::is_active(item, account);
        let figure: Element<'a, Message> = shader(SkinView {
            skin: Arc::clone(&item.skin),
            cape: None,
            turn: 0.0,
        })
        .width(Fill)
        .height(360)
        .into();
        let hint = text("Ziehen zum Drehen")
            .size(size::CAPTION)
            .color(color::TEXT_MUTED);

        let status: Element<'a, Message> = if active {
            row![
                icon(Icon::Check, 16.0, color::OK),
                text("Aktiv auf deinem Konto")
                    .size(size::SMALL)
                    .color(color::OK)
            ]
            .spacing(6)
            .align_y(Center)
            .into()
        } else {
            ui::action(
                Icon::Check,
                if self.busy == Some(Busy::Activating) {
                    "Wird aktiviert …"
                } else {
                    "Aktivieren"
                },
                self.busy.is_none().then_some(Message::Activate),
            )
        };
        let model = ui::segments(vec![
            (
                "Classic (4 px)".into(),
                !item.entry.slim,
                (self.busy.is_none()).then_some(Message::Slim(false)),
            ),
            (
                "Slim (3 px)".into(),
                item.entry.slim,
                (self.busy.is_none()).then_some(Message::Slim(true)),
            ),
        ]);
        let remove: Element<'a, Message> = if self.confirm_remove {
            column![
                text("Aus der Bibliothek entfernen? Dein Konto bleibt unverändert.")
                    .size(size::CAPTION)
                    .color(color::TEXT_SECONDARY),
                row![
                    ui::secondary(None, "Abbrechen", Some(Message::CancelRemove)),
                    button(text("Entfernen").size(size::SMALL).font(theme::FONT_MEDIUM))
                        .padding([10.0, space::LG])
                        .style(theme::danger)
                        .on_press(Message::ConfirmRemove),
                ]
                .spacing(space::SM),
            ]
            .spacing(space::SM)
            .into()
        } else {
            button(
                row![
                    icon(Icon::Trash, 14.0, color::TEXT_MUTED),
                    text("Aus Bibliothek entfernen")
                        .size(size::CAPTION)
                        .color(color::TEXT_MUTED)
                ]
                .spacing(6)
                .align_y(Center),
            )
            .padding([6.0, space::SM])
            .style(theme::ghost)
            .on_press_maybe(self.busy.is_none().then_some(Message::Remove))
            .into()
        };

        container(
            column![
                stack![figure, container(hint).align_bottom(360).center_x(Fill)],
                text(item.entry.name.as_str())
                    .size(size::TITLE)
                    .font(theme::FONT_SEMIBOLD),
                model,
                status,
                Space::new().height(space::XS),
                remove,
            ]
            .spacing(space::MD)
            .align_x(Center),
        )
        .padding(space::LG)
        .width(PREVIEW_WIDTH)
        .style(theme::card)
        .into()
    }
}

fn tile(item: &Item, selected: bool, active: bool) -> Element<'_, Message> {
    let figure = image(item.thumb.clone())
        .filter_method(image::FilterMethod::Nearest)
        .width(56)
        .height(112);
    let mut label = column![
        text(item.entry.name.as_str())
            .size(size::SMALL)
            .font(theme::FONT_MEDIUM),
    ]
    .spacing(4)
    .align_x(Center);
    // Active is said in words, not only by colour.
    label = label.push(if active {
        Element::from(
            row![
                icon(Icon::Check, 12.0, color::OK),
                text("Aktiv").size(size::CAPTION).color(color::OK)
            ]
            .spacing(4)
            .align_y(Center),
        )
    } else {
        text(if item.entry.slim { "Slim" } else { "Classic" })
            .size(size::CAPTION)
            .color(color::TEXT_MUTED)
            .into()
    });
    button(
        column![
            container(figure).center_x(Fill).padding([space::SM, 0.0]),
            label
        ]
        .spacing(space::SM)
        .align_x(Center),
    )
    .padding(space::MD)
    .width(Fill)
    .style(theme::tile(selected))
    .on_press(Message::Select(item.entry.id.clone()))
    .into()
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

fn skeleton_tile<'a>(pulse: f32) -> Element<'a, Message> {
    container(
        column![
            widget::skeleton(56, 112, 8.0, pulse),
            widget::skeleton(80, 12, 6.0, pulse)
        ]
        .spacing(space::SM)
        .align_x(Center),
    )
    .center_x(Fill)
    .padding(space::MD)
    .style(theme::card)
    .into()
}

fn save_current_banner(account: &Skin, enabled: bool) -> Element<'_, Message> {
    let thumb = image::Handle::from_rgba(16, 32, skins::front_view(&account.rgba, account.slim));
    container(
        row![
            image(thumb)
                .filter_method(image::FilterMethod::Nearest)
                .width(20)
                .height(40),
            column![
                text("Dein aktueller Skin ist noch nicht in der Bibliothek")
                    .size(size::SMALL)
                    .font(theme::FONT_MEDIUM),
                text("Speichere ihn, damit du später zu ihm zurückwechseln kannst.")
                    .size(size::CAPTION)
                    .color(color::TEXT_SECONDARY),
            ]
            .spacing(2)
            .width(Fill),
            ui::secondary(
                Some(Icon::Download),
                "Speichern",
                enabled.then_some(Message::SaveCurrent)
            ),
        ]
        .spacing(space::MD)
        .align_y(Center),
    )
    .padding([space::SM, space::MD])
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

    fn state() -> State {
        State::new(std::env::temp_dir().join(format!("astra-skins-page-{}", std::process::id())))
    }

    fn entry(id: &str, slim: bool) -> Entry {
        Entry {
            id: id.repeat(40)[..40].to_string(),
            name: "Test".into(),
            slim,
            added: 0,
        }
    }

    #[test]
    fn the_account_skin_is_recognised_as_active() {
        let mut s = state();
        let rgba = vec![7u8; 64 * 64 * 4];
        let _ = s.update(
            Message::Loaded(vec![(entry("a", false), rgba.clone())]),
            None,
            true,
        );
        let account = Skin { rgba, slim: false };
        let item = &s.items.as_ref().unwrap()[0];
        assert!(State::is_active(item, Some(&account)));
        // Same pixels with the other arm model is a different look in game.
        assert!(!State::is_active(
            item,
            Some(&Skin {
                slim: true,
                ..account.clone()
            })
        ));
        assert!(s.unsaved_account_skin(Some(&account)).is_none());
        let other = Skin {
            rgba: vec![9u8; 64 * 64 * 4],
            slim: false,
        };
        assert!(s.unsaved_account_skin(Some(&other)).is_some());
    }

    #[test]
    fn activating_needs_a_sign_in() {
        let mut s = state();
        let _ = s.update(
            Message::Loaded(vec![(entry("b", false), vec![1u8; 64 * 64 * 4])]),
            None,
            false,
        );
        let (_, out) = s.update(Message::Activate, None, false);
        assert_eq!(out, Outcome::None);
        assert!(
            s.error
                .as_deref()
                .is_some_and(|e| e.contains("Melde dich an"))
        );
        assert_eq!(s.busy, None);
    }

    #[test]
    fn expired_session_is_reported_to_the_app() {
        let mut s = state();
        let (_, out) = s.update(Message::Activated(Err(AuthError::Expired)), None, true);
        assert_eq!(out, Outcome::SessionExpired);
    }
}
