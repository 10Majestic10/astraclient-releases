//! "Zu welcher Instanz hinzufügen?": every instance with its state for one mod. Installed,
//! update available and incompatible instances are recognised before anything is offered;
//! choosing an instance plans the install (required dependencies, conflicts) and asks only
//! when there is something to decide.

use astra_core::instance::Instance;
use astra_core::instance::content::Kind;
use astra_core::modrinth::{self, Hit, Plan, Update};
use futures::SinkExt;
use iced::widget::{button, column, container, image, row, scrollable, text};
use iced::{Center, Element, Fill, Length, Task};

use crate::icon::{Icon, icon};
use crate::instances::ui;
use crate::theme::{self, color, size, space};

#[derive(Debug, Clone)]
pub enum Message {
    Checked(String, Status),
    Pick(String),
    Planned(String, Result<Plan, String>),
    /// `true`: replace installed dependencies that do not fit.
    Confirm(bool),
    CancelConfirm,
    Progress(String, f32),
    Done(String, Result<(), String>),
    Close,
    CreateInstance,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Checking,
    Available,
    Incompatible(String),
    Installed,
    Update(Box<Update>),
    Planning,
    Installing(f32),
    Failed(String),
}

struct Row {
    instance: Instance,
    status: Status,
}

pub struct Picker {
    hit: Hit,
    icon: Option<image::Handle>,
    rows: Vec<Row>,
    /// Instance id and the plan waiting for a decision.
    confirm: Option<(String, Plan)>,
}

impl Picker {
    pub fn open(
        hit: Hit,
        icon: Option<image::Handle>,
        instances: &[Instance],
    ) -> (Self, Task<Message>) {
        let rows: Vec<Row> = instances
            .iter()
            .map(|i| Row {
                instance: i.clone(),
                status: Status::Checking,
            })
            .collect();
        let checks = rows.iter().map(|r| {
            let (hit, inst) = (hit.clone(), r.instance.clone());
            let id = inst.id.clone();
            Task::perform(async move { check(&hit, &inst).await }, move |s| {
                Message::Checked(id.clone(), s)
            })
        });
        let task = Task::batch(checks.collect::<Vec<_>>());
        (
            Self {
                hit,
                icon,
                rows,
                confirm: None,
            },
            task,
        )
    }

    /// Esc leaves the confirmation first. `true` when it did.
    pub fn escape(&mut self) -> bool {
        self.confirm.take().is_some()
    }

    fn row_mut(&mut self, id: &str) -> Option<&mut Row> {
        self.rows.iter_mut().find(|r| r.instance.id == id)
    }

    fn set(&mut self, id: &str, status: Status) {
        if let Some(r) = self.row_mut(id) {
            r.status = status;
        }
    }

    fn busy(&self) -> bool {
        self.rows
            .iter()
            .any(|r| matches!(r.status, Status::Planning | Status::Installing(_)))
    }

    /// Returns `true` when files in an instance changed.
    pub fn update(&mut self, message: Message) -> (Task<Message>, bool) {
        match message {
            Message::Checked(id, status) => self.set(&id, status),
            Message::Pick(id) => {
                let Some(r) = self.rows.iter().find(|r| r.instance.id == id) else {
                    return (Task::none(), false);
                };
                let inst = r.instance.clone();
                match r.status.clone() {
                    Status::Update(update) => {
                        self.set(&id, Status::Installing(0.0));
                        return (
                            run(id, move |report| {
                                let (dir, cfg) = (inst.game_dir(), inst.config.clone());
                                async move { modrinth::apply_update(&update, &dir, &cfg, &report).await }
                            }),
                            false,
                        );
                    }
                    Status::Available | Status::Failed(_) => {
                        self.set(&id, Status::Planning);
                        let project = self.hit.project_id.clone();
                        return (
                            Task::perform(
                                async move {
                                    let dir = inst.game_dir();
                                    // What is installed right now: dependencies already there are
                                    // not asked for again.
                                    let installed = modrinth::installed(&dir, &[Kind::Mod]).await?;
                                    modrinth::plan(&project, Kind::Mod, &inst.config, &installed)
                                        .await
                                },
                                move |r| Message::Planned(id.clone(), r),
                            ),
                            false,
                        );
                    }
                    _ => {}
                }
            }
            Message::Planned(id, Ok(plan)) => {
                if plan.is_simple() {
                    return (self.install(id, plan, false), false);
                }
                self.set(&id, Status::Available);
                self.confirm = Some((id, plan));
            }
            Message::Planned(id, Err(e)) => self.set(&id, Status::Failed(e)),
            Message::Confirm(replace) => {
                if let Some((id, plan)) = self.confirm.take() {
                    return (self.install(id, plan, replace), false);
                }
            }
            Message::CancelConfirm => self.confirm = None,
            Message::Progress(id, f) => self.set(&id, Status::Installing(f)),
            Message::Done(id, Ok(())) => {
                self.set(&id, Status::Installed);
                return (Task::none(), true);
            }
            Message::Done(id, Err(e)) => self.set(&id, Status::Failed(e)),
            Message::Close | Message::CreateInstance => {}
        }
        (Task::none(), false)
    }

    fn install(&mut self, id: String, plan: Plan, replace: bool) -> Task<Message> {
        let Some(r) = self.rows.iter().find(|r| r.instance.id == id) else {
            return Task::none();
        };
        let dir = r.instance.game_dir();
        self.set(&id, Status::Installing(0.0));
        run(id, move |report| async move {
            modrinth::install(&plan, &dir, None, replace, &report).await
        })
    }

    pub fn view(&self) -> Element<'_, Message> {
        let header = ui::header(
            "Zu welcher Instanz hinzufügen?",
            Some(format!("{} · von {}", self.hit.title, self.hit.author)),
            None,
            Message::Close,
        );
        if let Some((id, plan)) = &self.confirm {
            let name = self
                .rows
                .iter()
                .find(|r| &r.instance.id == id)
                .map_or("", |r| r.instance.config.name.as_str());
            return container(
                column![
                    header,
                    text(format!("Installation in „{name}“"))
                        .size(size::BODY)
                        .font(theme::FONT_SEMIBOLD),
                    ui::plan_review(plan, Message::CancelConfirm, Message::Confirm),
                ]
                .spacing(space::LG),
            )
            .padding(space::XXL)
            .into();
        }

        let mod_head = row![
            match &self.icon {
                Some(h) => Element::from(image(h.clone()).width(40).height(40).border_radius(10.0)),
                None => container(icon(Icon::Package, 18.0, color::TEXT_MUTED))
                    .center(40)
                    .style(theme::icon_tile)
                    .into(),
            },
            text("Wähle die Instanz, in die die Mod installiert werden soll. Version, Modloader und Abhängigkeiten werden automatisch geprüft.")
                .size(size::SMALL)
                .color(color::TEXT_SECONDARY)
                .width(Fill),
        ]
        .spacing(space::MD)
        .align_y(Center);

        let body: Element<'_, Message> = if self.rows.is_empty() {
            column![
                crate::widget::state_card(
                    Icon::Package,
                    color::ACCENT,
                    "Noch keine Instanz",
                    "Mods werden in eine Instanz installiert. Erstelle zuerst eine Instanz mit Fabric, Quilt, Forge oder NeoForge.",
                    Some((Icon::Plus, "Instanz erstellen", Message::CreateInstance)),
                ),
            ]
            .into()
        } else {
            scrollable(column(self.rows.iter().map(|r| self.row(r))).spacing(space::SM))
                .height(Length::Shrink)
                .into()
        };

        container(column![header, mod_head, container(body).max_height(420.0)].spacing(space::LG))
            .padding(space::XXL)
            .into()
    }

    fn row<'a>(&'a self, r: &'a Row) -> Element<'a, Message> {
        let cfg = &r.instance.config;
        let busy = self.busy();
        let info = column![
            text(cfg.name.as_str())
                .size(size::BODY)
                .font(theme::FONT_MEDIUM),
            text(format!(
                "{} · Minecraft {}",
                cfg.loader.label(),
                cfg.minecraft
            ))
            .size(size::CAPTION)
            .color(color::TEXT_MUTED),
        ]
        .spacing(2)
        .width(Fill);

        let (trailing, selectable): (Element<'a, Message>, bool) = match &r.status {
            Status::Checking => (ui::status("Wird geprüft …"), false),
            Status::Planning => (ui::status("Abhängigkeiten werden geprüft …"), false),
            Status::Installing(f) => (
                ui::status(format!("Wird installiert … {:.0} %", f * 100.0)),
                false,
            ),
            Status::Installed => (
                row![
                    icon(Icon::Check, 16.0, color::OK),
                    text("Installiert").size(size::SMALL).color(color::OK)
                ]
                .spacing(6)
                .align_y(Center)
                .into(),
                false,
            ),
            Status::Incompatible(reason) => (
                column![
                    text("Nicht kompatibel")
                        .size(size::SMALL)
                        .font(theme::FONT_MEDIUM)
                        .color(color::TEXT_MUTED),
                    text(reason.as_str())
                        .size(size::CAPTION)
                        .color(color::TEXT_MUTED),
                ]
                .align_x(iced::alignment::Horizontal::Right)
                .spacing(2)
                .into(),
                false,
            ),
            Status::Update(u) => (
                row![
                    icon(Icon::Update, 16.0, color::ACCENT),
                    text(format!("Update auf {}", u.latest.version_number))
                        .size(size::SMALL)
                        .font(theme::FONT_MEDIUM)
                        .color(color::ACCENT)
                ]
                .spacing(6)
                .align_y(Center)
                .into(),
                !busy,
            ),
            Status::Failed(e) => (
                column![
                    text("Erneut versuchen")
                        .size(size::SMALL)
                        .font(theme::FONT_MEDIUM)
                        .color(color::TEXT),
                    text(e.as_str())
                        .size(size::CAPTION)
                        .color(color::ERROR)
                        .width(240),
                ]
                .align_x(iced::alignment::Horizontal::Right)
                .spacing(2)
                .into(),
                !busy,
            ),
            Status::Available => (
                row![
                    icon(Icon::Download, 16.0, color::TEXT_SECONDARY),
                    text("Installieren")
                        .size(size::SMALL)
                        .font(theme::FONT_MEDIUM)
                ]
                .spacing(6)
                .align_y(Center)
                .into(),
                !busy,
            ),
        };
        let content = row![ui::thumb(&r.instance.id, 40.0), info, trailing]
            .spacing(space::MD)
            .align_y(Center);
        let incompatible = matches!(r.status, Status::Incompatible(_));
        button(content)
            .padding([10.0, space::MD])
            .width(Fill)
            .style(move |t, s| {
                let mut style = theme::tile(false)(t, s);
                if incompatible {
                    style.background = Some(color::RAISED.scale_alpha(0.5).into());
                }
                style
            })
            .on_press_maybe(selectable.then(|| Message::Pick(r.instance.id.clone())))
            .into()
    }
}

/// The state of `hit` in one instance. Installed beats incompatible: a mod that is there is
/// shown as there, even if it was added by hand for another version.
async fn check(hit: &Hit, inst: &Instance) -> Status {
    let dir = inst.game_dir();
    if inst.config.loader != astra_core::instance::Loader::Vanilla {
        match modrinth::installed(&dir, &[Kind::Mod]).await {
            Ok(installed) if installed.contains_key(&hit.project_id) => {
                return match modrinth::updates(&dir, &inst.config).await {
                    Ok(updates) => updates
                        .into_iter()
                        .find(|u| u.installed.version.project_id == hit.project_id)
                        .map_or(Status::Installed, |u| Status::Update(Box::new(u))),
                    Err(_) => Status::Installed,
                };
            }
            Ok(_) => {}
            // Offline or Modrinth down: the plan step reports the real error.
            Err(e) => tracing::warn!("could not read installed mods: {e}"),
        }
    }
    match hit.incompatibility(&inst.config) {
        Some(reason) => Status::Incompatible(reason),
        None => Status::Available,
    }
}

/// Runs an install with progress messages for row `id`.
fn run<F, Fut>(id: String, job: F) -> Task<Message>
where
    F: FnOnce(Box<dyn Fn(u64, u64) + Send + Sync>) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Result<(), String>> + Send + 'static,
{
    Task::run(
        iced::stream::channel(
            16,
            async move |mut tx: futures::channel::mpsc::Sender<Message>| {
                let progress = tx.clone();
                let rid = id.clone();
                let report = Box::new(move |done: u64, total: u64| {
                    if total > 0 {
                        let _ = progress
                            .clone()
                            .try_send(Message::Progress(rid.clone(), done as f32 / total as f32));
                    }
                });
                let result = job(report).await;
                let _ = tx.send(Message::Done(id, result)).await;
            },
        ),
        std::convert::identity,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use astra_core::instance::{InstanceConfig, Loader};

    fn hit(loaders: &[&str], versions: &[&str]) -> Hit {
        Hit {
            project_id: "AANobbMI".into(),
            slug: "sodium".into(),
            title: "Sodium".into(),
            description: String::new(),
            author: "jellysquid3".into(),
            downloads: 0,
            icon_url: None,
            follows: 0,
            versions: versions.iter().map(|s| s.to_string()).collect(),
            categories: loaders.iter().map(|s| s.to_string()).collect(),
            date_modified: String::new(),
        }
    }

    fn cfg(loader: Loader, mc: &str) -> InstanceConfig {
        InstanceConfig {
            minecraft: mc.into(),
            loader,
            ..Default::default()
        }
    }

    #[test]
    fn compatibility_names_the_reason() {
        let h = hit(&["fabric", "optimization"], &["1.21.4", "1.21.11"]);
        assert_eq!(h.incompatibility(&cfg(Loader::Fabric, "1.21.11")), None);
        // Quilt runs Fabric mods.
        assert_eq!(h.incompatibility(&cfg(Loader::Quilt, "1.21.4")), None);
        assert_eq!(
            h.incompatibility(&cfg(Loader::NeoForge, "1.21.4"))
                .as_deref(),
            Some("Nicht für NeoForge verfügbar.")
        );
        assert_eq!(
            h.incompatibility(&cfg(Loader::Fabric, "1.20.1")).as_deref(),
            Some("Nicht für Minecraft 1.20.1 verfügbar.")
        );
        assert!(h.incompatibility(&cfg(Loader::Vanilla, "1.21.4")).is_some());
    }

    #[test]
    fn only_free_rows_can_be_picked_and_installed_rows_stay_installed() {
        let inst = Instance {
            id: "a".into(),
            dir: std::env::temp_dir().join("astra-picker-test"),
            config: cfg(Loader::Fabric, "1.21.4"),
            mods: 0,
        };
        let (mut p, _) = Picker::open(hit(&["fabric"], &["1.21.4"]), None, &[inst]);
        let _ = p.update(Message::Checked("a".into(), Status::Installed));
        // Picking an installed row does nothing (no second install).
        let _ = p.update(Message::Pick("a".into()));
        assert_eq!(p.rows[0].status, Status::Installed);
        let (_, changed) = p.update(Message::Done("a".into(), Ok(())));
        assert!(changed);
    }
}
