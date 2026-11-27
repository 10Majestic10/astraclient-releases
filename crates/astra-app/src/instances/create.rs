//! "Neue Instanz erstellen": choice → own profile (version, loader, name) or import from a file.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use astra_core::Paths;
use astra_core::astra_mods;
use astra_core::instance::import::{self, Preview};
use astra_core::instance::{self, Instance, InstanceConfig, Loader};
use astra_core::minecraft::loader;
use astra_core::minecraft::meta::{self, VersionEntry};
use futures::SinkExt;
use iced::widget::{Space, button, column, container, pick_list, row, text, text_input, toggler};
use iced::{Center, Element, Fill, Task};

use super::ui;
use crate::icon::{Icon, icon};
use crate::theme::{self, color, size, space};
use crate::widget;

const NAME_MAX: usize = 40;

/// Minecraft versions and which loaders support which version.
#[derive(Debug, Clone)]
pub struct Catalog {
    pub versions: Vec<VersionEntry>,
    /// `None`: the loader's list could not be loaded right now.
    support: HashMap<Loader, Option<HashSet<String>>>,
}

impl Catalog {
    pub async fn load(shared: &Path) -> Result<Self, String> {
        let manifest = meta::manifest(shared).await.map_err(|e| format!("{e:?}"))?;
        let (fabric, forge, neoforge, quilt) = futures::join!(
            loader::supported(Loader::Fabric),
            loader::supported(Loader::Forge),
            loader::supported(Loader::NeoForge),
            loader::supported(Loader::Quilt),
        );
        let set = |r: astra_core::minecraft::Result<Vec<String>>| {
            r.inspect_err(|e| tracing::warn!("loader list unavailable: {e:?}"))
                .ok()
                .map(|v| v.into_iter().collect())
        };
        Ok(Self {
            versions: manifest.versions,
            support: HashMap::from([
                (Loader::Fabric, set(fabric)),
                (Loader::Forge, set(forge)),
                (Loader::NeoForge, set(neoforge)),
                (Loader::Quilt, set(quilt)),
            ]),
        })
    }

    pub fn ids(&self, snapshots: bool) -> Vec<String> {
        self.versions
            .iter()
            .filter(|v| snapshots || v.kind == "release")
            .map(|v| v.id.clone())
            .collect()
    }

    pub fn latest_release(&self) -> Option<String> {
        self.versions
            .iter()
            .find(|v| v.kind == "release")
            .map(|v| v.id.clone())
    }

    /// Why `loader` cannot be used with `minecraft`, or `None` if it can.
    pub fn incompatible(&self, loader: Loader, minecraft: &str) -> Option<String> {
        if loader == Loader::Vanilla {
            return None;
        }
        match self.support.get(&loader) {
            Some(Some(set)) if set.contains(minecraft) => None,
            Some(Some(_)) => Some(format!(
                "{} gibt es für Minecraft {minecraft} nicht.",
                loader.label()
            )),
            _ => Some(format!("{} ist gerade nicht erreichbar.", loader.label())),
        }
    }

    #[cfg(test)]
    pub fn for_tests(versions: &[(&str, &str)], fabric: &[&str]) -> Self {
        Self {
            versions: versions
                .iter()
                .map(|(id, kind)| VersionEntry {
                    id: (*id).into(),
                    kind: (*kind).into(),
                    url: String::new(),
                    sha1: String::new(),
                })
                .collect(),
            support: HashMap::from([
                (
                    Loader::Fabric,
                    Some(fabric.iter().map(|s| (*s).to_string()).collect()),
                ),
                (Loader::Forge, None),
            ]),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    ChooseCustom,
    ChooseImport,
    Back,
    Close,
    Retry,
    Name(String),
    Version(String),
    Snapshots(bool),
    Loader(Loader),
    LoaderVersions(Loader, String, Result<Vec<String>, String>),
    LoaderVersion(String),
    /// "Möchtest du wichtige Astra Mods hinzufügen?" (default: yes).
    AstraMods(bool),
    Create,
    Created(Result<Instance, String>),
    PickFile,
    Picked(Option<PathBuf>),
    Inspected(Result<Arc<Preview>, String>),
    Import,
    ImportProgress(u64, u64),
    Imported(Result<Instance, String>),
}

pub enum Done {
    Close,
    Created(Box<Instance>),
}

#[derive(Default)]
pub enum Dialog {
    #[default]
    Choose,
    Custom(Form),
    Import(Import),
}

#[derive(Debug, Clone, PartialEq)]
enum LoaderVersions {
    NotNeeded,
    Loading,
    Ready(Vec<String>),
    Failed,
}

pub struct Form {
    name: String,
    name_edited: bool,
    version: Option<String>,
    snapshots: bool,
    loader: Loader,
    loader_versions: LoaderVersions,
    loader_version: Option<String>,
    creating: bool,
    astra_mods: bool,
    error: Option<String>,
    catalog_failed: bool,
}

pub enum Import {
    Idle,
    Inspecting,
    /// The preview and the Astra-mods choice.
    Ready(Arc<Preview>, bool),
    Importing(Arc<Preview>, f32),
    Failed(String),
}

impl Form {
    fn new() -> Self {
        Self {
            name: String::new(),
            name_edited: false,
            version: None,
            snapshots: false,
            loader: Loader::Vanilla,
            loader_versions: LoaderVersions::NotNeeded,
            loader_version: None,
            creating: false,
            astra_mods: true,
            error: None,
            catalog_failed: false,
        }
    }

    fn suggest_name(&mut self) {
        if !self.name_edited {
            let v = self.version.clone().unwrap_or_default();
            self.name = match self.loader {
                Loader::Vanilla => format!("Minecraft {v}"),
                l => format!("{} {v}", l.label()),
            };
        }
    }

    /// Picks up a changed version/loader: name suggestion and loader versions.
    fn changed(&mut self, catalog: Option<&Catalog>) -> Task<Message> {
        self.suggest_name();
        self.loader_version = None;
        let (Some(version), Some(catalog)) = (self.version.clone(), catalog) else {
            return Task::none();
        };
        if self.loader == Loader::Vanilla || catalog.incompatible(self.loader, &version).is_some() {
            self.loader_versions = LoaderVersions::NotNeeded;
            return Task::none();
        }
        self.loader_versions = LoaderVersions::Loading;
        let l = self.loader;
        Task::perform(
            async move {
                let r = loader::versions(l, &version)
                    .await
                    .map_err(|e| format!("{e:?}"));
                (l, version, r)
            },
            |(l, v, r)| Message::LoaderVersions(l, v, r),
        )
    }

    fn name_error(&self) -> Option<&'static str> {
        let name = self.name.trim();
        if name.is_empty() {
            Some("Gib deiner Instanz einen Namen.")
        } else if name.chars().count() > NAME_MAX {
            Some("Höchstens 40 Zeichen.")
        } else {
            None
        }
    }

    fn ready(&self, catalog: Option<&Catalog>) -> bool {
        let Some(version) = &self.version else {
            return false;
        };
        let loader_ok = self.loader == Loader::Vanilla
            || (catalog.is_some_and(|c| c.incompatible(self.loader, version).is_none())
                && self.loader_version.is_some());
        self.name_error().is_none() && loader_ok && !self.creating
    }
}

impl Dialog {
    pub fn catalog_ready(&mut self, catalog: &Catalog) -> Task<Message> {
        match self {
            Dialog::Custom(f) if f.version.is_none() => {
                f.catalog_failed = false;
                f.version = catalog.latest_release();
                f.changed(Some(catalog))
            }
            _ => Task::none(),
        }
    }

    pub fn catalog_failed(&mut self) {
        if let Dialog::Custom(f) = self {
            f.catalog_failed = true;
        }
    }

    pub fn update(
        &mut self,
        message: Message,
        catalog: Option<&Catalog>,
        paths: &Paths,
    ) -> (Task<Message>, Option<Done>) {
        let none = (Task::none(), None);
        match message {
            Message::Close => return (Task::none(), Some(Done::Close)),
            Message::Back => *self = Dialog::Choose,
            Message::Retry => {}
            Message::ChooseCustom => {
                let mut form = Form::new();
                let task = match catalog {
                    Some(c) => {
                        form.version = c.latest_release();
                        form.changed(Some(c))
                    }
                    None => Task::none(),
                };
                *self = Dialog::Custom(form);
                return (task, None);
            }
            Message::ChooseImport => {
                *self = Dialog::Import(Import::Idle);
                return self.update(Message::PickFile, catalog, paths);
            }
            Message::PickFile => {
                let task = Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Modpack oder Instanz importieren")
                            .add_filter("Modpack / Instanz", &["mrpack", "zip"])
                            .pick_file()
                            .await
                            .map(|f| f.path().to_owned())
                    },
                    Message::Picked,
                );
                return (task, None);
            }
            Message::Picked(None) => {}
            Message::Picked(Some(path)) => {
                *self = Dialog::Import(Import::Inspecting);
                let task = Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || import::inspect(&path).map(Arc::new))
                            .await
                            .map_err(|e| e.to_string())?
                    },
                    Message::Inspected,
                );
                return (task, None);
            }
            Message::Inspected(result) => {
                *self = Dialog::Import(match result {
                    Ok(p) => Import::Ready(p, true),
                    Err(e) => Import::Failed(e),
                });
            }
            Message::Import => {
                let Dialog::Import(Import::Ready(preview, astra)) = self else {
                    return none;
                };
                let (preview, astra) = (preview.clone(), *astra);
                *self = Dialog::Import(Import::Importing(preview.clone(), 0.0));
                let dir = paths.instances_dir();
                let task = Task::run(
                    iced::stream::channel(
                        32,
                        async move |mut tx: futures::channel::mpsc::Sender<Message>| {
                            let progress = tx.clone();
                            let report = move |done: u64, total: u64| {
                                let _ = progress
                                    .clone()
                                    .try_send(Message::ImportProgress(done, total));
                            };
                            let result = match import::apply(&preview, &dir, &report).await {
                                Ok(inst)
                                    if astra
                                        && astra_mods::ALL.iter().any(|m| m.fits(&inst.config)) =>
                                {
                                    with_astra_mods(inst).await
                                }
                                other => other,
                            };
                            let _ = tx.send(Message::Imported(result)).await;
                        },
                    ),
                    std::convert::identity,
                );
                return (task, None);
            }
            Message::ImportProgress(done, total) => {
                if let Dialog::Import(Import::Importing(_, f)) = self
                    && total > 0
                {
                    *f = done as f32 / total as f32;
                }
            }
            Message::Imported(Ok(inst)) => {
                return (Task::none(), Some(Done::Created(Box::new(inst))));
            }
            Message::Imported(Err(e)) => *self = Dialog::Import(Import::Failed(e)),
            Message::AstraMods(on) => match self {
                Dialog::Import(Import::Ready(_, astra)) => *astra = on,
                Dialog::Custom(form) => form.astra_mods = on,
                _ => {}
            },
            other => {
                let Dialog::Custom(form) = self else {
                    return none;
                };
                return form.update(other, catalog, paths);
            }
        }
        none
    }

    pub fn view<'a>(&'a self, catalog: Option<&'a Catalog>) -> Element<'a, Message> {
        let body = match self {
            Dialog::Choose => choose(),
            Dialog::Custom(form) => form.view(catalog),
            Dialog::Import(state) => import_view(state),
        };
        container(body).padding(space::XXL).into()
    }
}

impl Form {
    fn update(
        &mut self,
        message: Message,
        catalog: Option<&Catalog>,
        paths: &Paths,
    ) -> (Task<Message>, Option<Done>) {
        match message {
            Message::Name(name) => {
                self.name = name;
                self.name_edited = true;
            }
            Message::Version(v) => {
                self.version = Some(v);
                return (self.changed(catalog), None);
            }
            Message::Snapshots(on) => self.snapshots = on,
            Message::Loader(l) => {
                self.loader = l;
                return (self.changed(catalog), None);
            }
            Message::LoaderVersions(l, v, result) => {
                // Ignore answers for a selection the user already changed.
                if l == self.loader && self.version.as_deref() == Some(v.as_str()) {
                    match result {
                        Ok(list) => {
                            self.loader_version = list.first().cloned();
                            self.loader_versions = LoaderVersions::Ready(list);
                        }
                        Err(e) => {
                            tracing::warn!("loader versions unavailable: {e}");
                            self.loader_versions = LoaderVersions::Failed;
                        }
                    }
                }
            }
            Message::LoaderVersion(v) => self.loader_version = Some(v),
            Message::Create => {
                if !self.ready(catalog) {
                    self.name_edited = true;
                    return (Task::none(), None);
                }
                self.creating = true;
                self.error = None;
                let config = InstanceConfig {
                    name: self.name.trim().to_owned(),
                    minecraft: self.version.clone().unwrap_or_default(),
                    loader: self.loader,
                    loader_version: self.loader_version.clone(),
                    ..Default::default()
                };
                let dir = paths.instances_dir();
                let astra = self.astra_mods;
                let task = Task::perform(
                    async move {
                        let inst =
                            tokio::task::spawn_blocking(move || instance::create(&dir, config))
                                .await
                                .map_err(|e| e.to_string())?
                                .map_err(|e| e.to_string())?;
                        if astra {
                            with_astra_mods(inst).await
                        } else {
                            Ok(inst)
                        }
                    },
                    Message::Created,
                );
                return (task, None);
            }
            Message::Created(Ok(inst)) => {
                return (Task::none(), Some(Done::Created(Box::new(inst))));
            }
            Message::Created(Err(e)) => {
                self.creating = false;
                self.error = Some(format!("Die Instanz konnte nicht angelegt werden ({e})."));
            }
            _ => {}
        }
        (Task::none(), None)
    }

    fn view<'a>(&'a self, catalog: Option<&'a Catalog>) -> Element<'a, Message> {
        let header = ui::header(
            "Eigenes Profil erstellen",
            Some("Schritt 2 von 2".into()),
            Some(Message::Back),
            Message::Close,
        );
        let Some(catalog) = catalog else {
            let body: Element<'a, Message> = if self.catalog_failed {
                widget::state_card(
                    Icon::WifiOff,
                    color::WARN,
                    "Versionen nicht verfügbar",
                    "Die Liste der Minecraft-Versionen konnte nicht geladen werden.",
                    Some((Icon::Refresh, "Erneut versuchen", Message::Retry)),
                )
            } else {
                loading("Versionen werden geladen …")
            };
            return column![header, body].spacing(space::XL).into();
        };

        let name_note = (self.name_edited)
            .then(|| self.name_error())
            .flatten()
            .map(|e| (e.to_string(), true));
        let name = ui::field(
            "Name",
            text_input("z. B. Astra Survival", &self.name)
                .on_input(Message::Name)
                .on_submit(Message::Create)
                .padding(10)
                .size(size::BODY)
                .style(theme::input),
            name_note,
        );

        let versions = catalog.ids(self.snapshots);
        let version = ui::field(
            "Minecraft-Version",
            row![
                pick_list(versions, self.version.clone(), Message::Version)
                    .width(Fill)
                    .padding(10)
                    .text_size(size::BODY)
                    .style(theme::select)
                    .menu_style(theme::select_menu),
                toggler(self.snapshots)
                    .label("Snapshots")
                    .text_size(size::SMALL)
                    .on_toggle(Message::Snapshots),
            ]
            .spacing(space::LG)
            .align_y(Center),
            None,
        );

        let mc = self.version.as_deref().unwrap_or_default();
        let options = Loader::ALL
            .iter()
            .map(|&l| {
                let enabled = catalog.incompatible(l, mc).is_none();
                (
                    l.label().to_string(),
                    l == self.loader,
                    enabled.then_some(Message::Loader(l)),
                )
            })
            .collect();
        let loader_note = match (&self.loader_versions, catalog.incompatible(self.loader, mc)) {
            (_, Some(reason)) => Some((reason, true)),
            (LoaderVersions::Loading, _) => {
                Some(("Loader-Versionen werden geladen …".into(), false))
            }
            (LoaderVersions::Failed, _) => Some((
                "Loader-Versionen konnten nicht geladen werden. Prüfe deine Verbindung.".into(),
                true,
            )),
            _ if self.loader == Loader::Vanilla => Some((
                "Ohne Mods – das Spiel so, wie Mojang es ausliefert.".into(),
                false,
            )),
            _ => None,
        };
        let disabled: Vec<&str> = Loader::ALL
            .iter()
            .filter(|l| catalog.incompatible(**l, mc).is_some())
            .map(|l| l.label())
            .collect();
        let loader_hint = (!disabled.is_empty() && self.loader == Loader::Vanilla)
            .then(|| format!("Für {mc} nicht verfügbar: {}", disabled.join(", ")));
        let mut fields = column![
            name,
            version,
            ui::field("Modloader", ui::segments(options), loader_note)
        ]
        .spacing(space::XL);
        if let Some(hint) = loader_hint {
            fields = fields.push(text(hint).size(size::CAPTION).color(color::TEXT_MUTED));
        }
        if let LoaderVersions::Ready(list) = &self.loader_versions
            && list.len() > 1
        {
            fields = fields.push(ui::field(
                "Loader-Version",
                pick_list(
                    list.clone(),
                    self.loader_version.clone(),
                    Message::LoaderVersion,
                )
                .width(Fill)
                .padding(10)
                .text_size(size::BODY)
                .style(theme::select)
                .menu_style(theme::select_menu),
                Some(("Vorausgewählt ist die empfohlene Version.".into(), false)),
            ));
        }
        fields = fields.push(astra_section(
            self.astra_mods,
            &InstanceConfig {
                minecraft: mc.to_owned(),
                loader: self.loader,
                ..Default::default()
            },
        ));
        if let Some(e) = &self.error {
            fields = fields.push(text(e.as_str()).size(size::SMALL).color(color::ERROR));
        }
        let footer = row![
            Space::new().width(Fill),
            ui::secondary(None, "Abbrechen", Some(Message::Close)),
            ui::action(
                Icon::Plus,
                if self.creating {
                    "Wird erstellt …"
                } else {
                    "Instanz erstellen"
                },
                self.ready(Some(catalog)).then_some(Message::Create),
            ),
        ]
        .spacing(space::SM)
        .align_y(Center);
        column![header, fields, footer].spacing(space::XXL).into()
    }
}

/// Adds the bundled Astra mods, then what they need from Modrinth (Cape Provider). Without a
/// connection the instance is still created; the missing part is only logged.
async fn with_astra_mods(inst: instance::Instance) -> Result<instance::Instance, String> {
    let inst = tokio::task::spawn_blocking(move || astra_mods::add_to(&inst))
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

/// "Möchtest du wichtige Astra Mods hinzufügen?" with what that means for this instance,
/// plus the announced mods. Shared by "Eigenes Profil" and "Aus Datei".
fn astra_section<'a>(on: bool, cfg: &InstanceConfig) -> Element<'a, Message> {
    let mut list = column![].spacing(space::MD);
    for m in astra_mods::ALL {
        let status: Element<'a, Message> = match (on, m.unavailable_reason(cfg)) {
            (true, None) => widget::tag("Wird hinzugefügt"),
            (false, None) => text("Nicht ausgewählt")
                .size(size::CAPTION)
                .color(color::TEXT_MUTED)
                .into(),
            (_, Some(reason)) => text(reason)
                .size(size::CAPTION)
                .color(color::TEXT_MUTED)
                .into(),
        };
        list = list.push(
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
    for (name, summary) in astra_mods::COMING_SOON {
        list = list.push(
            row![
                container(icon(Icon::Image, 16.0, color::TEXT_MUTED))
                    .center(32)
                    .style(theme::icon_tile),
                column![
                    text(*name)
                        .size(size::SMALL)
                        .font(theme::FONT_SEMIBOLD)
                        .color(color::TEXT_SECONDARY),
                    text(*summary).size(size::CAPTION).color(color::TEXT_MUTED),
                ]
                .spacing(2)
                .width(Fill),
                widget::tag("Kommt bald"),
            ]
            .spacing(space::MD)
            .align_y(Center),
        );
    }
    column![
        row![
            text("Möchtest du wichtige Astra Mods hinzufügen?")
                .size(size::SMALL)
                .font(theme::FONT_MEDIUM)
                .color(color::TEXT_SECONDARY)
                .width(Fill),
            container(ui::segments(vec![
                ("Ja".to_string(), on, Some(Message::AstraMods(true))),
                ("Nein".to_string(), !on, Some(Message::AstraMods(false))),
            ]))
            .width(160),
        ]
        .spacing(space::MD)
        .align_y(Center),
        container(list)
            .padding(space::MD)
            .width(Fill)
            .style(theme::card),
    ]
    .spacing(space::SM)
    .into()
}

fn choose<'a>() -> Element<'a, Message> {
    let option = |i: Icon, title: &'a str, body: &'a str, msg: Message| {
        button(
            column![
                container(icon(i, 22.0, color::ACCENT))
                    .center(48)
                    .style(theme::icon_tile),
                text(title).size(size::TITLE).font(theme::FONT_SEMIBOLD),
                text(body).size(size::SMALL).color(color::TEXT_SECONDARY),
            ]
            .spacing(space::MD),
        )
        .width(Fill)
        // Equal height for both choices, whatever their text length.
        .height(iced::Length::Fixed(196.0))
        .padding(space::XL)
        .style(theme::tile(false))
        .on_press(msg)
    };
    column![
        ui::header(
            "Neue Instanz erstellen",
            Some("Schritt 1 von 2".into()),
            None,
            Message::Close
        ),
        text("Wie möchtest du deine Instanz erstellen?")
            .size(size::BODY)
            .color(color::TEXT_SECONDARY),
        row![
            option(
                Icon::Plus,
                "Eigenes Profil erstellen",
                "Minecraft-Version und Modloader selbst wählen. Mods fügst du danach hinzu.",
                Message::ChooseCustom
            ),
            option(
                Icon::FileUp,
                "Aus Datei erstellen",
                "Modrinth-Modpack (.mrpack) oder einen Prism-, MultiMC- oder CurseForge-Export (.zip) übernehmen.",
                Message::ChooseImport
            ),
        ]
        .spacing(space::MD),
    ]
    .spacing(space::XL)
    .into()
}

fn import_view(state: &Import) -> Element<'_, Message> {
    let header = ui::header(
        "Aus Datei erstellen",
        Some("Schritt 2 von 2".into()),
        Some(Message::Back),
        Message::Close,
    );
    let body: Element<'_, Message> = match state {
        Import::Idle => widget::state_card(
            Icon::FileUp,
            color::ACCENT,
            "Datei auswählen",
            "Unterstützt: Modrinth-Modpacks (.mrpack) und Exporte aus Prism Launcher, MultiMC oder CurseForge (.zip).",
            Some((Icon::FolderOpen, "Datei wählen", Message::PickFile)),
        ),
        Import::Inspecting => loading("Datei wird geprüft …"),
        Import::Failed(e) => widget::state_card(
            Icon::CircleAlert,
            color::ERROR,
            "Import nicht möglich",
            e.as_str(),
            Some((Icon::FolderOpen, "Andere Datei wählen", Message::PickFile)),
        ),
        Import::Ready(p, astra) => column![
            preview(p),
            astra_section(
                *astra,
                &InstanceConfig {
                    minecraft: p.minecraft.clone(),
                    loader: p.loader,
                    ..Default::default()
                }
            )
        ]
        .spacing(space::LG)
        .into(),
        Import::Importing(p, _) => preview(p),
    };
    let footer: Element<'_, Message> = match state {
        Import::Ready(..) => row![
            Space::new().width(Fill),
            ui::secondary(
                Some(Icon::FolderOpen),
                "Andere Datei",
                Some(Message::PickFile)
            ),
            ui::action(Icon::Download, "Importieren", Some(Message::Import)),
        ]
        .spacing(space::SM)
        .align_y(Center)
        .into(),
        Import::Importing(_, f) => row![
            iced::widget::canvas(widget::Ring(*f)).width(18).height(18),
            text(format!("Dateien werden geladen … {:.0} %", f * 100.0))
                .size(size::SMALL)
                .color(color::TEXT_SECONDARY),
        ]
        .spacing(space::SM)
        .align_y(Center)
        .into(),
        _ => Space::new().into(),
    };
    column![header, body, footer].spacing(space::XL).into()
}

fn preview(p: &Preview) -> Element<'_, Message> {
    let loader = match (&p.loader, &p.loader_version) {
        (Loader::Vanilla, _) => "Vanilla".to_string(),
        (l, Some(v)) => format!("{} {v}", l.label()),
        (l, None) => l.label().to_string(),
    };
    let mut facts = vec![
        format!("{} Mods", p.counts.mods),
        format!("{} Resourcepacks", p.counts.resourcepacks),
        format!("{} Shader", p.counts.shaders),
    ];
    if p.counts.configs {
        facts.push("Konfigurationen".into());
    }
    let mut col = column![
        row![
            ui::thumb(&p.name, 44.0),
            column![
                text(p.name.as_str())
                    .size(size::TITLE)
                    .font(theme::FONT_SEMIBOLD),
                text(p.format.label())
                    .size(size::SMALL)
                    .color(color::TEXT_SECONDARY),
            ]
            .spacing(2),
        ]
        .spacing(space::MD)
        .align_y(Center),
        row![
            ui::meta_chip(format!("Minecraft {}", p.minecraft), color::ACCENT),
            ui::meta_chip(loader, color::ACCENT),
        ]
        .spacing(space::SM),
        text(facts.join("  ·  "))
            .size(size::SMALL)
            .color(color::TEXT_SECONDARY),
    ]
    .spacing(space::MD);
    for w in &p.warnings {
        col = col.push(
            row![
                icon(Icon::TriangleAlert, 16.0, color::WARN),
                text(w.as_str())
                    .size(size::SMALL)
                    .color(color::TEXT_SECONDARY)
            ]
            .spacing(space::SM),
        );
    }
    container(col)
        .padding(space::LG)
        .width(Fill)
        .style(theme::card)
        .into()
}

fn loading<'a>(label: &'a str) -> Element<'a, Message> {
    container(
        row![
            iced::widget::canvas(widget::Ring(0.3)).width(18).height(18),
            text(label).size(size::SMALL).color(color::TEXT_SECONDARY)
        ]
        .spacing(space::SM)
        .align_y(Center),
    )
    .center_x(Fill)
    .padding(space::XXL)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths() -> Paths {
        Paths {
            root: std::env::temp_dir().join("astra-create-tests"),
        }
    }

    #[test]
    fn astra_mods_are_offered_with_yes_preselected() {
        let c = Catalog::for_tests(&[("1.21.11", "release")], &["1.21.11"]);
        let mut d = Dialog::default();
        let _ = d.update(Message::ChooseCustom, Some(&c), &paths());
        let Dialog::Custom(f) = &d else { panic!() };
        assert!(f.astra_mods, "Ja is the default");
        let _ = d.update(Message::AstraMods(false), Some(&c), &paths());
        let Dialog::Custom(f) = &d else { panic!() };
        assert!(!f.astra_mods);
    }

    #[test]
    fn incompatible_loaders_are_blocked_with_a_reason() {
        let c = Catalog::for_tests(&[("1.21.4", "release"), ("1.8.9", "release")], &["1.21.4"]);
        assert!(c.incompatible(Loader::Fabric, "1.21.4").is_none());
        assert!(
            c.incompatible(Loader::Fabric, "1.8.9")
                .unwrap()
                .contains("1.8.9")
        );
        assert!(
            c.incompatible(Loader::Forge, "1.21.4")
                .unwrap()
                .contains("nicht erreichbar")
        );
        assert!(c.incompatible(Loader::Vanilla, "1.8.9").is_none());
    }

    #[test]
    fn form_suggests_names_and_validates() {
        let c = Catalog::for_tests(
            &[("1.21.4", "release"), ("24w14a", "snapshot")],
            &["1.21.4"],
        );
        let mut d = Dialog::default();
        let _ = d.update(Message::ChooseCustom, Some(&c), &paths());
        let Dialog::Custom(f) = &mut d else { panic!() };
        assert_eq!(f.version.as_deref(), Some("1.21.4"));
        assert_eq!(f.name, "Minecraft 1.21.4");
        assert!(f.ready(Some(&c)));
        assert_eq!(c.ids(false), ["1.21.4"]);
        assert_eq!(c.ids(true).len(), 2);

        let _ = d.update(Message::Loader(Loader::Fabric), Some(&c), &paths());
        let Dialog::Custom(f) = &mut d else { panic!() };
        assert_eq!(f.name, "Fabric 1.21.4");
        assert!(!f.ready(Some(&c)), "waits for the loader version");
        let _ = d.update(
            Message::LoaderVersions(Loader::Fabric, "1.21.4".into(), Ok(vec!["0.16.9".into()])),
            Some(&c),
            &paths(),
        );
        let _ = d.update(Message::Name("  ".into()), Some(&c), &paths());
        let Dialog::Custom(f) = &d else { panic!() };
        assert_eq!(f.loader_version.as_deref(), Some("0.16.9"));
        assert_eq!(f.name_error(), Some("Gib deiner Instanz einen Namen."));
        assert!(!f.ready(Some(&c)));
    }
}
