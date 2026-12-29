//! Instance settings: general, game (version, loader), Astra mods, Java, memory, JVM arguments,
//! window, and deleting the instance. Edits a copy; nothing changes until "Speichern" – except
//! adding an Astra mod, which happens right away (like installing any other mod).

use std::path::PathBuf;

use astra_core::Paths;
use astra_core::astra_mods::{self, AstraMod};
use astra_core::instance::{self, Instance, InstanceConfig, Loader};
use astra_core::minecraft::loader;
use iced::widget::{
    Space, button, column, container, pick_list, row, scrollable, slider, text, text_input, toggler,
};
use iced::{Center, Element, Fill, Length, Task};

use super::create::Catalog;
use super::ui;
use crate::icon::{Icon, icon};
use crate::platform;
use crate::theme::{self, color, size, space};
use crate::widget;

#[derive(Debug, Clone)]
pub enum Message {
    Name(String),
    Version(String),
    Loader(Loader),
    LoaderVersions(Loader, String, Result<Vec<String>, String>),
    LoaderVersion(String),
    JavaAuto(bool),
    JavaPath(String),
    PickJava,
    PickedJava(Option<PathBuf>),
    Memory(u32),
    JvmArgs(String),
    GameArgs(String),
    Width(String),
    Height(String),
    Fullscreen(bool),
    OpenFolder,
    AddAstra(&'static str),
    AstraAdded(Result<Box<Instance>, String>),
    AskDelete,
    CancelDelete,
    ConfirmDelete,
    Deleted(Result<(), String>),
    Save,
    Saved(Result<(), String>),
    Close,
}

pub enum Done {
    Close,
    Saved,
    /// An Astra mod was added; the instance on disk changed.
    AstraAdded(&'static str),
    Deleted,
    Error(&'static str, String),
}

pub struct Form {
    original: Instance,
    cfg: InstanceConfig,
    java_auto: bool,
    java_text: String,
    width: String,
    height: String,
    memory_max: u32,
    loader_versions: Option<Vec<String>>,
    confirm_delete: bool,
    busy: bool,
    /// Ids of the Astra mods in this instance.
    astra_installed: Vec<&'static str>,
    /// The Astra mod being added.
    adding: Option<&'static str>,
}

fn installed_astra(inst: &Instance) -> Vec<&'static str> {
    let dir = inst.game_dir();
    astra_mods::ALL
        .iter()
        .filter(|m| m.installed(&dir))
        .map(|m| m.id)
        .collect()
}

/// Adds one Astra mod, then what it needs from Modrinth (Cape Provider). Without a connection
/// the mod is still added; the missing part is only logged.
async fn add_astra(inst: Instance, m: &'static AstraMod) -> Result<Instance, String> {
    let inst = tokio::task::spawn_blocking(move || astra_mods::add(&inst, std::slice::from_ref(m)))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    if let Err(e) = astra_mods::install_needs(&inst).await {
        tracing::warn!("Astra mods: dependencies not installed: {e}");
    }
    let dir = inst.dir.clone();
    tokio::task::spawn_blocking(move || instance::load(&dir))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

impl Form {
    pub fn new(inst: &Instance) -> Self {
        let cfg = inst.config.clone();
        let total = platform::total_memory_mb().unwrap_or(8192);
        Self {
            java_auto: cfg.java_path.is_none(),
            java_text: cfg
                .java_path
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
            width: cfg.window_width.map(|w| w.to_string()).unwrap_or_default(),
            height: cfg.window_height.map(|h| h.to_string()).unwrap_or_default(),
            // Leave room for Windows and the launcher.
            memory_max: total.saturating_sub(2048).max(2048) / 512 * 512,
            loader_versions: None,
            confirm_delete: false,
            busy: false,
            // A few file checks; settings open on a click, not in a loop.
            astra_installed: installed_astra(inst),
            adding: None,
            original: inst.clone(),
            cfg,
        }
    }

    pub fn catalog_ready(&mut self, _catalog: &Catalog) -> Task<Message> {
        if self.loader_versions.is_none() {
            return self.fetch_loader_versions(false);
        }
        Task::none()
    }

    fn fetch_loader_versions(&mut self, reset: bool) -> Task<Message> {
        if reset {
            self.cfg.loader_version = None;
        }
        self.loader_versions = None;
        let (l, mc) = (self.cfg.loader, self.cfg.minecraft.clone());
        if l == Loader::Vanilla {
            self.loader_versions = Some(Vec::new());
            return Task::none();
        }
        Task::perform(
            async move {
                let r = loader::versions(l, &mc).await.map_err(|e| format!("{e:?}"));
                (l, mc, r)
            },
            |(l, mc, r)| Message::LoaderVersions(l, mc, r),
        )
    }

    fn errors(&self, catalog: Option<&Catalog>) -> Vec<String> {
        let mut out = Vec::new();
        let name = self.cfg.name.trim();
        if name.is_empty() || name.chars().count() > 40 {
            out.push("Der Name muss 1–40 Zeichen lang sein.".into());
        }
        if let Some(reason) =
            catalog.and_then(|c| c.incompatible(self.cfg.loader, &self.cfg.minecraft))
        {
            out.push(reason);
        }
        if self.cfg.loader != Loader::Vanilla && self.cfg.loader_version.is_none() {
            out.push("Wähle eine Loader-Version.".into());
        }
        if !self.java_auto && !PathBuf::from(self.java_text.trim()).is_file() {
            out.push("Der Java-Pfad zeigt auf keine Datei.".into());
        }
        let num = |s: &str| {
            s.trim().is_empty()
                || s.trim()
                    .parse::<u32>()
                    .is_ok_and(|v| (320..=7680).contains(&v))
        };
        if !num(&self.width)
            || !num(&self.height)
            || (self.width.trim().is_empty() != self.height.trim().is_empty())
        {
            out.push("Fenstergröße: Breite und Höhe zwischen 320 und 7680 angeben – oder beide leer lassen.".into());
        }
        out
    }

    pub fn update(
        &mut self,
        message: Message,
        catalog: Option<&Catalog>,
        _paths: &Paths,
    ) -> (Task<Message>, Option<Done>) {
        match message {
            Message::Name(n) => self.cfg.name = n,
            Message::Version(v) => {
                self.cfg.minecraft = v;
                return (self.fetch_loader_versions(true), None);
            }
            Message::Loader(l) => {
                self.cfg.loader = l;
                return (self.fetch_loader_versions(true), None);
            }
            Message::LoaderVersions(l, mc, result) => {
                if l == self.cfg.loader && mc == self.cfg.minecraft {
                    let list = result.unwrap_or_default();
                    if self.cfg.loader_version.is_none() {
                        self.cfg.loader_version = list.first().cloned();
                    }
                    self.loader_versions = Some(list);
                }
            }
            Message::LoaderVersion(v) => self.cfg.loader_version = Some(v),
            Message::JavaAuto(on) => self.java_auto = on,
            Message::JavaPath(p) => self.java_text = p,
            Message::PickJava => {
                let task = Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Java auswählen (java.exe)")
                            .add_filter("Java", &["exe"])
                            .pick_file()
                            .await
                            .map(|f| f.path().to_owned())
                    },
                    Message::PickedJava,
                );
                return (task, None);
            }
            Message::PickedJava(Some(p)) => self.java_text = p.to_string_lossy().into_owned(),
            Message::PickedJava(None) => {}
            Message::Memory(mb) => self.cfg.memory_mb = mb,
            Message::JvmArgs(a) => self.cfg.jvm_args = a,
            Message::GameArgs(a) => self.cfg.game_args = a,
            Message::Width(w) => self.width = w,
            Message::Height(h) => self.height = h,
            Message::Fullscreen(on) => self.cfg.fullscreen = on,
            Message::OpenFolder => {
                let _ = std::process::Command::new("explorer")
                    .arg(self.original.game_dir())
                    .spawn();
            }
            Message::AddAstra(id) => {
                let Some(m) = astra_mods::ALL.iter().find(|m| m.id == id) else {
                    return (Task::none(), None);
                };
                if self.adding.is_some() {
                    return (Task::none(), None);
                }
                self.adding = Some(id);
                let task = Task::perform(add_astra(self.original.clone(), m), |r| {
                    Message::AstraAdded(r.map(Box::new))
                });
                return (task, None);
            }
            Message::AstraAdded(result) => {
                let id = self.adding.take();
                return match result {
                    Ok(inst) => {
                        self.astra_installed = installed_astra(&inst);
                        self.original.mods = inst.mods;
                        let name = astra_mods::ALL
                            .iter()
                            .find(|m| Some(m.id) == id)
                            .map_or("Astra Mod", |m| m.name);
                        (Task::none(), Some(Done::AstraAdded(name)))
                    }
                    Err(e) => (
                        Task::none(),
                        Some(Done::Error(
                            "Astra Mod nicht hinzugefügt",
                            format!("Die Mod konnte nicht hinzugefügt werden ({e})."),
                        )),
                    ),
                };
            }
            Message::AskDelete => self.confirm_delete = true,
            Message::CancelDelete => self.confirm_delete = false,
            Message::ConfirmDelete => {
                self.busy = true;
                let inst = self.original.clone();
                let task = Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            instance::delete(&inst).map_err(|e| e.to_string())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::Deleted,
                );
                return (task, None);
            }
            Message::Deleted(Ok(())) => return (Task::none(), Some(Done::Deleted)),
            Message::Deleted(Err(e)) => {
                self.busy = false;
                self.confirm_delete = false;
                return (
                    Task::none(),
                    Some(Done::Error(
                        "Löschen nicht möglich",
                        format!(
                            "Die Instanz konnte nicht gelöscht werden ({e}). Läuft das Spiel noch?"
                        ),
                    )),
                );
            }
            Message::Save => {
                if !self.errors(catalog).is_empty() {
                    return (Task::none(), None);
                }
                self.busy = true;
                let mut inst = self.original.clone();
                let mut cfg = self.cfg.clone();
                cfg.name = cfg.name.trim().to_owned();
                cfg.java_path = (!self.java_auto).then(|| PathBuf::from(self.java_text.trim()));
                cfg.window_width = self.width.trim().parse().ok();
                cfg.window_height = self.height.trim().parse().ok();
                inst.config = cfg;
                let task = Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            instance::save(&inst).map_err(|e| e.to_string())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::Saved,
                );
                return (task, None);
            }
            Message::Saved(Ok(())) => return (Task::none(), Some(Done::Saved)),
            Message::Saved(Err(e)) => {
                self.busy = false;
                return (
                    Task::none(),
                    Some(Done::Error("Speichern nicht möglich", e)),
                );
            }
            Message::Close => return (Task::none(), Some(Done::Close)),
        }
        (Task::none(), None)
    }

    pub fn view<'a>(&'a self, catalog: Option<&'a Catalog>) -> Element<'a, Message> {
        if self.confirm_delete {
            return container(
                column![
                    ui::header("Instanz löschen?", None, None, Message::CancelDelete),
                    text(format!(
                        "„{}“ wird mit allen Welten, Mods und Einstellungen endgültig gelöscht. Das lässt sich nicht rückgängig machen.",
                        self.original.config.name
                    ))
                    .size(size::BODY)
                    .color(color::TEXT_SECONDARY),
                    row![
                        Space::new().width(Fill),
                        ui::secondary(None, "Abbrechen", Some(Message::CancelDelete)),
                        danger_button("Endgültig löschen", (!self.busy).then_some(Message::ConfirmDelete)),
                    ]
                    .spacing(space::SM),
                ]
                .spacing(space::XL),
            )
            .padding(space::XXL)
            .into();
        }

        let select = |options: Vec<String>, selected: Option<String>, on: fn(String) -> Message| {
            pick_list(options, selected, on)
                .width(Fill)
                .padding(10)
                .text_size(size::BODY)
                .style(theme::select)
                .menu_style(theme::select_menu)
        };
        let input = |placeholder: &'a str, value: &'a str, on: fn(String) -> Message| {
            text_input(placeholder, value)
                .on_input(on)
                .padding(10)
                .size(size::BODY)
                .style(theme::input)
        };

        let general = section(
            "Allgemein",
            column![ui::field(
                "Name",
                input("Name der Instanz", &self.cfg.name, Message::Name),
                None
            )],
        );

        let versions = catalog
            .map(|c| c.ids(true))
            .unwrap_or_else(|| vec![self.cfg.minecraft.clone()]);
        let mods_warning = (self.original.mods > 0
            && (self.cfg.minecraft != self.original.config.minecraft
                || self.cfg.loader != self.original.config.loader))
            .then(|| {
                (
                    "Installierte Mods passen eventuell nicht mehr zur neuen Auswahl.".to_string(),
                    true,
                )
            });
        let loaders = Loader::ALL
            .iter()
            .map(|&l| {
                let ok = catalog.is_none_or(|c| c.incompatible(l, &self.cfg.minecraft).is_none());
                (
                    l.label().to_string(),
                    l == self.cfg.loader,
                    ok.then_some(Message::Loader(l)),
                )
            })
            .collect();
        let mut game = column![
            ui::field(
                "Minecraft-Version",
                select(versions, Some(self.cfg.minecraft.clone()), Message::Version),
                None
            ),
            ui::field("Modloader", ui::segments(loaders), mods_warning),
        ]
        .spacing(space::LG);
        if self.cfg.loader != Loader::Vanilla {
            let control: Element<'a, Message> = match &self.loader_versions {
                Some(list) if !list.is_empty() => select(
                    list.clone(),
                    self.cfg.loader_version.clone(),
                    Message::LoaderVersion,
                )
                .into(),
                Some(_) => text("Keine Versionen gefunden.")
                    .size(size::SMALL)
                    .color(color::TEXT_MUTED)
                    .into(),
                None => text("Versionen werden geladen …")
                    .size(size::SMALL)
                    .color(color::TEXT_MUTED)
                    .into(),
            };
            game = game.push(ui::field("Loader-Version", control, None));
        }

        let mut astra = column![].spacing(space::MD);
        for m in astra_mods::ALL {
            let status: Element<'a, Message> = if self.astra_installed.contains(&m.id) {
                widget::tag("Aktiv")
            } else if let Some(reason) = m.unavailable_reason(&self.original.config) {
                text(reason)
                    .size(size::CAPTION)
                    .color(color::TEXT_MUTED)
                    .into()
            } else if self.adding == Some(m.id) {
                text("Wird hinzugefügt …")
                    .size(size::CAPTION)
                    .color(color::TEXT_SECONDARY)
                    .into()
            } else {
                ui::secondary(
                    Some(Icon::Plus),
                    "Hinzufügen",
                    self.adding.is_none().then_some(Message::AddAstra(m.id)),
                )
            };
            astra = astra.push(
                row![
                    container(icon(Icon::Sparkles, 16.0, color::ACCENT))
                        .center(32)
                        .style(theme::icon_tile),
                    column![
                        text(m.name).size(size::SMALL).font(theme::FONT_SEMIBOLD),
                        text(m.summary)
                            .size(size::CAPTION)
                            .color(color::TEXT_SECONDARY),
                    ]
                    .spacing(2)
                    .width(Fill),
                    status,
                ]
                .spacing(space::MD)
                .align_y(Center),
            );
        }

        let mut java = column![
            toggler(self.java_auto)
                .label("Automatisch – die von Mojang empfohlene Java-Version wird geladen")
                .text_size(size::SMALL)
                .on_toggle(Message::JavaAuto)
        ]
        .spacing(space::MD);
        if !self.java_auto {
            java = java.push(
                row![
                    input("C:\\…\\bin\\java.exe", &self.java_text, Message::JavaPath),
                    ui::secondary(
                        Some(Icon::FolderOpen),
                        "Durchsuchen",
                        Some(Message::PickJava)
                    ),
                ]
                .spacing(space::SM)
                .align_y(Center),
            );
        }

        let gb = |mb: u32| {
            format!("{:.1} GB", mb as f32 / 1024.0)
                .replace(".0 ", " ")
                .replace('.', ",")
        };
        let memory = column![
            row![
                text("Arbeitsspeicher")
                    .size(size::SMALL)
                    .font(theme::FONT_MEDIUM)
                    .color(color::TEXT_SECONDARY),
                Space::new().width(Fill),
                text(gb(self.cfg.memory_mb))
                    .size(size::SMALL)
                    .font(theme::FONT_SEMIBOLD),
            ],
            slider(
                1024..=self.memory_max.max(2048),
                self.cfg.memory_mb.min(self.memory_max.max(2048)),
                Message::Memory
            )
            .step(512u32),
            text(format!(
                "Empfohlen: 2–4 GB für Vanilla, 6–8 GB für große Modpacks. Verfügbar: bis {}.",
                gb(self.memory_max)
            ))
            .size(size::CAPTION)
            .color(color::TEXT_MUTED),
        ]
        .spacing(space::SM);

        let advanced = column![
            ui::field(
                "JVM-Argumente",
                input("z. B. -XX:+UseG1GC", &self.cfg.jvm_args, Message::JvmArgs),
                Some(("Nur ändern, wenn du weißt, was du tust.".into(), false)),
            ),
            ui::field(
                "Startparameter",
                input(
                    "z. B. --quickPlaySingleplayer MeineWelt",
                    &self.cfg.game_args,
                    Message::GameArgs
                ),
                Some((
                    "Werden an Minecraft übergeben, getrennt durch Leerzeichen.".into(),
                    false
                )),
            ),
            ui::field(
                "Fenstergröße beim Start",
                row![
                    input("Breite", &self.width, Message::Width),
                    text("×").color(color::TEXT_MUTED),
                    input("Höhe", &self.height, Message::Height),
                    toggler(self.cfg.fullscreen)
                        .label("Vollbild")
                        .text_size(size::SMALL)
                        .on_toggle(Message::Fullscreen),
                ]
                .spacing(space::SM)
                .align_y(Center),
                None,
            ),
        ]
        .spacing(space::LG);

        let danger = section(
            "Gefahrenbereich",
            row![
                column![
                    text("Instanz löschen")
                        .size(size::SMALL)
                        .font(theme::FONT_SEMIBOLD),
                    text("Löscht Welten, Mods und Einstellungen dieser Instanz.")
                        .size(size::CAPTION)
                        .color(color::TEXT_SECONDARY),
                ]
                .spacing(2)
                .width(Fill),
                danger_button("Löschen …", Some(Message::AskDelete)),
            ]
            .align_y(Center),
        );

        let errors = self.errors(catalog);
        let mut body = column![
            general,
            section("Spiel", game),
            section("Astra Mods", astra),
            section("Java", java),
            section("Leistung", memory),
            section("Erweitert", advanced),
            row![ui::secondary(
                Some(Icon::FolderOpen),
                "Spielordner öffnen",
                Some(Message::OpenFolder)
            ),],
            danger,
        ]
        .spacing(space::XL);
        for e in &errors {
            body = body.push(text(e.clone()).size(size::SMALL).color(color::ERROR));
        }

        column![
            container(ui::header(
                "Einstellungen",
                Some(self.original.config.name.clone()),
                None,
                Message::Close,
            ))
            .padding(iced::Padding {
                top: space::XXL,
                right: space::XXL,
                bottom: 0.0,
                left: space::XXL
            }),
            scrollable(container(body).padding([0.0, space::XXL])).height(Length::Fixed(460.0)),
            container(
                row![
                    Space::new().width(Fill),
                    ui::secondary(None, "Abbrechen", Some(Message::Close)),
                    ui::action(
                        Icon::Check,
                        if self.busy {
                            "Wird gespeichert …"
                        } else {
                            "Speichern"
                        },
                        (errors.is_empty() && !self.busy).then_some(Message::Save),
                    ),
                ]
                .spacing(space::SM),
            )
            .padding(iced::Padding {
                top: 0.0,
                right: space::XXL,
                bottom: space::XXL,
                left: space::XXL
            }),
        ]
        .spacing(space::XL)
        .into()
    }
}

fn section<'a>(title: &'a str, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    column![
        text(title).size(size::TITLE).font(theme::FONT_SEMIBOLD),
        content.into(),
    ]
    .spacing(space::MD)
    .into()
}

fn danger_button<'a>(label: &'a str, on_press: Option<Message>) -> Element<'a, Message> {
    button(
        row![
            icon(Icon::Trash, 16.0, color::ERROR),
            text(label).size(size::SMALL).font(theme::FONT_SEMIBOLD)
        ]
        .spacing(space::SM)
        .align_y(Center),
    )
    .padding([10.0, space::LG])
    .style(theme::danger)
    .on_press_maybe(on_press)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inst() -> Instance {
        Instance {
            id: "x".into(),
            dir: PathBuf::new(),
            config: InstanceConfig {
                name: "Survival".into(),
                minecraft: "1.21.4".into(),
                ..Default::default()
            },
            mods: 0,
        }
    }

    #[test]
    fn astra_mods_can_be_added_later_one_at_a_time() {
        let mut f = Form::new(&inst());
        assert!(f.astra_installed.is_empty());
        let _ = f.update(
            Message::AddAstra(astra_mods::FPS_BOOST.id),
            None,
            &Paths {
                root: PathBuf::new(),
            },
        );
        assert_eq!(f.adding, Some(astra_mods::FPS_BOOST.id));
        // A second click while busy starts nothing.
        let _ = f.update(
            Message::AddAstra(astra_mods::CAPES.id),
            None,
            &Paths {
                root: PathBuf::new(),
            },
        );
        assert_eq!(f.adding, Some(astra_mods::FPS_BOOST.id));
        let (_, done) = f.update(
            Message::AstraAdded(Err("x".into())),
            None,
            &Paths {
                root: PathBuf::new(),
            },
        );
        assert!(matches!(done, Some(Done::Error(..))));
        assert_eq!(f.adding, None);
    }

    #[test]
    fn invalid_input_blocks_saving() {
        let mut f = Form::new(&inst());
        assert!(f.errors(None).is_empty());
        f.cfg.name = " ".into();
        f.width = "800".into();
        assert_eq!(f.errors(None).len(), 2);
        f.cfg.name = "Ok".into();
        f.height = "600".into();
        assert!(f.errors(None).is_empty());
        f.java_auto = false;
        f.java_text = "C:/does/not/exist/java.exe".into();
        assert_eq!(f.errors(None).len(), 1);
    }
}
