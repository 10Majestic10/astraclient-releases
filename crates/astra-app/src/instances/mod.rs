//! Instances feature (Phase 7): overview on Profile, creation dialog, instance view, settings,
//! Modrinth browser and launching. It owns its state and messages; `App` only forwards them and
//! carries out `Effect`s (toasts, sign-in), so the app shell does not grow with every feature.

pub mod browser;
pub mod create;
pub mod detail;
pub mod list;
pub mod settings;
pub mod ui;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use astra_core::Paths;
use astra_core::auth::{self, AuthError, Restored};
use astra_core::instance::{self, Instance};
use astra_core::minecraft::{self, Progress, Stage, launch};
use futures::SinkExt;
use iced::{Element, Task};

use crate::model::{Account, Activity, Instances, Model};

#[derive(Debug, Clone)]
pub enum Message {
    Loaded(Vec<Instance>),
    Open(String),
    Back,
    Escape,
    NewInstance,
    CatalogLoaded(Result<Arc<create::Catalog>, String>),
    Create(create::Message),
    Detail(detail::Message),
    Settings(settings::Message),
    Browser(browser::Message),
    Play(String),
    Progress(String, Progress),
    Finished(String, Result<u64, minecraft::Error>),
    OpenPath(PathBuf),
    DismissError(String),
}

/// Things only `App` can do.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Problem: warning tone.
    Toast(&'static str, String),
    /// Something worked: success tone.
    Notice(&'static str, String),
    /// Remember this instance for the Start page.
    Select(String),
    SignIn,
    SessionExpired,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Job {
    Preparing(Progress),
    Running,
}

/// Why the last start failed, shown under the play button until dismissed or retried.
#[derive(Debug, Clone, PartialEq)]
pub struct LaunchError {
    pub title: &'static str,
    pub body: String,
    pub log: Option<PathBuf>,
}

#[derive(Default)]
pub struct State {
    pub open: Option<detail::Detail>,
    pub dialog: Option<create::Dialog>,
    pub settings: Option<settings::Form>,
    pub browser: Option<browser::Browser>,
    /// Minecraft versions and loader support; loaded on first need.
    pub catalog: Option<Arc<create::Catalog>>,
    catalog_loading: bool,
    pub jobs: HashMap<String, Job>,
    pub errors: HashMap<String, LaunchError>,
}

impl State {
    /// Reads the instance list (off the UI thread).
    pub fn reload(paths: &Paths) -> Task<Message> {
        let dir = paths.instances_dir();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || instance::list(&dir))
                    .await
                    .unwrap_or_default()
            },
            Message::Loaded,
        )
    }

    fn load_catalog(&mut self, paths: &Paths) -> Task<Message> {
        if self.catalog.is_some() || self.catalog_loading {
            return Task::none();
        }
        self.catalog_loading = true;
        let shared = paths.shared_dir();
        Task::perform(
            async move { create::Catalog::load(&shared).await.map(Arc::new) },
            Message::CatalogLoaded,
        )
    }

    pub fn job(&self, id: &str) -> Option<Job> {
        self.jobs.get(id).copied()
    }

    /// Something on top of the page that Esc closes.
    pub fn has_overlay(&self) -> bool {
        self.dialog.is_some() || self.settings.is_some() || self.browser.is_some()
    }

    pub fn update(
        &mut self,
        message: Message,
        model: &mut Model,
        paths: &Paths,
        effects: &mut Vec<Effect>,
    ) -> Task<Message> {
        match message {
            Message::Loaded(list) => {
                if let Some(open) = &mut self.open {
                    match list.iter().find(|i| i.id == open.id) {
                        Some(inst) => open.sync(inst),
                        None => self.open = None,
                    }
                }
                model.instances = Instances::Ready(list);
            }
            Message::Open(id) => {
                model.selected_instance = Some(id.clone());
                effects.push(Effect::Select(id.clone()));
                let Some(inst) = find(model, &id) else {
                    return Task::none();
                };
                let (detail, task) = detail::Detail::new(inst);
                self.open = Some(detail);
                return task.map(Message::Detail);
            }
            Message::Back => self.open = None,
            Message::Escape => {
                if self.browser.is_some() {
                    self.browser = None;
                } else if self.settings.is_some() {
                    self.settings = None;
                } else if self.dialog.is_some() {
                    self.dialog = None;
                } else if let Some(d) = &mut self.open
                    && !d.escape()
                {
                    self.open = None;
                }
            }
            Message::NewInstance => {
                self.dialog = Some(create::Dialog::default());
                return self.load_catalog(paths);
            }
            Message::CatalogLoaded(result) => {
                self.catalog_loading = false;
                match result {
                    Ok(catalog) => {
                        self.catalog = Some(catalog.clone());
                        let mut tasks = Vec::new();
                        if let Some(d) = &mut self.dialog {
                            tasks.push(d.catalog_ready(&catalog).map(Message::Create));
                        }
                        if let Some(f) = &mut self.settings {
                            tasks.push(f.catalog_ready(&catalog).map(Message::Settings));
                        }
                        return Task::batch(tasks);
                    }
                    Err(e) => {
                        tracing::warn!("version list unavailable: {e}");
                        if let Some(d) = &mut self.dialog {
                            d.catalog_failed();
                        }
                        effects.push(Effect::Toast(
                            "Versionen nicht verfügbar",
                            "Die Minecraft-Versionen konnten nicht geladen werden. Prüfe deine Internetverbindung.".into(),
                        ));
                    }
                }
            }
            Message::Create(m) => {
                if matches!(m, create::Message::Retry) {
                    return self.load_catalog(paths);
                }
                let Some(dialog) = &mut self.dialog else {
                    return Task::none();
                };
                let (task, done) = dialog.update(m, self.catalog.as_deref(), paths);
                match done {
                    Some(create::Done::Close) => self.dialog = None,
                    Some(create::Done::Created(inst)) => {
                        self.dialog = None;
                        let id = inst.id.clone();
                        if let Instances::Ready(list) = &mut model.instances {
                            list.insert(0, *inst);
                        }
                        effects.push(Effect::Notice(
                            "Instanz erstellt",
                            "Spieldateien werden beim ersten Start geladen.".into(),
                        ));
                        return self.update(Message::Open(id), model, paths, effects);
                    }
                    None => {}
                }
                return task.map(Message::Create);
            }
            Message::Detail(m) => {
                let Some(d) = &mut self.open else {
                    return Task::none();
                };
                let (task, action) = d.update(m, paths);
                let task = task.map(Message::Detail);
                return match action {
                    Some(detail::Action::Settings) => {
                        let Some(inst) = find(model, &d.id) else {
                            return task;
                        };
                        self.settings = Some(settings::Form::new(inst));
                        Task::batch([task, self.load_catalog(paths)])
                    }
                    Some(detail::Action::Browse(kind)) => {
                        let Some(inst) = find(model, &d.id) else {
                            return task;
                        };
                        let (b, t) = browser::Browser::new(inst, kind, paths);
                        self.browser = Some(b);
                        Task::batch([task, t.map(Message::Browser)])
                    }
                    Some(detail::Action::Changed) => Task::batch([task, Self::reload(paths)]),
                    Some(detail::Action::Toast(title, body)) => {
                        effects.push(Effect::Toast(title, body));
                        task
                    }
                    Some(detail::Action::Notice(title, body)) => {
                        effects.push(Effect::Notice(title, body));
                        Task::batch([task, Self::reload(paths)])
                    }
                    None => task,
                };
            }
            Message::Settings(m) => {
                let Some(form) = &mut self.settings else {
                    return Task::none();
                };
                let (task, done) = form.update(m, self.catalog.as_deref(), paths);
                let task = task.map(Message::Settings);
                return match done {
                    Some(settings::Done::Close) => {
                        self.settings = None;
                        task
                    }
                    Some(settings::Done::Saved) => {
                        self.settings = None;
                        effects.push(Effect::Notice("Einstellungen gespeichert", String::new()));
                        Task::batch([task, Self::reload(paths)])
                    }
                    Some(settings::Done::AstraAdded(name)) => {
                        effects.push(Effect::Notice(
                            "Astra Mod hinzugefügt",
                            format!("{name} ist ab dem nächsten Start aktiv."),
                        ));
                        let refresh = self.open.as_mut().map(|d| d.refresh().map(Message::Detail));
                        Task::batch([task, Self::reload(paths)].into_iter().chain(refresh))
                    }
                    Some(settings::Done::Deleted) => {
                        self.settings = None;
                        self.open = None;
                        effects.push(Effect::Notice("Instanz gelöscht", String::new()));
                        Task::batch([task, Self::reload(paths)])
                    }
                    Some(settings::Done::Error(title, body)) => {
                        effects.push(Effect::Toast(title, body));
                        task
                    }
                    None => task,
                };
            }
            Message::Browser(browser::Message::Close) => self.browser = None,
            Message::Browser(m) => {
                let Some(b) = &mut self.browser else {
                    return Task::none();
                };
                let (task, changed) = b.update(m, paths);
                let task = task.map(Message::Browser);
                if changed && let Some(d) = &mut self.open {
                    let refresh = d.refresh().map(Message::Detail);
                    return Task::batch([task, refresh, Self::reload(paths)]);
                }
                return task;
            }
            Message::Play(id) => {
                if self.jobs.contains_key(&id) {
                    return Task::none();
                }
                if !matches!(model.account, Account::SignedIn { .. }) {
                    effects.push(Effect::SignIn);
                    return Task::none();
                }
                let Some(inst) = find(model, &id).cloned() else {
                    return Task::none();
                };
                self.errors.remove(&id);
                self.jobs
                    .insert(id.clone(), Job::Preparing(Progress::new(Stage::Account)));
                model.selected_instance = Some(id.clone());
                effects.push(Effect::Select(id));
                return play(paths.clone(), inst);
            }
            Message::Progress(id, p) => {
                let name = find(model, &id).map(|i| i.config.name.clone());
                if p.stage == Stage::Running {
                    self.jobs.insert(id, Job::Running);
                    model.activity = None;
                } else if let Some(job) = self.jobs.get_mut(&id) {
                    *job = Job::Preparing(p);
                    model.activity = Some(Activity {
                        label: format!("{} · {}", name.unwrap_or_default(), stage_label(p.stage)),
                        progress: p.fraction(),
                    });
                }
            }
            Message::Finished(id, result) => {
                self.jobs.remove(&id);
                model.activity = None;
                if let Err(e) = result {
                    tracing::warn!("launch of {id} failed: {e:?}");
                    if matches!(e, minecraft::Error::Account(AuthError::Expired)) {
                        effects.push(Effect::SessionExpired);
                    }
                    let error = describe(&e);
                    effects.push(Effect::Toast(error.title, error.body.clone()));
                    self.errors.insert(id, error);
                }
                return Self::reload(paths);
            }
            Message::OpenPath(path) => {
                if let Err(e) = std::process::Command::new("explorer").arg(&path).spawn() {
                    tracing::warn!("could not open {}: {e}", path.display());
                }
            }
            Message::DismissError(id) => {
                self.errors.remove(&id);
            }
        }
        Task::none()
    }

    /// Profile page: the instance view when one is open, otherwise the overview.
    pub fn page<'a>(&'a self, model: &'a Model, pulse: f32) -> Element<'a, Message> {
        match &self.open {
            Some(d) => match find(model, &d.id) {
                Some(inst) => d.view(inst, model, self),
                None => list::view(model, self, pulse),
            },
            None => list::view(model, self, pulse),
        }
    }

    /// Dialog or panel above the page, if any.
    pub fn overlay<'a>(&'a self, model: &'a Model) -> Option<Element<'a, Message>> {
        if let Some(b) = &self.browser {
            return Some(ui::modal(b.view().map(Message::Browser), 980.0));
        }
        if let Some(f) = &self.settings {
            return Some(ui::modal(
                f.view(self.catalog.as_deref()).map(Message::Settings),
                640.0,
            ));
        }
        if let Some(d) = &self.dialog {
            return Some(ui::modal(
                d.view(self.catalog.as_deref()).map(Message::Create),
                560.0,
            ));
        }
        self.open
            .as_ref()
            .and_then(|d| d.overlay(model))
            .map(|e| ui::modal(e, 440.0))
    }
}

fn find<'a>(model: &'a Model, id: &str) -> Option<&'a Instance> {
    match &model.instances {
        Instances::Ready(list) => list.iter().find(|i| i.id == id),
        Instances::Loading => None,
    }
}

pub fn stage_label(stage: Stage) -> &'static str {
    match stage {
        Stage::Account => "Anmeldung wird geprüft",
        Stage::Java => "Java wird geladen",
        Stage::Loader => "Modloader wird installiert",
        Stage::Game => "Spieldateien werden geladen",
        Stage::Starting => "Wird gestartet",
        Stage::Running => "Läuft",
    }
}

/// Installs what is missing and runs the game, reporting progress as messages.
fn play(paths: Paths, inst: Instance) -> Task<Message> {
    let id = inst.id.clone();
    Task::run(
        iced::stream::channel(
            32,
            async move |mut tx: futures::channel::mpsc::Sender<Message>| {
                let result = async {
                    // A fresh Minecraft token for every start (they expire after 24 h).
                    let account = match auth::restore(&paths.root).await {
                        Restored::Session(s) => launch::Account {
                            name: s.profile.name,
                            uuid: s.profile.id,
                            token: s.minecraft_token,
                        },
                        Restored::Failed(_, e) => return Err(minecraft::Error::Account(e)),
                        Restored::NotSignedIn => {
                            return Err(minecraft::Error::Account(AuthError::Expired));
                        }
                    };
                    let progress = tx.clone();
                    let pid = id.clone();
                    let report = move |p: Progress| {
                        let _ = progress.clone().try_send(Message::Progress(pid.clone(), p));
                    };
                    launch::run(&paths, &inst, &account, &report).await
                }
                .await;
                let _ = tx.send(Message::Finished(id, result)).await;
            },
        ),
        std::convert::identity,
    )
}

/// Cause and way out for every launch failure.
pub fn describe(e: &minecraft::Error) -> LaunchError {
    use minecraft::Error as E;
    let (title, body, log) = match e {
        E::Network(_) => (
            "Keine Verbindung",
            "Spieldateien konnten nicht geladen werden. Prüfe deine Internetverbindung und versuche es erneut.".to_owned(),
            None,
        ),
        E::Integrity(_) => (
            "Download fehlerhaft",
            "Eine Datei kam beschädigt an und wurde verworfen. Versuche es erneut.".to_owned(),
            None,
        ),
        E::Io(detail) => (
            "Speicherfehler",
            format!("Dateien konnten nicht geschrieben werden ({detail}). Ist genug Speicherplatz frei?"),
            None,
        ),
        E::NotFound(what) => (
            "Nicht verfügbar",
            format!("{what} wurde nicht gefunden. Wähle in den Einstellungen eine andere Version."),
            None,
        ),
        E::Install(detail) => (
            "Modloader-Installation fehlgeschlagen",
            format!("Der Installer meldete einen Fehler ({detail}). Versuche es erneut oder wähle eine andere Loader-Version."),
            None,
        ),
        E::Account(AuthError::Network(_)) => (
            "Keine Verbindung",
            "Deine Anmeldung konnte nicht erneuert werden. Prüfe deine Internetverbindung.".to_owned(),
            None,
        ),
        E::Account(_) => (
            "Erneut anmelden",
            "Deine Sitzung ist abgelaufen. Melde dich erneut an, um zu spielen.".to_owned(),
            None,
        ),
        E::Crashed { code, log } => (
            "Minecraft wurde unerwartet beendet",
            format!(
                "Das Spiel hat sich kurz nach dem Start beendet{}. Häufige Ursachen: inkompatible Mods oder zu wenig Arbeitsspeicher.",
                code.map(|c| format!(" (Code {c})")).unwrap_or_default()
            ),
            Some(log.clone()),
        ),
    };
    LaunchError { title, body, log }
}
