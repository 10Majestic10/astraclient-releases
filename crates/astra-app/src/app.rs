//! Application state, messages and the window layout.
//! Rule: `update` and `view` never touch disk or network; I/O runs in `Task`s on the executor.

use std::sync::Arc;
use std::time::{Duration, Instant};

use astra_core::auth::{self, AuthError, Profile, Restored, Session};
use astra_core::skin::{self as skin_file, Skin};
use astra_core::{Config, Paths};
use iced::animation::Easing;
use iced::widget::{Space, column, container, float, image, mouse_area, row, rule, stack, text};
use iced::{
    Animation, Color, Element, Fill, Size, Subscription, Task, Theme, Vector, keyboard, window,
};

use crate::icon::{Icon, icon};
use crate::instances::{self, Effect};
use crate::model::{Account, Instances, Model, News};
use crate::route::Route;
use crate::shortcuts::{self, Shortcut};
use crate::skin::SkinState;
use crate::theme::{self, color, layout, motion, size, space};
use crate::{platform, view};

/// One arrow-key step turns the model by 30°.
const TURN_STEP: f32 = std::f32::consts::PI / 6.0;
/// The model sweeps in from this angle once the skin has loaded.
const INTRO_TURN: f32 = -0.6;
const INTRO: Duration = Duration::from_millis(900);

/// Extra rotation of the 3D model, eased (ease-out cubic) from `from` to `to`.
#[derive(Debug, Clone, Copy)]
struct Turn {
    from: f32,
    to: f32,
    start: Instant,
    duration: Duration,
}

impl Turn {
    fn at_rest(now: Instant) -> Self {
        Self {
            from: 0.0,
            to: 0.0,
            start: now,
            duration: Duration::ZERO,
        }
    }

    fn value(&self, now: Instant) -> f32 {
        if self.duration.is_zero() {
            return self.to;
        }
        let t = (now.saturating_duration_since(self.start).as_secs_f32()
            / self.duration.as_secs_f32())
        .min(1.0);
        self.from + (self.to - self.from) * (1.0 - (1.0 - t).powi(3))
    }

    fn moving(&self, now: Instant) -> bool {
        now < self.start + self.duration
    }
}

pub struct App {
    route: Route,
    config: Config,
    paths: Paths,
    model: Model,
    stage_background: image::Handle,
    avatar: image::Handle,
    menu_open: bool,
    toast: Option<Toast>,
    next_toast_id: u64,
    /// Plays on every route change: page rises 6 px into place, nav indicator grows.
    page_enter: Animation<bool>,
    /// Off when Windows "Show animations" is off: no motion, no frame subscription.
    animations: bool,
    now: Instant,
    started: Instant,
    skin: SkinState,
    turn: Turn,
    /// Real account and data; off for design previews with sample data.
    live: bool,
    /// Running browser sign-in, so it can be cancelled.
    sign_in: Option<iced::task::Handle>,
    instances: instances::State,
    mods: crate::mods::State,
    skins: crate::skins::State,
    capes: crate::capes::State,
    clips: crate::clips::State,
    /// Signed-in player (also when offline with a saved sign-in); used by Skins and Capes.
    profile: Option<Profile>,
    /// Loaded post images by post id.
    news_images: view::news::Images,
    /// Open post: id and its parsed Markdown.
    news_open: Option<(String, Vec<iced::widget::markdown::Item>)>,
    /// Link from a post waiting for confirmation.
    news_link: Option<String>,
}

#[derive(Debug, Clone)]
struct Toast {
    id: u64,
    icon: Icon,
    tint: Color,
    title: &'static str,
    body: String,
    shown: Instant,
}

#[derive(Debug, Clone)]
pub enum Message {
    Navigate(Route),
    Instances(instances::Message),
    Mods(crate::mods::Message),
    Skins(crate::skins::Message),
    Capes(crate::capes::Message),
    Clips(crate::clips::Message),
    NewsLoaded(Result<Option<Vec<crate::model::NewsItem>>, String>),
    NewsImage(String, Option<Vec<u8>>),
    NewsRefresh,
    NewsOpen(String),
    NewsClose,
    NewsLink(String),
    NewsLinkOpen,
    NewsLinkCancel,
    ToggleAccountMenu,
    CloseMenu,
    /// A control whose feature is not built yet: explains that instead of doing nothing.
    Unavailable(&'static str),
    DismissToast(u64),
    Frame(Instant),
    WindowReady(u64),
    WindowResized(Size),
    CloseRequested,
    ConfigSaved(Result<(), String>),
    SkinLoaded(Result<Arc<Skin>, String>),
    SignIn,
    CancelSignIn,
    SignInDone(Result<Session, AuthError>),
    Restored(Restored),
    SignOut,
    SignedOut(Result<(), String>),
    Key(keyboard::Event),
}

impl App {
    pub fn new(
        config: Config,
        paths: Paths,
        model: Model,
        route: Route,
        live: bool,
    ) -> (Self, Task<Message>) {
        let now = Instant::now();
        let animations = platform::system_animations_enabled();
        let mods = crate::mods::State::new(&paths);
        let skins = crate::skins::State::new(paths.root.clone());
        let capes = crate::capes::State::new(
            &paths,
            config.foreign_capes,
            config.favorite_capes.clone(),
            !config.hide_presence,
        );
        let clips = crate::clips::State::new(&paths, config.clips.clone());
        let mut app = Self {
            route,
            config,
            paths,
            stage_background: view::stage::background(),
            avatar: view::topbar::placeholder_avatar(),
            menu_open: false,
            toast: None,
            next_toast_id: 0,
            page_enter: Animation::new(true),
            animations,
            now,
            started: now,
            skin: SkinState::Loading,
            turn: Turn::at_rest(now),
            model,
            live,
            sign_in: None,
            instances: instances::State::default(),
            mods,
            skins,
            capes,
            clips,
            profile: None,
            news_images: view::news::Images::new(),
            news_open: None,
            news_link: None,
        };
        tracing::info!(
            "ui booted in {:?} (animations: {animations})",
            now.elapsed()
        );
        // Background problems stay visible (no auto-dismiss timer) until replaced.
        if let Some((title, body)) = app.model.background_error {
            let _keep_visible = app.show_toast(Icon::TriangleAlert, color::WARN, title, body);
        }
        let style_window = window::latest()
            .and_then(window::raw_id::<Message>)
            .map(Message::WindowReady);
        // A saved sign-in is restored first; its result decides which skin to load.
        let first = if live && auth::has_saved(&app.paths.root) {
            app.model.account = Account::Loading;
            let root = app.paths.root.clone();
            Task::perform(async move { auth::restore(&root).await }, Message::Restored)
        } else {
            app.load_skin(None)
        };
        let mut tasks = vec![style_window, first];
        if live {
            app.model.instances = Instances::Loading;
            app.model.selected_instance = app.config.last_instance.clone();
            tasks.push(instances::State::reload(&app.paths).map(Message::Instances));
            if app.route == Route::Mods {
                tasks.push(app.mods.enter().map(Message::Mods));
            }
            if app.route == Route::Skins {
                tasks.push(app.skins.enter().map(Message::Skins));
            }
            if app.route == Route::Capes {
                tasks.push(app.capes.enter(None).map(Message::Capes));
            }
            if app.route == Route::Clips {
                tasks.push(app.clips.enter().map(Message::Clips));
            }
            // Cached news show at once; the download only replaces them when something changed.
            app.model.news = match astra_core::news::cached(&app.paths.cache_dir()) {
                Some(items) if items.is_empty() => News::Empty,
                Some(items) => {
                    tasks.push(app.load_news_images(&items));
                    News::Items(items)
                }
                None => News::Loading,
            };
            tasks.push(app.fetch_news());
        }
        (app, Task::batch(tasks))
    }

    /// The player's skin, or Steve when signed out or without a custom skin. Cached on disk.
    fn load_skin(&self, profile: Option<&Profile>) -> Task<Message> {
        let cache = self.paths.cache_dir();
        let (url, slim) = profile
            .and_then(|p| Some((p.skin_url.clone()?, p.slim)))
            .unwrap_or_else(|| (skin_file::STEVE_URL.to_owned(), false));
        Task::perform(
            async move { skin_file::fetch(&url, slim, &cache).await.map(Arc::new) },
            Message::SkinLoaded,
        )
    }

    fn signed_in(&mut self, profile: &Profile) -> Task<Message> {
        self.model.account = Account::SignedIn {
            name: profile.name.clone(),
        };
        self.profile = Some(profile.clone());
        Task::batch([
            self.load_skin(Some(profile)),
            self.capes.account_changed(&profile.id).map(Message::Capes),
        ])
    }

    /// Every sign-in problem gets its own explanation and next step.
    fn auth_error(&mut self, e: &AuthError) -> Task<Message> {
        let (title, body) = match e {
            AuthError::Cancelled => (
                "Anmeldung abgebrochen",
                "Im Browser kam keine Anmeldung an. Du kannst es jederzeit erneut versuchen.",
            ),
            AuthError::Denied => (
                "Anmeldung abgelehnt",
                "Astra Client braucht die Xbox-Live-Berechtigung, um dein Minecraft-Profil zu laden.",
            ),
            AuthError::Network(_) => (
                "Keine Verbindung",
                "Microsoft ist gerade nicht erreichbar. Prüfe deine Internetverbindung.",
            ),
            AuthError::NoXboxAccount => (
                "Kein Xbox-Profil",
                "Melde dich einmal auf xbox.com an, um ein Xbox-Profil anzulegen, und versuche es dann erneut.",
            ),
            AuthError::Child => (
                "Kinderkonto",
                "Ein erwachsenes Familienmitglied muss dein Konto zu einer Microsoft-Familie hinzufügen.",
            ),
            AuthError::Region => (
                "Xbox Live nicht verfügbar",
                "Für dieses Konto ist Xbox Live in deinem Land nicht verfügbar oder eine Altersbestätigung fehlt.",
            ),
            AuthError::AppNotApproved => (
                "Freigabe ausstehend",
                "Mojang hat Astra Client noch nicht für die Minecraft-Anmeldung freigegeben. Versuche es später erneut.",
            ),
            AuthError::NoGame => (
                "Minecraft nicht gefunden",
                "Dieses Konto besitzt Minecraft: Java Edition nicht. Melde dich mit dem Konto an, das das Spiel gekauft hat.",
            ),
            AuthError::Expired => ("Sitzung abgelaufen", "Bitte melde dich erneut an."),
            AuthError::Failed(_) => (
                "Anmeldung fehlgeschlagen",
                "Etwas ist schiefgelaufen. Details stehen im Protokoll.",
            ),
        };
        self.show_toast(Icon::TriangleAlert, color::WARN, title, body)
    }

    fn turn_to(&mut self, to: f32, duration: Duration) {
        let now = Instant::now();
        self.now = now;
        let from = self.turn.value(now);
        let duration = if self.animations {
            duration
        } else {
            Duration::ZERO
        };
        self.turn = Turn {
            from,
            to,
            start: now,
            duration,
        };
    }

    fn shortcut(&mut self, shortcut: Shortcut) -> Task<Message> {
        match shortcut {
            Shortcut::Go(route) => self.update(Message::Navigate(route)),
            Shortcut::Next => self.update(Message::Navigate(shortcuts::step(self.route, true))),
            Shortcut::Previous => {
                self.update(Message::Navigate(shortcuts::step(self.route, false)))
            }
            Shortcut::Turn(direction) => {
                if self.route == Route::Start && matches!(self.skin, SkinState::Ready(_)) {
                    self.turn_to(self.turn.to + direction * TURN_STEP, motion::SLOW);
                }
                Task::none()
            }
            Shortcut::Escape => {
                if self.menu_open {
                    self.menu_open = false;
                } else if self.news_link.is_some() {
                    self.news_link = None;
                } else if self.news_open.is_some() {
                    self.news_open = None;
                } else if (self.route == Route::Mods && self.mods.escape())
                    || (self.route == Route::Skins && self.skins.escape())
                    || (self.route == Route::Clips && self.clips.escape())
                {
                    // A page-level overlay was closed.
                } else if self.instances.has_overlay()
                    || (self.route == Route::Profile && self.instances.open.is_some())
                {
                    return self.update(Message::Instances(instances::Message::Escape));
                } else {
                    self.toast = None;
                }
                Task::none()
            }
        }
    }

    fn fetch_news(&self) -> Task<Message> {
        let cache = self.paths.cache_dir();
        Task::perform(
            async move { astra_core::news::fetch(&cache).await },
            Message::NewsLoaded,
        )
    }

    fn load_news_images(&self, items: &[crate::model::NewsItem]) -> Task<Message> {
        Task::batch(items.iter().filter_map(|n| {
            let rel = n.image.clone()?;
            if self.news_images.contains_key(&n.id) {
                return None;
            }
            let (id, cache) = (n.id.clone(), self.paths.cache_dir());
            Some(Task::perform(
                async move { astra_core::news::image(&rel, &cache).await },
                move |bytes| Message::NewsImage(id.clone(), bytes),
            ))
        }))
    }

    fn show_toast(
        &mut self,
        icon: Icon,
        tint: Color,
        title: &'static str,
        body: impl Into<String>,
    ) -> Task<Message> {
        self.next_toast_id += 1;
        let id = self.next_toast_id;
        self.toast = Some(Toast {
            id,
            icon,
            tint,
            title,
            body: body.into(),
            shown: Instant::now(),
        });
        // The timer must be created inside the executor, not here on the UI thread.
        Task::perform(
            async { tokio::time::sleep(motion::TOAST).await },
            move |_| Message::DismissToast(id),
        )
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(route) => {
                self.menu_open = false;
                let mut tasks_on_enter = Task::none();
                // Clicking "Profile" again leads back from an instance to the overview.
                if route == Route::Profile && self.route == Route::Profile {
                    self.instances.open = None;
                }
                if route != self.route {
                    self.route = route;
                    if self.live {
                        tasks_on_enter = match route {
                            Route::Mods => self.mods.enter().map(Message::Mods),
                            Route::Skins => self.skins.enter().map(Message::Skins),
                            Route::Capes => self
                                .capes
                                .enter(self.profile.as_ref().map(|p| p.id.as_str()))
                                .map(Message::Capes),
                            Route::Clips => self.clips.enter().map(Message::Clips),
                            _ => Task::none(),
                        };
                    }
                    let now = Instant::now();
                    self.now = now;
                    self.page_enter = Animation::new(false)
                        .duration(if self.animations {
                            motion::SLOW
                        } else {
                            std::time::Duration::ZERO
                        })
                        .easing(Easing::EaseOutCubic)
                        .go(true, now);
                }
                return tasks_on_enter;
            }
            Message::NewsRefresh => {
                if !matches!(self.model.news, News::Items(_)) {
                    self.model.news = News::Loading;
                }
                return self.fetch_news();
            }
            Message::NewsLoaded(Ok(Some(items))) => {
                let images = self.load_news_images(&items);
                self.model.news = if items.is_empty() {
                    News::Empty
                } else {
                    News::Items(items)
                };
                return images;
            }
            // Unchanged since the cached copy.
            Message::NewsLoaded(Ok(None)) => {
                if self.model.news == News::Loading {
                    self.model.news = News::Empty;
                }
            }
            Message::NewsLoaded(Err(e)) => {
                tracing::warn!("news unavailable: {e}");
                // Offline with a cache: keep showing it, no error.
                if self.model.news == News::Loading {
                    self.model.news = News::Failed;
                }
            }
            Message::NewsImage(id, Some(bytes)) => {
                self.news_images
                    .insert(id, image::Handle::from_bytes(bytes));
            }
            Message::NewsImage(..) => {}
            Message::NewsOpen(id) => {
                if let News::Items(items) = &self.model.news
                    && let Some(n) = items.iter().find(|n| n.id == id)
                {
                    let body = iced::widget::markdown::parse(&n.body).collect();
                    self.news_open = Some((id, body));
                }
            }
            Message::NewsClose => self.news_open = None,
            Message::NewsLink(url) => {
                // Only web links; anything else (file:, custom schemes) is never offered.
                if url.starts_with("https://") || url.starts_with("http://") {
                    self.news_link = Some(url);
                }
            }
            Message::NewsLinkCancel => self.news_link = None,
            Message::NewsLinkOpen => {
                if let Some(url) = self.news_link.take()
                    && let Err(e) = platform::open_url(&url)
                {
                    tracing::warn!("could not open link: {e}");
                }
            }
            Message::Mods(m) => {
                let instances = match &self.model.instances {
                    Instances::Ready(list) => list.clone(),
                    Instances::Loading => Vec::new(),
                };
                let (task, outcome) = self.mods.update(m, &instances);
                let task = task.map(Message::Mods);
                return match outcome {
                    crate::mods::Outcome::None => task,
                    crate::mods::Outcome::Changed => Task::batch([
                        task,
                        instances::State::reload(&self.paths).map(Message::Instances),
                    ]),
                    crate::mods::Outcome::Navigate(route) => {
                        Task::batch([task, self.update(Message::Navigate(route))])
                    }
                };
            }
            Message::Clips(m) => {
                let (task, outcome) = self.clips.update(m);
                let task = task.map(Message::Clips);
                return match outcome {
                    crate::clips::Outcome::None => task,
                    crate::clips::Outcome::Settings(settings) => {
                        self.config.clips = settings;
                        Task::batch([task, self.save_config()])
                    }
                    crate::clips::Outcome::Notice(title, body) => {
                        Task::batch([task, self.show_toast(Icon::Check, color::OK, title, body)])
                    }
                };
            }
            Message::Capes(m) => {
                let uuid = self.profile.as_ref().map(|p| p.id.clone());
                let (task, outcome) = self.capes.update(m, uuid.as_deref());
                let task = task.map(Message::Capes);
                return match outcome {
                    crate::capes::Outcome::None => task,
                    crate::capes::Outcome::SessionExpired => {
                        if let Account::SignedIn { name } = &self.model.account {
                            self.model.account = Account::Expired { name: name.clone() };
                        }
                        task
                    }
                    crate::capes::Outcome::Notice(title, body) => {
                        Task::batch([task, self.show_toast(Icon::Check, color::OK, title, body)])
                    }
                    crate::capes::Outcome::Foreign(on) => {
                        self.config.foreign_capes = on;
                        Task::batch([task, self.save_config()])
                    }
                    crate::capes::Outcome::Favorites(list) => {
                        self.config.favorite_capes = list;
                        Task::batch([task, self.save_config()])
                    }
                    crate::capes::Outcome::Presence(on) => {
                        self.config.hide_presence = !on;
                        Task::batch([task, self.save_config()])
                    }
                };
            }
            Message::Skins(m) => {
                let account = match &self.skin {
                    SkinState::Ready(s) if self.profile.is_some() => Some(Arc::clone(s)),
                    _ => None,
                };
                let signed_in = matches!(self.model.account, Account::SignedIn { .. });
                let (task, outcome) = self.skins.update(m, account.as_deref(), signed_in);
                let task = task.map(Message::Skins);
                return match outcome {
                    crate::skins::Outcome::None => task,
                    crate::skins::Outcome::ProfileChanged(profile) => {
                        let reload = self.signed_in(&profile);
                        let toast = self.show_toast(
                            Icon::Check,
                            color::OK,
                            "Skin aktiviert",
                            "Dein neuer Skin ist auf deinem Minecraft-Konto gesetzt.",
                        );
                        Task::batch([task, reload, toast])
                    }
                    crate::skins::Outcome::SessionExpired => {
                        if let Account::SignedIn { name } = &self.model.account {
                            self.model.account = Account::Expired { name: name.clone() };
                        }
                        task
                    }
                    crate::skins::Outcome::Notice(title, body) => {
                        Task::batch([task, self.show_toast(Icon::Check, color::OK, title, body)])
                    }
                };
            }
            Message::Instances(m) => {
                let mut effects = Vec::new();
                let mut tasks = vec![
                    self.instances
                        .update(m, &mut self.model, &self.paths, &mut effects)
                        .map(Message::Instances),
                ];
                for effect in effects {
                    match effect {
                        Effect::Toast(title, body) => {
                            tasks.push(self.show_toast(
                                Icon::TriangleAlert,
                                color::WARN,
                                title,
                                body,
                            ));
                        }
                        Effect::Notice(title, body) => {
                            tasks.push(self.show_toast(Icon::Check, color::OK, title, body));
                        }
                        Effect::Select(id) => self.config.last_instance = Some(id),
                        Effect::SignIn => tasks.push(self.update(Message::SignIn)),
                        Effect::SessionExpired => {
                            if let Account::SignedIn { name } = &self.model.account {
                                self.model.account = Account::Expired { name: name.clone() };
                            }
                        }
                    }
                }
                return Task::batch(tasks);
            }
            Message::ToggleAccountMenu => self.menu_open = !self.menu_open,
            Message::CloseMenu => self.menu_open = false,
            Message::Unavailable(what) => {
                self.menu_open = false;
                return self.show_toast(
                    Icon::CircleAlert,
                    color::ACCENT,
                    "Noch nicht verfügbar",
                    what,
                );
            }
            Message::DismissToast(id) => {
                if self.toast.as_ref().is_some_and(|t| t.id == id) {
                    self.toast = None;
                }
            }
            Message::Frame(now) => self.now = now,
            Message::WindowReady(raw_id) => {
                platform::style_title_bar(raw_id, color::SURFACE_SIDEBAR, color::TEXT_SECONDARY)
            }
            Message::WindowResized(size) => {
                self.config.window.width = size.width;
                self.config.window.height = size.height;
            }
            // Save settings off the UI thread, then exit. Exit even if saving failed.
            Message::CloseRequested => {
                tracing::info!("close requested, saving config");
                let (config, path) = (self.config.clone(), self.paths.config_file());
                return Task::perform(
                    async move { config.save(&path).map_err(|e| e.to_string()) },
                    Message::ConfigSaved,
                );
            }
            Message::ConfigSaved(result) => {
                if let Err(e) = result {
                    tracing::warn!("could not save config: {e}");
                }
                tracing::info!("exiting");
                return iced::exit();
            }
            Message::SkinLoaded(Ok(skin)) => {
                self.avatar = view::topbar::avatar(&skin);
                self.skin = SkinState::Ready(skin);
                // Start resting at the intro angle, then sweep to the front.
                self.turn = Turn {
                    to: INTRO_TURN,
                    ..Turn::at_rest(Instant::now())
                };
                self.turn_to(0.0, INTRO);
            }
            Message::SkinLoaded(Err(e)) => {
                tracing::warn!("skin unavailable: {e}");
                self.skin = SkinState::Unavailable;
            }
            Message::Key(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                if let Some(s) = shortcuts::shortcut(&key, modifiers) {
                    return self.shortcut(s);
                }
            }
            Message::Key(_) => {}
            Message::SignIn => {
                self.menu_open = false;
                if !self.live {
                    return self.update(Message::Unavailable(
                        "In der Design-Vorschau ist die Anmeldung aus.",
                    ));
                }
                if let Some(running) = self.sign_in.take() {
                    running.abort();
                }
                self.model.account = Account::SigningIn;
                let root = self.paths.root.clone();
                let (task, handle) = Task::perform(
                    async move { auth::sign_in(&root).await },
                    Message::SignInDone,
                )
                .abortable();
                self.sign_in = Some(handle);
                return task;
            }
            Message::CancelSignIn => {
                if let Some(running) = self.sign_in.take() {
                    running.abort();
                }
                if self.model.account == Account::SigningIn {
                    self.model.account = Account::SignedOut;
                }
            }
            Message::SignInDone(result) => {
                self.sign_in = None;
                match result {
                    Ok(session) => return self.signed_in(&session.profile),
                    Err(e) => {
                        tracing::warn!("sign-in failed: {e:?}");
                        self.model.account = Account::SignedOut;
                        return self.auth_error(&e);
                    }
                }
            }
            Message::Restored(Restored::NotSignedIn) => {
                self.model.account = Account::SignedOut;
                return self.load_skin(None);
            }
            Message::Restored(Restored::Session(session)) => {
                return self.signed_in(&session.profile);
            }
            Message::Restored(Restored::Failed(profile, e)) => {
                tracing::warn!("silent sign-in failed: {e:?}");
                self.profile = Some(profile.clone());
                let skin = self.load_skin(Some(&profile));
                let name = profile.name;
                // Offline: still the same player. Otherwise the session card asks to sign in again.
                self.model.account = if matches!(e, AuthError::Network(_)) {
                    Account::SignedIn { name }
                } else {
                    Account::Expired { name }
                };
                let toast = if e == AuthError::Expired {
                    Task::none()
                } else {
                    self.auth_error(&e)
                };
                return Task::batch([skin, toast]);
            }
            Message::SignOut => {
                self.menu_open = false;
                if !self.live {
                    return Task::none();
                }
                self.model.account = Account::SignedOut;
                let root = self.paths.root.clone();
                return Task::batch([
                    Task::perform(
                        async move { auth::sign_out(&root).map_err(|e| e.to_string()) },
                        Message::SignedOut,
                    ),
                    self.load_skin(None),
                ]);
            }
            Message::SignedOut(result) => {
                if let Err(e) = result {
                    tracing::warn!("could not delete saved sign-in: {e}");
                }
            }
        }
        Task::none()
    }

    fn is_loading(&self) -> bool {
        self.model.account == Account::Loading
            || self.model.instances == Instances::Loading
            || self.model.news == News::Loading
    }

    fn toast_entering(&self) -> bool {
        self.toast
            .as_ref()
            .is_some_and(|t| self.now.duration_since(t.shown) < motion::SLOW)
    }

    /// Saves the launcher settings in the background (a failure is only logged).
    fn save_config(&self) -> Task<Message> {
        let (config, path) = (self.config.clone(), self.paths.config_file());
        Task::future(async move {
            if let Err(e) = config.save(&path) {
                tracing::warn!("could not save config: {e}");
            }
        })
        .discard()
    }

    /// Frames are only requested while something moves, so an idle window costs 0 % CPU.
    fn is_animating(&self) -> bool {
        self.animations
            && (self.page_enter.is_animating(self.now)
                || self.is_loading()
                || self.toast_entering()
                || self.turn.moving(self.now))
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            window::resize_events().map(|(_, size)| Message::WindowResized(size)),
            window::close_requests().map(|_| Message::CloseRequested),
            keyboard::listen().map(Message::Key),
        ];
        if self.live && self.route == Route::Clips {
            subs.push(self.clips.subscription().map(Message::Clips));
        }
        if self.is_animating() {
            subs.push(window::frames().map(Message::Frame));
        } else if self.animations && self.route == Route::Capes && self.capes.animating() {
            // Animated capes change every 100 ms: a slow tick instead of every display frame.
            subs.push(iced::time::every(Duration::from_millis(100)).map(Message::Frame));
        }
        Subscription::batch(subs)
    }

    pub fn theme(&self) -> Theme {
        theme::iced_theme()
    }

    /// Skeleton brightness, 0..=1, breathing with the motion pulse.
    fn pulse(&self) -> f32 {
        if !self.animations {
            return 0.0;
        }
        let t = self.now.duration_since(self.started).as_secs_f32() / motion::PULSE.as_secs_f32();
        0.8 * (0.5 - 0.5 * (t * std::f32::consts::TAU).cos())
    }

    pub fn view(&self) -> Element<'_, Message> {
        let enter = self.page_enter.interpolate(0.0, 1.0, self.now);
        let pulse = self.pulse();

        // One page per route; each page is built in exactly one place.
        let page = match self.route {
            Route::Start => container(view::start::view(
                &self.model,
                &self.skin,
                self.turn.value(self.now),
                pulse,
                &self.instances,
            ))
            .center(Fill),
            // A content page: reads top-down instead of being centred.
            Route::Profile => container(
                self.instances
                    .page(&self.model, pulse)
                    .map(Message::Instances),
            )
            .width(Fill)
            .height(Fill),
            Route::Mods => container(self.mods.view(pulse).map(Message::Mods))
                .width(Fill)
                .height(Fill),
            Route::Skins => container(self.skins.view(&self.skin, pulse).map(Message::Skins))
                .width(Fill)
                .height(Fill),
            Route::Capes => container(
                self.capes
                    .view(
                        &self.skin,
                        self.profile.as_ref().map(|p| p.id.as_str()),
                        pulse,
                        self.animations
                            .then(|| self.now.duration_since(self.started)),
                    )
                    .map(Message::Capes),
            )
            .width(Fill)
            .height(Fill),
            Route::Clips => container(self.clips.view(pulse).map(Message::Clips))
                .width(Fill)
                .height(Fill),
            other => container(view::coming_soon(other)).center(Fill),
        };
        let page = float(page).translate(move |_, _| Vector::new(0.0, 6.0 * (1.0 - enter)));

        let mut content = row![page].height(Fill);
        if self.route.shows_news() {
            content = content.push(
                container(view::news::view(&self.model.news, &self.news_images, pulse)).padding(
                    iced::Padding {
                        right: space::LG,
                        bottom: space::LG,
                        ..Default::default()
                    },
                ),
            );
        }

        let stage = stack![
            image(self.stage_background.clone())
                .width(Fill)
                .height(Fill)
                .content_fit(iced::ContentFit::Cover),
            column![
                view::topbar::view(&self.model, &self.avatar, pulse),
                content
            ],
        ];

        let base = row![
            view::sidebar::view(self.route, enter),
            rule::vertical(1).style(theme::hairline),
            stage
        ];

        let mut layers = stack![base];
        if self.menu_open {
            layers = layers
                .push(
                    mouse_area(Space::new().width(Fill).height(Fill)).on_press(Message::CloseMenu),
                )
                .push(
                    container(view::topbar::account_menu())
                        .align_right(Fill)
                        .padding(iced::Padding {
                            top: layout::TOPBAR_HEIGHT - 6.0,
                            right: space::XXL,
                            ..Default::default()
                        }),
                );
        }
        if let Some(overlay) = self.instances.overlay(&self.model) {
            layers = layers.push(overlay.map(Message::Instances));
        }
        if self.route == Route::Mods
            && let Some(overlay) = self.mods.overlay()
        {
            layers = layers.push(overlay.map(Message::Mods));
        }
        if self.route == Route::Clips
            && let Some(overlay) = self.clips.overlay()
        {
            layers = layers.push(overlay.map(Message::Clips));
        }
        if let (Some((id, body)), News::Items(items)) = (&self.news_open, &self.model.news)
            && let Some(n) = items.iter().find(|n| &n.id == id)
        {
            layers = layers.push(instances::ui::modal(
                view::news::detail(n, self.news_images.get(id), body),
                640.0,
            ));
        }
        if let Some(url) = &self.news_link {
            layers = layers.push(instances::ui::modal(view::news::confirm_link(url), 460.0));
        }
        if let Some(t) = &self.toast {
            let shown = (self.now.duration_since(t.shown).as_secs_f32()
                / motion::SLOW.as_secs_f32())
            .min(1.0);
            let offset = if self.animations {
                8.0 * (1.0 - shown).powi(3)
            } else {
                0.0
            };
            let card = container(
                row![
                    icon(t.icon, size::ICON, t.tint),
                    column![
                        text(t.title).size(size::SMALL).font(theme::FONT_SEMIBOLD),
                        text(t.body.as_str())
                            .size(size::SMALL)
                            .color(color::TEXT_SECONDARY),
                    ]
                    .spacing(2),
                ]
                .spacing(space::MD),
            )
            .width(320)
            .padding([space::MD, 14.0])
            .style(theme::floating);
            layers = layers.push(
                container(float(card).translate(move |_, _| Vector::new(0.0, offset)))
                    .align_right(Fill)
                    .align_bottom(Fill)
                    .padding(space::X3),
            );
        }
        layers.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(model: Model) -> App {
        let paths = Paths {
            root: std::env::temp_dir().join("astra-app-tests"),
        };
        App::new(Config::default(), paths, model, Route::default(), false).0
    }

    #[test]
    fn starts_on_start_and_navigates_to_every_route() {
        let mut app = app(Model::default());
        assert_eq!(app.route, Route::Start);
        for route in Route::MAIN.into_iter().chain([Route::Settings]) {
            let _ = app.update(Message::Navigate(route));
            assert_eq!(app.route, route);
        }
    }

    /// Page ownership guard: instance management only on Profile, news only via Start.
    #[test]
    fn each_feature_has_exactly_one_home() {
        let start = include_str!("view/start.rs");
        let topbar = include_str!("view/topbar.rs");
        let profile = include_str!("instances/list.rs");
        // Production part only; this test itself mentions the searched strings.
        let app = include_str!("app.rs").split("#[cfg(test)]").next().unwrap();
        for (name, src) in [("start.rs", start), ("topbar.rs", topbar)] {
            assert!(
                !src.contains("Instanz erstellen"),
                "{name} offers instance creation"
            );
            assert!(!src.contains("NewInstance"), "{name} manages instances");
            assert!(!src.contains("news::"), "{name} renders news");
        }
        assert_eq!(profile.matches("Neue Instanz erstellen").count(), 1);
        assert!(!profile.contains("news::"), "list.rs renders news");
        // Only the overview opens the creation dialog.
        let create_triggers =
            ["view/start.rs", "view/topbar.rs", "instances/detail.rs"].map(|f| match f {
                "view/start.rs" => start,
                "view/topbar.rs" => topbar,
                _ => include_str!("instances/detail.rs"),
            });
        assert!(create_triggers.iter().all(|s| !s.contains("NewInstance")));
        // Only App mounts the news column, guarded by Route::shows_news.
        assert_eq!(app.matches("view::news::view(").count(), 1);
    }

    #[test]
    fn start_without_instance_points_to_profile_instead_of_creating() {
        let mut app = app(Model::preview("signed").unwrap());
        app.model.instances = Instances::Ready(vec![]);
        let _ = app.update(Message::Navigate(Route::Profile));
        assert_eq!(app.route, Route::Profile);
    }

    #[test]
    fn resize_is_remembered_for_saving() {
        let mut app = app(Model::default());
        let _ = app.update(Message::WindowResized(Size::new(1500.0, 900.0)));
        assert_eq!(
            (app.config.window.width, app.config.window.height),
            (1500.0, 900.0)
        );
    }

    #[test]
    fn idle_window_requests_no_frames() {
        let mut app = app(Model::default());
        app.animations = true;
        app.now = Instant::now() + std::time::Duration::from_secs(5);
        assert!(!app.is_animating(), "an idle, loaded app must not animate");
    }

    #[test]
    fn loading_state_animates_only_when_animations_are_on() {
        let mut app = app(Model::preview("loading").unwrap());
        app.animations = true;
        assert!(app.is_animating());
        app.animations = false;
        assert!(!app.is_animating());
    }

    #[test]
    fn unavailable_shows_a_toast_and_old_dismissals_do_not_hide_new_toasts() {
        let mut app = app(Model::default());
        let _ = app.update(Message::Unavailable("x"));
        let _ = app.update(Message::Unavailable("y"));
        let _ = app.update(Message::DismissToast(1));
        assert_eq!(app.toast.as_ref().map(|t| t.body.as_str()), Some("y"));
        let _ = app.update(Message::DismissToast(2));
        assert!(app.toast.is_none());
    }

    fn profile() -> Profile {
        Profile {
            id: "abc".into(),
            name: "Tester".into(),
            skin_url: None,
            slim: false,
        }
    }

    #[test]
    fn failed_silent_sign_in_keeps_the_player_when_offline_only() {
        let mut app = app(Model::default());
        let _ = app.update(Message::Restored(Restored::Failed(
            profile(),
            AuthError::Network("offline".into()),
        )));
        assert_eq!(
            app.model.account,
            Account::SignedIn {
                name: "Tester".into()
            }
        );
        let _ = app.update(Message::Restored(Restored::Failed(
            profile(),
            AuthError::Expired,
        )));
        assert_eq!(
            app.model.account,
            Account::Expired {
                name: "Tester".into()
            }
        );
        assert!(app.toast.is_none() || app.toast.as_ref().unwrap().title == "Keine Verbindung");
    }

    #[test]
    fn sign_in_errors_explain_themselves_and_cancel_returns_to_signed_out() {
        let mut app = app(Model::default());
        app.model.account = Account::SigningIn;
        let _ = app.update(Message::CancelSignIn);
        assert_eq!(app.model.account, Account::SignedOut);
        let _ = app.update(Message::SignInDone(Err(AuthError::AppNotApproved)));
        assert_eq!(app.model.account, Account::SignedOut);
        assert_eq!(
            app.toast.as_ref().map(|t| t.title),
            Some("Freigabe ausstehend")
        );
    }

    #[test]
    fn news_offline_keeps_the_cache_and_only_web_links_are_offered() {
        let mut app = app(Model::preview("signed").unwrap());
        let _ = app.update(Message::NewsLoaded(Err("offline".into())));
        assert!(matches!(app.model.news, News::Items(_)), "cached news stay");

        app.model.news = News::Loading;
        let _ = app.update(Message::NewsLoaded(Err("offline".into())));
        assert_eq!(
            app.model.news,
            News::Failed,
            "no cache: error state with retry"
        );

        let _ = app.update(Message::NewsLoaded(Ok(Some(vec![]))));
        assert_eq!(app.model.news, News::Empty);

        let _ = app.update(Message::NewsLink(
            "file:///C:/Windows/system32/calc.exe".into(),
        ));
        assert!(app.news_link.is_none());
        let _ = app.update(Message::NewsLink("https://modrinth.com".into()));
        assert_eq!(app.news_link.as_deref(), Some("https://modrinth.com"));
        let _ = app.update(Message::NewsLinkCancel);
        assert!(app.news_link.is_none());
    }

    #[test]
    fn opening_a_post_parses_its_markdown() {
        let mut app = app(Model::preview("signed").unwrap());
        let News::Items(items) = &app.model.news else {
            panic!()
        };
        let id = items[0].id.clone();
        let _ = app.update(Message::NewsOpen(id.clone()));
        assert!(
            app.news_open
                .as_ref()
                .is_some_and(|(open, body)| *open == id && !body.is_empty())
        );
        let _ = app.update(Message::NewsClose);
        assert!(app.news_open.is_none());
    }

    #[test]
    fn account_menu_closes_on_navigation() {
        let mut app = app(Model::preview("signed").unwrap());
        let _ = app.update(Message::ToggleAccountMenu);
        assert!(app.menu_open);
        let _ = app.update(Message::Navigate(Route::Skins));
        assert!(!app.menu_open);
    }
}
