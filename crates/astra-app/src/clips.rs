//! Clips page: the saved instant replays (gallery) and the Astra Clips settings.
//! Recording itself runs in the launcher while an instance plays (astra-core → astra-clips);
//! this page only reads the clip folder, so new clips show up a few seconds after saving.

use std::path::{Path, PathBuf};

use astra_core::Paths;
use astra_core::clips::library::{self, Clip};
use astra_core::clips::settings::{self as clip_settings, LENGTHS};
use astra_core::clips::{ClipSettings, Hotkey, Quality, Resolution};
use iced::widget::{
    Space, button, column, container, image, pick_list, row, scrollable, stack, text, text_input,
    toggler,
};
use iced::{Center, Element, Fill, Task};

use crate::icon::{Icon, icon};
use crate::instances::ui;
use crate::route::Route;
use crate::theme::{self, color, size, space};
use crate::widget;

const COLUMNS: usize = 3;
/// Clips shown per step; "Weitere laden" adds the next ones (keeps the page light with
/// hundreds of clips: only shown cards load their thumbnail).
const PAGE: usize = 24;
const THUMB_HEIGHT: f32 = 132.0;
const SETTINGS_WIDTH: f32 = 340.0;
const RENAME_INPUT: &str = "clip-rename";

#[derive(Debug, Clone)]
pub enum Message {
    Scanned(Vec<Clip>),
    Rescan,
    Conflicts(Vec<(String, String)>),
    Search(String),
    Sort(Sort),
    Instance(InstanceChoice),
    More,
    Play(PathBuf),
    Reveal(PathBuf),
    OpenFolder,
    StartRename(PathBuf),
    RenameInput(String),
    ConfirmRename,
    AskDelete(PathBuf),
    ConfirmDelete,
    CloseDialog,
    Done(Result<(), String>),
    // Settings
    Enabled(bool),
    Hotkey(Hotkey),
    Seconds(u32),
    Quality(Quality),
    Fps(u32),
    Resolution(Resolution),
    Audio(bool),
    PickFolder,
    Folder(Option<PathBuf>),
    DefaultFolder,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    None,
    /// Settings changed: store them in the launcher config.
    Settings(ClipSettings),
    Notice(&'static str, String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    #[default]
    Newest,
    Oldest,
    Longest,
    Largest,
    Name,
}

impl Sort {
    const ALL: [Sort; 5] = [
        Sort::Newest,
        Sort::Oldest,
        Sort::Longest,
        Sort::Largest,
        Sort::Name,
    ];
}

impl std::fmt::Display for Sort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Sort::Newest => "Neueste zuerst",
            Sort::Oldest => "Älteste zuerst",
            Sort::Longest => "Längste zuerst",
            Sort::Largest => "Größte zuerst",
            Sort::Name => "Name A–Z",
        })
    }
}

/// Instance filter; `None` = all instances.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceChoice(Option<String>);

impl std::fmt::Display for InstanceChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.as_deref().unwrap_or("Alle Instanzen"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Length(u32);

impl std::fmt::Display for Length {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} Sekunden", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fps(u32);

impl std::fmt::Display for Fps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} FPS", self.0)
    }
}

enum Dialog {
    Rename {
        path: PathBuf,
        name: String,
        error: Option<String>,
    },
    Delete(PathBuf),
}

pub struct State {
    instances_dir: PathBuf,
    settings: ClipSettings,
    /// `None` until the first scan finished.
    clips: Option<Vec<Clip>>,
    scanning: bool,
    search: String,
    sort: Sort,
    instance: Option<String>,
    shown: usize,
    /// Key bindings in instances that use the clip hotkey: (instance, binding).
    conflicts: Vec<(String, String)>,
    dialog: Option<Dialog>,
    error: Option<String>,
}

impl State {
    pub fn new(paths: &Paths, settings: ClipSettings) -> Self {
        Self {
            instances_dir: paths.instances_dir(),
            settings,
            clips: None,
            scanning: false,
            search: String::new(),
            sort: Sort::default(),
            instance: None,
            shown: PAGE,
            conflicts: Vec::new(),
            dialog: None,
            error: None,
        }
    }

    pub fn enter(&mut self) -> Task<Message> {
        Task::batch([self.scan(), self.check_conflicts()])
    }

    fn root(&self) -> PathBuf {
        self.settings.folder()
    }

    fn scan(&mut self) -> Task<Message> {
        if self.scanning {
            return Task::none();
        }
        self.scanning = true;
        let root = self.root();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || library::scan(&root))
                    .await
                    .unwrap_or_default()
            },
            Message::Scanned,
        )
    }

    fn check_conflicts(&self) -> Task<Message> {
        let (dir, key) = (self.instances_dir.clone(), self.settings.hotkey);
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || conflicts(&dir, key))
                    .await
                    .unwrap_or_default()
            },
            Message::Conflicts,
        )
    }

    /// While the page is open, the folder is looked at again every few seconds.
    pub fn subscription(&self) -> iced::Subscription<Message> {
        // shortcut: polling instead of a folder watcher; fine for hundreds of clips, a
        // ReadDirectoryChangesW watcher if libraries get much bigger.
        iced::time::every(std::time::Duration::from_secs(3)).map(|_| Message::Rescan)
    }

    pub fn escape(&mut self) -> bool {
        self.dialog.take().is_some()
    }

    fn visible(&self) -> Vec<&Clip> {
        let Some(all) = &self.clips else {
            return Vec::new();
        };
        let needle = self.search.trim().to_lowercase();
        let mut list: Vec<&Clip> = all
            .iter()
            .filter(|c| {
                self.instance
                    .as_ref()
                    .is_none_or(|i| c.meta.as_ref().is_some_and(|m| &m.instance == i))
            })
            .filter(|c| {
                needle.is_empty()
                    || c.name.to_lowercase().contains(&needle)
                    || c.meta.as_ref().is_some_and(|m| {
                        m.instance.to_lowercase().contains(&needle) || m.minecraft.contains(&needle)
                    })
            })
            .collect();
        let duration = |c: &Clip| c.meta.as_ref().map_or(0, |m| m.duration_ms);
        match self.sort {
            Sort::Newest => {} // scan order
            Sort::Oldest => list.reverse(),
            Sort::Longest => list.sort_by_key(|c| std::cmp::Reverse(duration(c))),
            Sort::Largest => list.sort_by_key(|c| std::cmp::Reverse(c.size)),
            Sort::Name => list.sort_by_key(|c| c.name.to_lowercase()),
        }
        list
    }

    fn settings_changed(&mut self) -> Outcome {
        self.settings = self.settings.sanitized();
        Outcome::Settings(self.settings.clone())
    }

    pub fn update(&mut self, message: Message) -> (Task<Message>, Outcome) {
        match message {
            Message::Scanned(list) => {
                self.scanning = false;
                self.clips = Some(list);
            }
            Message::Rescan => return (self.scan(), Outcome::None),
            Message::Conflicts(list) => self.conflicts = list,
            Message::Search(s) => {
                self.search = s;
                self.shown = PAGE;
            }
            Message::Sort(s) => self.sort = s,
            Message::Instance(i) => {
                self.instance = i.0;
                self.shown = PAGE;
            }
            Message::More => self.shown += PAGE,
            Message::Play(path) => open(&path, false),
            Message::Reveal(path) => open(&path, true),
            Message::OpenFolder => {
                let root = self.root();
                if let Err(e) = std::fs::create_dir_all(&root) {
                    self.error = Some(format!("Der Clip-Ordner kann nicht angelegt werden: {e}"));
                } else {
                    open(&root, false);
                }
            }
            Message::StartRename(path) => {
                let name = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.dialog = Some(Dialog::Rename {
                    path,
                    name,
                    error: None,
                });
                return (
                    Task::batch([
                        iced::widget::operation::focus(RENAME_INPUT),
                        iced::widget::operation::select_all(RENAME_INPUT),
                    ]),
                    Outcome::None,
                );
            }
            Message::RenameInput(s) => {
                if let Some(Dialog::Rename { name, error, .. }) = &mut self.dialog {
                    *name = s;
                    *error = None;
                }
            }
            Message::ConfirmRename => {
                if let Some(Dialog::Rename { path, name, error }) = &mut self.dialog {
                    match library::rename(&self.settings.folder(), path, name) {
                        Ok(_) => {
                            self.dialog = None;
                            return (self.scan_now(), Outcome::None);
                        }
                        Err(e) => {
                            *error = Some(match e.kind() {
                                std::io::ErrorKind::InvalidInput => {
                                    "Bitte gib einen Namen ein (ohne \\ / : * ? \" < > |).".into()
                                }
                                std::io::ErrorKind::AlreadyExists => {
                                    "Ein Clip mit diesem Namen existiert schon.".into()
                                }
                                _ => format!("Umbenennen ging nicht: {e}"),
                            });
                        }
                    }
                }
            }
            Message::AskDelete(path) => self.dialog = Some(Dialog::Delete(path)),
            Message::ConfirmDelete => {
                if let Some(Dialog::Delete(path)) = self.dialog.take() {
                    let root = self.root();
                    return (
                        Task::perform(
                            async move {
                                tokio::task::spawn_blocking(move || {
                                    library::delete(&root, &path).map_err(|e| e.to_string())
                                })
                                .await
                                .unwrap_or_else(|e| Err(e.to_string()))
                            },
                            Message::Done,
                        ),
                        Outcome::None,
                    );
                }
            }
            Message::CloseDialog => self.dialog = None,
            Message::Done(Ok(())) => {
                return (
                    self.scan_now(),
                    Outcome::Notice(
                        "Clip gelöscht",
                        "Er liegt im Papierkorb, falls du ihn zurückholen willst.".into(),
                    ),
                );
            }
            Message::Done(Err(e)) => {
                tracing::warn!("clips: delete failed: {e}");
                self.error = Some("Der Clip konnte nicht in den Papierkorb verschoben werden. Ist er noch in einem Player geöffnet?".into());
                return (self.scan_now(), Outcome::None);
            }
            Message::Enabled(on) => {
                self.settings.enabled = on;
                return (Task::none(), self.settings_changed());
            }
            Message::Hotkey(k) => {
                self.settings.hotkey = k;
                return (self.check_conflicts(), self.settings_changed());
            }
            Message::Seconds(s) => {
                self.settings.seconds = s;
                return (Task::none(), self.settings_changed());
            }
            Message::Quality(q) => {
                self.settings.quality = q;
                return (Task::none(), self.settings_changed());
            }
            Message::Fps(f) => {
                self.settings.fps = f;
                return (Task::none(), self.settings_changed());
            }
            Message::Resolution(r) => {
                self.settings.resolution = r;
                return (Task::none(), self.settings_changed());
            }
            Message::Audio(on) => {
                self.settings.audio = on;
                return (Task::none(), self.settings_changed());
            }
            Message::PickFolder => {
                let start = self.root();
                return (
                    Task::perform(
                        async move {
                            rfd::AsyncFileDialog::new()
                                .set_title("Ordner für Clips wählen")
                                .set_directory(start.parent().unwrap_or(&start))
                                .pick_folder()
                                .await
                                .map(|f| f.path().to_path_buf())
                        },
                        Message::Folder,
                    ),
                    Outcome::None,
                );
            }
            Message::Folder(None) => {}
            Message::Folder(Some(dir)) => {
                if let Err(e) = writable(&dir) {
                    self.error = Some(format!("In diesen Ordner kann Astra nicht schreiben: {e}"));
                } else {
                    self.settings.folder = Some(dir);
                    self.clips = None;
                    let outcome = self.settings_changed();
                    return (self.scan_now(), outcome);
                }
            }
            Message::DefaultFolder => {
                self.settings.folder = None;
                self.clips = None;
                let outcome = self.settings_changed();
                return (self.scan_now(), outcome);
            }
        }
        (Task::none(), Outcome::None)
    }

    fn scan_now(&mut self) -> Task<Message> {
        self.scanning = false;
        self.scan()
    }

    pub fn view(&self, pulse: f32) -> Element<'_, Message> {
        let header = column![
            text(Route::Clips.label()).size(size::SECTION).font(theme::FONT_SEMIBOLD),
            text(format!(
                "Drück im Spiel {} – Astra speichert die letzten {} Sekunden als Video. Alles bleibt auf deinem PC.",
                self.settings.hotkey, self.settings.seconds
            ))
            .size(size::BODY)
            .color(color::TEXT_SECONDARY),
        ]
        .spacing(space::SM);

        let mut gallery = column![].spacing(space::MD);
        if let Some(e) = &self.error {
            gallery = gallery.push(error_banner(e));
        }
        gallery = gallery.push(match &self.clips {
            None => grid((0..6).map(|_| skeleton_card(pulse)).collect()),
            Some(all) if all.is_empty() => self.empty_library(),
            Some(_) => {
                let visible = self.visible();
                if visible.is_empty() {
                    widget::state_card(
                        Icon::Search,
                        color::ACCENT,
                        "Keine passenden Clips",
                        "Versuche einen anderen Suchbegriff oder zeige alle Instanzen.",
                        None,
                    )
                } else {
                    let more = visible.len() > self.shown;
                    let mut list = column![grid(
                        visible
                            .into_iter()
                            .take(self.shown)
                            .map(|c| self.card(c))
                            .collect()
                    )]
                    .spacing(space::MD)
                    .align_x(Center);
                    if more {
                        list = list.push(ui::secondary(None, "Weitere laden", Some(Message::More)));
                    }
                    list.into()
                }
            }
        });

        let body = row![
            column![
                self.toolbar(),
                scrollable(container(gallery).padding(iced::padding::right(space::LG)))
                    .height(Fill)
                    .width(Fill),
            ]
            .spacing(space::MD)
            .width(Fill),
            scrollable(self.settings_card())
                .width(SETTINGS_WIDTH)
                .height(Fill),
        ]
        .spacing(space::XL)
        .height(Fill);

        container(column![header, body].spacing(space::XL).max_width(1100.0))
            .center_x(Fill)
            .padding([space::X3, space::XXL])
            .height(Fill)
            .into()
    }

    fn toolbar(&self) -> Element<'_, Message> {
        let mut instances: Vec<String> = self
            .clips
            .iter()
            .flatten()
            .filter_map(|c| c.meta.as_ref().map(|m| m.instance.clone()))
            .filter(|i| !i.is_empty())
            .collect();
        instances.sort();
        instances.dedup();
        let choices: Vec<InstanceChoice> = std::iter::once(InstanceChoice(None))
            .chain(instances.into_iter().map(|i| InstanceChoice(Some(i))))
            .collect();
        let search = text_input("Clips suchen", &self.search)
            .on_input(Message::Search)
            .padding(10)
            .size(size::SMALL)
            .style(theme::input)
            .width(Fill);
        let instance = pick_list(
            choices,
            Some(InstanceChoice(self.instance.clone())),
            Message::Instance,
        )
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
        let total = self.clips.as_ref().map_or(0, Vec::len);
        let shown = self.visible().len();
        let count = match total {
            0 => String::new(),
            1 => "1 Clip".into(),
            _ if shown == total => format!("{total} Clips"),
            _ => format!("{shown} von {total}"),
        };
        column![
            row![search, instance, sort]
                .spacing(space::SM)
                .align_y(Center),
            row![
                text(count).size(size::SMALL).color(color::TEXT_MUTED),
                Space::new().width(Fill),
                widget::secondary_button(
                    Icon::FolderOpen,
                    "Clip-Ordner öffnen",
                    Message::OpenFolder
                ),
            ]
            .align_y(Center),
        ]
        .spacing(space::SM)
        .into()
    }

    fn empty_library(&self) -> Element<'_, Message> {
        if self.settings.enabled {
            widget::state_card(
                Icon::Film,
                color::ACCENT,
                "Noch keine Clips",
                "Starte eine Instanz und drück im Spiel deine Clip-Taste – der Moment landet hier.",
                None,
            )
        } else {
            widget::state_card(
                Icon::Film,
                color::ACCENT,
                "Astra Clips ist aus",
                "Schalte Clips rechts ein. Danach hält Astra beim Spielen die letzten Sekunden bereit, und deine Clip-Taste speichert sie.",
                Some((Icon::Check, "Clips einschalten", Message::Enabled(true))),
            )
        }
    }

    fn card<'a>(&'a self, c: &'a Clip) -> Element<'a, Message> {
        let picture: Element<'a, Message> = match &c.thumb {
            // Only cards on the current page are built, so only their thumbnails are decoded
            // (iced caches them by path).
            Some(p) => image(image::Handle::from_path(p))
                .width(Fill)
                .height(THUMB_HEIGHT)
                .content_fit(iced::ContentFit::Cover)
                .into(),
            None => container(icon(Icon::Film, 28.0, color::TEXT_MUTED))
                .center_x(Fill)
                .center_y(THUMB_HEIGHT)
                .style(theme::card)
                .into(),
        };
        let duration = c.meta.as_ref().map(|m| duration_label(m.duration_ms));
        let mut badges = row![Space::new().width(Fill)];
        if let Some(d) = &duration {
            badges = badges.push(
                container(text(d.clone()).size(size::CAPTION).font(theme::FONT_MEDIUM))
                    .padding([2.0, space::SM])
                    .style(theme::nametag),
            );
        }
        let picture = button(stack![picture, container(badges).padding(space::XS)])
            .padding(0)
            .style(theme::ghost)
            .on_press(Message::Play(c.path.clone()));

        let when = c
            .meta
            .as_ref()
            .map(|m| m.saved.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| date_from_name(&c.name));
        let mut details = vec![when, size_label(c.size)];
        details.retain(|s| !s.is_empty());
        let mut source = String::new();
        if let Some(m) = &c.meta {
            source = [m.instance.as_str(), m.minecraft.as_str(), m.loader.as_str()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
        }
        let actions = row![
            ui::icon_button(Icon::Play, "Abspielen", Message::Play(c.path.clone())),
            ui::icon_button(
                Icon::FolderOpen,
                "Im Explorer zeigen",
                Message::Reveal(c.path.clone())
            ),
            ui::icon_button(
                Icon::Pencil,
                "Umbenennen",
                Message::StartRename(c.path.clone())
            ),
            Space::new().width(Fill),
            ui::icon_button(Icon::Trash, "Löschen", Message::AskDelete(c.path.clone())),
        ]
        .align_y(Center);
        let mut info = column![
            text(c.name.as_str())
                .size(size::SMALL)
                .font(theme::FONT_SEMIBOLD),
            text(details.join(" · "))
                .size(size::CAPTION)
                .color(color::TEXT_MUTED),
        ]
        .spacing(2);
        if !source.is_empty() {
            info = info.push(
                text(source)
                    .size(size::CAPTION)
                    .color(color::TEXT_SECONDARY),
            );
        }
        container(column![picture, info, actions].spacing(space::SM))
            .padding(space::SM)
            .width(Fill)
            .style(theme::card)
            .into()
    }

    fn settings_card(&self) -> Element<'_, Message> {
        let s = &self.settings;
        let heading = |t: &'static str| text(t).size(size::BODY).font(theme::FONT_SEMIBOLD);
        let note = |t: String| text(t).size(size::SMALL).color(color::TEXT_SECONDARY);
        let label = |t: &'static str| {
            text(t)
                .size(size::SMALL)
                .color(color::TEXT_SECONDARY)
                .width(110)
        };

        let enable = row![
            column![
                heading("Astra Clips"),
                note(if s.enabled {
                    "An – beim Spielen werden die letzten Sekunden bereitgehalten (nur im Arbeitsspeicher).".into()
                } else {
                    "Aus – es wird nichts aufgenommen.".into()
                }),
            ]
            .spacing(space::XS)
            .width(Fill),
            toggler(s.enabled).on_toggle(Message::Enabled),
        ]
        .spacing(space::MD)
        .align_y(Center);

        let lengths: Vec<Length> = LENGTHS.iter().copied().map(Length).collect();
        let mut fields = column![
            row![
                label("Clip-Taste"),
                select(pick_list(Hotkey::ALL, Some(s.hotkey), Message::Hotkey))
            ]
            .align_y(Center),
            row![
                label("Länge"),
                select(pick_list(lengths, Some(Length(s.seconds)), |l: Length| {
                    Message::Seconds(l.0)
                }))
            ]
            .align_y(Center),
            row![
                label("Qualität"),
                select(pick_list(Quality::ALL, Some(s.quality), Message::Quality))
            ]
            .align_y(Center),
            row![
                label("Bildrate"),
                select(pick_list([Fps(30), Fps(60)], Some(Fps(s.fps)), |f: Fps| {
                    Message::Fps(f.0)
                }))
            ]
            .align_y(Center),
            row![
                label("Auflösung"),
                select(pick_list(
                    Resolution::ALL,
                    Some(s.resolution),
                    Message::Resolution
                ))
            ]
            .align_y(Center),
        ]
        .spacing(space::SM);
        if !self.conflicts.is_empty() {
            let list = self
                .conflicts
                .iter()
                .take(3)
                .map(|(i, b)| format!("{i}: {}", binding_label(b)))
                .collect::<Vec<_>>()
                .join(", ");
            let more = self.conflicts.len().saturating_sub(3);
            let more = if more > 0 {
                format!(" und {more} weitere")
            } else {
                String::new()
            };
            fields = fields.push(
                container(
                    row![
                        icon(Icon::TriangleAlert, 16.0, color::WARN),
                        text(format!("{} ist im Spiel schon belegt ({list}{more}). Beides würde gleichzeitig auslösen – wähle eine andere Taste oder ändere die Belegung im Spiel.", s.hotkey))
                            .size(size::CAPTION)
                            .width(Fill),
                    ]
                    .spacing(space::SM),
                )
                .padding(space::SM)
                .style(theme::inline_error),
            );
        }

        let audio = row![
            column![
                heading("Spielsound aufnehmen"),
                note("Nur der Ton von Minecraft – kein Mikrofon, kein Discord, keine anderen Programme.".into()),
            ]
            .spacing(space::XS)
            .width(Fill),
            toggler(s.audio).on_toggle(Message::Audio),
        ]
        .spacing(space::MD)
        .align_y(Center);

        let folder = s.folder();
        let folder_row = column![
            heading("Speicherort"),
            text(short_path(&folder))
                .size(size::CAPTION)
                .color(color::TEXT_MUTED),
            row![
                widget::secondary_button(Icon::FolderOpen, "Ändern", Message::PickFolder),
                if s.folder.is_some() {
                    widget::secondary_button(Icon::Refresh, "Standard", Message::DefaultFolder)
                } else {
                    Space::new().into()
                },
            ]
            .spacing(space::SM),
        ]
        .spacing(space::XS);

        let footer = note(format!(
            "Braucht beim Spielen etwa {} MB Arbeitsspeicher (bei 1080p). Änderungen gelten ab dem nächsten Start einer Instanz.",
            s.buffer_mb().max(1)
        ));

        container(column![enable, fields, audio, folder_row, footer].spacing(space::LG))
            .padding(space::LG)
            .style(theme::card)
            .into()
    }

    /// Rename and delete dialogs.
    pub fn overlay(&self) -> Option<Element<'_, Message>> {
        let content: Element<'_, Message> = match self.dialog.as_ref()? {
            Dialog::Rename { name, error, .. } => {
                let mut col = column![
                    ui::header("Clip umbenennen", None, None, Message::CloseDialog),
                    text_input("Name", name)
                        .id(RENAME_INPUT)
                        .on_input(Message::RenameInput)
                        .on_submit(Message::ConfirmRename)
                        .padding(10)
                        .size(size::BODY)
                        .style(theme::input),
                ]
                .spacing(space::LG);
                if let Some(e) = error {
                    col = col.push(text(e.as_str()).size(size::SMALL).color(color::ERROR));
                }
                col.push(
                    row![
                        Space::new().width(Fill),
                        ui::secondary(None, "Abbrechen", Some(Message::CloseDialog)),
                        ui::action(Icon::Check, "Speichern", Some(Message::ConfirmRename)),
                    ]
                    .spacing(space::SM),
                )
                .into()
            }
            Dialog::Delete(path) => {
                let name = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                column![
                    ui::header("Clip löschen?", None, None, Message::CloseDialog),
                    text(format!("„{name}“ wird in den Papierkorb verschoben. Von dort kannst du ihn wiederherstellen."))
                        .size(size::BODY)
                        .color(color::TEXT_SECONDARY),
                    row![
                        Space::new().width(Fill),
                        ui::secondary(None, "Abbrechen", Some(Message::CloseDialog)),
                        button(
                            row![icon(Icon::Trash, 16.0, color::ERROR), text("Löschen").size(size::SMALL).font(theme::FONT_SEMIBOLD)]
                                .spacing(space::SM)
                                .align_y(Center)
                        )
                        .padding([10.0, space::LG])
                        .style(theme::danger)
                        .on_press(Message::ConfirmDelete),
                    ]
                    .spacing(space::SM),
                ]
                .spacing(space::XL)
                .into()
            }
        };
        Some(ui::modal(
            container(content).padding(space::XXL).into(),
            460.0,
        ))
    }
}

/// Opens a file or folder with its Windows default app, or shows it selected in Explorer.
fn open(path: &Path, select: bool) {
    let mut cmd = std::process::Command::new("explorer");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if select {
            cmd.raw_arg(format!("/select,\"{}\"", path.display()));
        } else {
            cmd.raw_arg(format!("\"{}\"", path.display()));
        }
    }
    #[cfg(not(windows))]
    {
        let _ = select;
        cmd.arg(path);
    }
    if let Err(e) = cmd.spawn() {
        tracing::warn!("could not open {}: {e}", path.display());
    }
}

/// A chosen clip folder must be creatable and writable.
fn writable(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let probe = dir.join(".astra-write-test");
    std::fs::write(&probe, b"")?;
    std::fs::remove_file(probe)
}

/// Key bindings in all instances that use `key` (from each instance's `options.txt`).
fn conflicts(instances_dir: &Path, key: Hotkey) -> Vec<(String, String)> {
    astra_core::instance::list(instances_dir)
        .into_iter()
        .flat_map(|inst| {
            let options =
                std::fs::read_to_string(inst.game_dir().join("options.txt")).unwrap_or_default();
            let name = inst.config.name.clone();
            clip_settings::conflicts(&options, key)
                .into_iter()
                .map(move |b| (name.clone(), b))
        })
        .collect()
}

/// `key.smoothCamera` → `smoothCamera`, `key.astra_visuals.zoom` → `astra_visuals.zoom`.
fn binding_label(binding: &str) -> &str {
    binding.strip_prefix("key.").unwrap_or(binding)
}

/// The last folders of a long path (`…\Videos\Astra Client\Clips`), readable in the narrow card.
fn short_path(path: &Path) -> String {
    let parts: Vec<_> = path
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    if parts.len() <= 4 {
        return path.display().to_string();
    }
    format!("…\\{}", parts[parts.len() - 3..].join("\\"))
}

fn duration_label(ms: u64) -> String {
    let s = (ms + 500) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

fn size_label(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.1} GB", bytes as f64 / f64::from(1u32 << 30))
    } else {
        format!("{:.1} MB", bytes as f64 / f64::from(1u32 << 20)).replace('.', ",")
    }
}

/// `AstraClip_2026-12-11_21-42-15` → `11.12.2026 · 21:42` (clips without metadata).
fn date_from_name(name: &str) -> String {
    let Some(rest) = name.strip_prefix("AstraClip_") else {
        return String::new();
    };
    let b = rest.as_bytes();
    if b.len() < 16
        || !b[..16]
            .iter()
            .enumerate()
            .all(|(i, c)| matches!(i, 4 | 7 | 10 | 13) || c.is_ascii_digit())
    {
        return String::new();
    }
    format!(
        "{}.{}.{} · {}:{}",
        &rest[8..10],
        &rest[5..7],
        &rest[0..4],
        &rest[11..13],
        &rest[14..16]
    )
}

fn select<'a, T, L, V>(
    p: iced::widget::PickList<'a, T, L, V, Message>,
) -> iced::widget::PickList<'a, T, L, V, Message>
where
    T: ToString + PartialEq + Clone + 'a,
    L: std::borrow::Borrow<[T]> + 'a,
    V: std::borrow::Borrow<T> + 'a,
{
    p.padding(8)
        .text_size(size::SMALL)
        .style(theme::select)
        .menu_style(theme::select_menu)
        .width(Fill)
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
            widget::skeleton(Fill, THUMB_HEIGHT, 6.0, pulse),
            widget::skeleton(140, 12, 6.0, pulse),
            widget::skeleton(90, 10, 6.0, pulse),
        ]
        .spacing(space::SM),
    )
    .padding(space::SM)
    .width(Fill)
    .style(theme::card)
    .into()
}

fn error_banner(e: &str) -> Element<'_, Message> {
    container(
        row![
            icon(Icon::TriangleAlert, 16.0, color::WARN),
            text(e).size(size::SMALL).width(Fill),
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
    use astra_core::clips::library::ClipMeta;

    fn clip(name: &str, instance: &str, ms: u64, size: u64) -> Clip {
        Clip {
            path: PathBuf::from(format!("C:/c/{name}.mp4")),
            name: name.into(),
            modified: 0,
            size,
            meta: Some(ClipMeta {
                duration_ms: ms,
                instance: instance.into(),
                ..Default::default()
            }),
            thumb: None,
        }
    }

    fn state(list: Vec<Clip>) -> State {
        let mut s = State::new(
            &Paths {
                root: PathBuf::from("C:/x"),
            },
            ClipSettings::default(),
        );
        s.clips = Some(list);
        s
    }

    #[test]
    fn search_filter_and_sort() {
        let mut s = state(vec![
            clip("Clutch", "PvP", 30_000, 5),
            clip("Bau", "Survival", 60_000, 9),
            clip("Sieg", "PvP", 10_000, 20),
        ]);
        let _ = s.update(Message::Instance(InstanceChoice(Some("PvP".into()))));
        assert_eq!(
            s.visible()
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>(),
            ["Clutch", "Sieg"]
        );
        let _ = s.update(Message::Sort(Sort::Largest));
        assert_eq!(s.visible()[0].name, "Sieg");
        let _ = s.update(Message::Instance(InstanceChoice(None)));
        let _ = s.update(Message::Search("surv".into()));
        assert_eq!(s.visible()[0].name, "Bau");
        let _ = s.update(Message::Search(String::new()));
        let _ = s.update(Message::Sort(Sort::Longest));
        assert_eq!(s.visible()[0].name, "Bau");
    }

    #[test]
    fn labels() {
        assert_eq!(duration_label(29_600), "0:30");
        assert_eq!(duration_label(95_000), "1:35");
        assert_eq!(size_label(18 << 20), "18,0 MB");
        assert_eq!(
            date_from_name("AstraClip_2026-12-11_21-42-15"),
            "11.12.2026 · 21:42"
        );
        assert_eq!(date_from_name("Mein Clip"), "");
        assert_eq!(binding_label("key.smoothCamera"), "smoothCamera");
        assert_eq!(
            short_path(Path::new(r"C:\Users\a\Videos\Astra Client\Clips")),
            r"…\Videos\Astra Client\Clips"
        );
        assert_eq!(short_path(Path::new(r"D:\Clips")), r"D:\Clips");
    }

    #[test]
    fn settings_changes_are_reported_for_saving() {
        let mut s = state(Vec::new());
        let (_, out) = s.update(Message::Seconds(45));
        assert!(matches!(out, Outcome::Settings(c) if c.seconds == 45));
        let (_, out) = s.update(Message::Enabled(true));
        assert!(matches!(out, Outcome::Settings(c) if c.enabled));
    }
}
