//! Building blocks shared by the instance screens: modal frame, dialog header, form fields,
//! segmented control, thumbnail, play button and the inline launch error.

use iced::widget::{Space, button, column, container, opaque, row, text, tooltip};
use iced::{Center, Color, Element, Fill, Length};

use astra_core::modrinth::Plan;

use super::{Job, LaunchError, stage_label};
use crate::icon::{Icon, icon};
use crate::theme::{self, color, layout, size, space};
use crate::widget;

/// Centred dialog over a dimmed app. Clicks on the dim area do nothing (no accidental loss of
/// input); Esc and the close button dismiss.
pub fn modal<'a, M: 'a>(content: Element<'a, M>, width: f32) -> Element<'a, M> {
    opaque(
        container(
            container(content)
                .max_width(width)
                .width(Fill)
                .style(theme::dialog),
        )
        .center(Fill)
        .padding(space::X3)
        .style(theme::scrim),
    )
}

pub fn header<'a, M: Clone + 'a>(
    title: &'a str,
    subtitle: Option<String>,
    back: Option<M>,
    close: M,
) -> Element<'a, M> {
    let mut left = row![].spacing(space::SM).align_y(Center);
    if let Some(back) = back {
        left = left.push(icon_button(Icon::ArrowLeft, "Zurück", back));
    }
    let mut titles = column![text(title).size(size::SECTION).font(theme::FONT_SEMIBOLD)].spacing(2);
    if let Some(s) = subtitle {
        titles = titles.push(text(s).size(size::SMALL).color(color::TEXT_SECONDARY));
    }
    row![
        left.push(titles),
        Space::new().width(Fill),
        icon_button(Icon::X, "Schließen (Esc)", close)
    ]
    .align_y(Center)
    .into()
}

/// Icon-only control with a tooltip as its readable name.
pub fn icon_button<'a, M: Clone + 'a>(i: Icon, label: &'a str, on_press: M) -> Element<'a, M> {
    tooltip(
        button(container(icon(i, 18.0, color::TEXT_SECONDARY)).center(36))
            .padding(0)
            .style(theme::ghost)
            .on_press(on_press),
        container(text(label).size(size::CAPTION))
            .padding([4.0, space::SM])
            .style(theme::floating),
        tooltip::Position::Bottom,
    )
    .into()
}

/// Label above a control, with a hint or an error below it.
pub fn field<'a, M: 'a>(
    label: &'a str,
    control: impl Into<Element<'a, M>>,
    note: Option<(String, bool)>,
) -> Element<'a, M> {
    let mut col = column![
        text(label)
            .size(size::SMALL)
            .font(theme::FONT_MEDIUM)
            .color(color::TEXT_SECONDARY),
        control.into(),
    ]
    .spacing(6);
    if let Some((note, is_error)) = note {
        col = col.push(text(note).size(size::CAPTION).color(if is_error {
            color::ERROR
        } else {
            color::TEXT_MUTED
        }));
    }
    col.into()
}

/// Segmented control; `None` as message = disabled option.
pub fn segments<'a, M: Clone + 'a>(options: Vec<(String, bool, Option<M>)>) -> Element<'a, M> {
    container(
        row(options.into_iter().map(|(label, active, msg)| {
            button(container(text(label).size(size::SMALL).font(theme::FONT_MEDIUM)).center_x(Fill))
                .width(Fill)
                .padding([7.0, space::MD])
                .style(theme::segment(active))
                .on_press_maybe(msg)
                .into()
        }))
        .spacing(2),
    )
    .padding(3)
    .style(theme::glass_pill)
    .into()
}

pub fn thumb<'a, M: 'a>(id: &str, edge: f32) -> Element<'a, M> {
    let (a, b) = theme::instance_colors(id);
    container(Space::new())
        .width(edge)
        .height(edge)
        .style(theme::thumb(a, b))
        .into()
}

/// The play action for an instance, in every state (signed out, preparing, running).
pub fn play_button<'a, M: Clone + 'a>(
    job: Option<Job>,
    signed_in: bool,
    play: M,
    sign_in: M,
) -> Element<'a, M> {
    match job {
        Some(Job::Preparing(p)) => {
            let label = if p.total > 0 {
                format!("{} … {:.0} %", stage_label(p.stage), p.fraction() * 100.0)
            } else {
                format!("{} …", stage_label(p.stage))
            };
            busy(label)
        }
        Some(Job::Running) => busy("Läuft".into()),
        None if signed_in => widget::primary_button(Some(Icon::Play), "Spielen", Some(play)),
        None => widget::primary_button(Some(Icon::LogIn), "Anmelden, um zu spielen", Some(sign_in)),
    }
}

fn busy<'a, M: Clone + 'a>(label: String) -> Element<'a, M> {
    container(
        row![
            iced::widget::canvas(widget::Ring(0.25))
                .width(18)
                .height(18),
            text(label).size(size::TITLE).font(theme::FONT_SEMIBOLD)
        ]
        .spacing(space::MD)
        .align_y(Center),
    )
    .height(layout::PLAY_HEIGHT)
    .padding([0.0, 28.0])
    .center_y(layout::PLAY_HEIGHT)
    .style(theme::glass_pill)
    .into()
}

/// Inline error under the play button: cause, way out, optional log.
pub fn launch_error<'a, M: Clone + 'a>(
    error: &'a LaunchError,
    dismiss: M,
    open_log: Option<M>,
) -> Element<'a, M> {
    let mut actions = row![].spacing(space::SM);
    if let Some(open) = open_log {
        actions = actions.push(widget::secondary_button(
            Icon::FileText,
            "Protokoll öffnen",
            open,
        ));
    }
    container(
        row![
            icon(Icon::CircleAlert, size::ICON, color::ERROR),
            column![
                text(error.title)
                    .size(size::SMALL)
                    .font(theme::FONT_SEMIBOLD),
                text(error.body.as_str())
                    .size(size::SMALL)
                    .color(color::TEXT_SECONDARY),
                actions,
            ]
            .spacing(6)
            .width(Fill),
            icon_button(Icon::X, "Ausblenden", dismiss),
        ]
        .spacing(space::MD),
    )
    .padding([10.0, space::MD])
    .width(Length::Fill)
    .style(theme::inline_error)
    .into()
}

/// One metadata chip ("Fabric", "1.21.4").
pub fn meta_chip<'a, M: 'a>(label: String, tint: Color) -> Element<'a, M> {
    container(
        text(label)
            .size(size::CAPTION)
            .font(theme::FONT_MEDIUM)
            .color(tint),
    )
    .padding([3.0, space::SM])
    .style(theme::tag)
    .into()
}

/// Compact primary action for dialogs and headers. `None` = disabled.
pub fn action<'a, M: Clone + 'a>(
    leading: Icon,
    label: &'a str,
    on_press: Option<M>,
) -> Element<'a, M> {
    button(
        row![
            icon(leading, 16.0, Color::WHITE),
            text(label).size(size::SMALL).font(theme::FONT_SEMIBOLD)
        ]
        .spacing(space::SM)
        .align_y(Center),
    )
    .padding([10.0, space::LG])
    .style(theme::primary)
    .on_press_maybe(on_press)
    .into()
}

/// Outlined action next to a primary one.
pub fn secondary<'a, M: Clone + 'a>(
    leading: Option<Icon>,
    label: &'a str,
    on_press: Option<M>,
) -> Element<'a, M> {
    let mut content = row![].spacing(space::SM).align_y(Center);
    if let Some(i) = leading {
        content = content.push(icon(i, 16.0, color::TEXT));
    }
    button(content.push(text(label).size(size::SMALL).font(theme::FONT_MEDIUM)))
        .padding([10.0, space::LG])
        .style(theme::secondary)
        .on_press_maybe(on_press)
        .into()
}

/// What an installation will do (files, dependencies already there, conflicts) with the
/// choice to replace conflicting files. Shared by the instance browser and the Mods page.
pub fn plan_review<'a, M: Clone + 'a>(
    plan: &'a Plan,
    cancel: M,
    confirm: impl Fn(bool) -> M,
) -> Element<'a, M> {
    let line = |i: Icon, tint, name: &'a str, tag: &'a str| {
        row![
            icon(i, 16.0, tint),
            text(name).size(size::SMALL),
            Space::new().width(Fill),
            widget::tag(tag),
        ]
        .spacing(space::SM)
        .align_y(Center)
    };
    let mut list = column![].spacing(space::SM);
    for f in &plan.files {
        list = list.push(if f.dependency {
            line(
                Icon::Package,
                color::TEXT_SECONDARY,
                f.file.filename.as_str(),
                "Wird mitinstalliert",
            )
        } else {
            line(
                Icon::Download,
                color::TEXT_SECONDARY,
                f.file.filename.as_str(),
                "Ausgewählt",
            )
        });
    }
    for name in &plan.satisfied {
        list = list.push(line(
            Icon::Check,
            color::OK,
            name.as_str(),
            "Bereits installiert",
        ));
    }
    let mut col = column![
        text("Dafür werden diese Dateien installiert:")
            .size(size::BODY)
            .color(color::TEXT_SECONDARY),
        container(list).padding(space::MD).style(theme::card),
    ]
    .spacing(space::MD);
    for c in &plan.conflicts {
        col = col.push(
            container(
                row![
                    icon(Icon::TriangleAlert, 16.0, color::WARN),
                    column![
                        text(format!(
                            "{} passt nicht",
                            c.installed
                                .path
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default()
                        ))
                        .size(size::SMALL)
                        .font(theme::FONT_SEMIBOLD),
                        text(format!(
                            "{} Ersatz: {}",
                            c.reason, c.replacement.file.filename
                        ))
                        .size(size::SMALL)
                        .color(color::TEXT_SECONDARY),
                    ]
                    .spacing(2),
                ]
                .spacing(space::SM),
            )
            .padding(space::MD)
            .width(Fill)
            .style(theme::card),
        );
    }
    if !plan.missing.is_empty() {
        col = col.push(
            row![
                icon(Icon::TriangleAlert, 16.0, color::WARN),
                text(format!(
                    "{} benötigte Abhängigkeit(en) gibt es nicht für diese Version. Der Inhalt startet eventuell nicht.",
                    plan.missing.len()
                ))
                .size(size::SMALL)
                .color(color::TEXT_SECONDARY),
            ]
            .spacing(space::SM),
        );
    }
    let actions = if plan.conflicts.is_empty() {
        row![
            Space::new().width(Fill),
            secondary(None, "Abbrechen", Some(cancel.clone())),
            action(Icon::Download, "Installieren", Some(confirm(false))),
        ]
    } else {
        row![
            Space::new().width(Fill),
            secondary(None, "Abbrechen", Some(cancel.clone())),
            secondary(None, "Ohne Ersetzen", Some(confirm(false))),
            action(
                Icon::Download,
                "Ersetzen und installieren",
                Some(confirm(true))
            ),
        ]
    };
    col.push(actions.spacing(space::SM)).into()
}

/// Filter chip: on (check) or off (plus).
pub fn chip<'a, M: Clone + 'a>(label: String, active: bool, msg: M) -> Element<'a, M> {
    button(
        row![
            if active {
                icon(Icon::Check, 12.0, color::ACCENT)
            } else {
                icon(Icon::Plus, 12.0, color::TEXT_MUTED)
            },
            text(label).size(size::CAPTION).font(theme::FONT_MEDIUM)
        ]
        .spacing(4)
        .align_y(Center),
    )
    .padding([4.0, 10.0])
    .style(theme::segment(active))
    .on_press(msg)
    .into()
}

pub fn status<'a, M: 'a>(label: impl Into<String>) -> Element<'a, M> {
    text(label.into())
        .size(size::SMALL)
        .color(color::TEXT_SECONDARY)
        .into()
}

pub fn skeleton_hit<'a, M: 'a>() -> Element<'a, M> {
    container(
        row![
            widget::skeleton(48, 48, 10.0, 0.3),
            column![
                widget::skeleton(180, 14, 6.0, 0.3),
                widget::skeleton(320, 10, 6.0, 0.3)
            ]
            .spacing(space::SM)
        ]
        .spacing(space::MD)
        .align_y(Center),
    )
    .padding(space::MD)
    .width(Fill)
    .style(theme::card)
    .into()
}
