//! Profile overview: account area (in development) and the instance grid with the one place
//! in the client where instances are created.

use astra_core::instance::{Instance, Loader};
use iced::widget::{Space, button, column, container, row, scrollable, text};
use iced::{Center, Element, Fill};

use super::{Job, Message, State, ui};
use crate::icon::Icon;
use crate::model::{Instances, Model};
use crate::route::Route;
use crate::theme::{self, color, size, space};
use crate::widget;

const CONTENT_MAX_WIDTH: f32 = 980.0;
const COLUMNS: usize = 3;

pub fn view<'a>(model: &'a Model, state: &'a State, pulse: f32) -> Element<'a, Message> {
    let header = column![
        row![
            text(Route::Profile.label())
                .size(size::SECTION)
                .font(theme::FONT_SEMIBOLD),
            widget::tag("In Entwicklung"),
        ]
        .spacing(space::MD)
        .align_y(Center),
        text(Route::Profile.description())
            .size(size::BODY)
            .color(color::TEXT_SECONDARY),
    ]
    .spacing(space::SM);

    let count = match &model.instances {
        Instances::Loading => "Wird geladen …".to_string(),
        Instances::Ready(l) if l.is_empty() => "Noch keine".to_string(),
        Instances::Ready(l) if l.len() == 1 => "1 Instanz".to_string(),
        Instances::Ready(l) => format!("{} Instanzen", l.len()),
    };
    // The one primary action of Profile, and the only instance creation control in the client.
    let create = widget::primary_button(
        Some(Icon::Plus),
        "Neue Instanz erstellen",
        (model.instances != Instances::Loading).then_some(Message::NewInstance),
    );
    let head = row![
        column![
            text("Instanzen")
                .size(size::TITLE)
                .font(theme::FONT_SEMIBOLD),
            text(count).size(size::CAPTION).color(color::TEXT_SECONDARY),
        ]
        .spacing(2),
        Space::new().width(Fill),
        create,
    ]
    .align_y(Center);

    let body: Element<'a, Message> = match &model.instances {
        Instances::Loading => grid((0..3).map(|_| skeleton_card(pulse)).collect()),
        Instances::Ready(list) if list.is_empty() => widget::state_card(
            Icon::Package,
            color::ACCENT,
            "Noch keine Instanzen",
            "Erstelle eine eigene Instanz oder importiere ein Modpack, um Minecraft zu starten.",
            None,
        ),
        Instances::Ready(list) => grid(
            list.iter()
                .map(|i| {
                    card(
                        i,
                        state.job(&i.id),
                        model.selected_instance.as_deref() == Some(&i.id),
                    )
                })
                .collect(),
        ),
    };

    scrollable(
        container(
            column![header, column![head, body].spacing(space::XL)]
                .spacing(space::XXL)
                .max_width(CONTENT_MAX_WIDTH),
        )
        .center_x(Fill)
        .padding([space::X3, space::XXL]),
    )
    .height(Fill)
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

fn card(inst: &Instance, job: Option<Job>, selected: bool) -> Element<'_, Message> {
    let cfg = &inst.config;
    let status: Element<'_, Message> = match job {
        Some(Job::Running) => widget::tag("Läuft"),
        Some(Job::Preparing(_)) => widget::tag("Wird vorbereitet"),
        None if selected => widget::tag("Auf Start"),
        None => Space::new().into(),
    };
    let mods = (cfg.loader != Loader::Vanilla).then(|| match inst.mods {
        1 => "1 Mod".to_string(),
        n => format!("{n} Mods"),
    });
    let played = cfg.last_played.map_or_else(
        || "Noch nicht gespielt".to_string(),
        |t| format!("Gespielt {}", ago(t)),
    );
    let detail = mods.map_or(played.clone(), |m| format!("{m} · {played}"));
    button(
        column![
            row![ui::thumb(&inst.id, 44.0), Space::new().width(Fill), status].align_y(Center),
            column![
                text(cfg.name.as_str())
                    .size(size::TITLE)
                    .font(theme::FONT_SEMIBOLD),
                text(format!("{} · {}", cfg.loader.label(), cfg.minecraft))
                    .size(size::SMALL)
                    .color(color::TEXT_SECONDARY),
            ]
            .spacing(2),
            text(detail).size(size::CAPTION).color(color::TEXT_MUTED),
        ]
        .spacing(space::MD),
    )
    .width(Fill)
    .padding(space::LG)
    .style(theme::tile(false))
    .on_press(Message::Open(inst.id.clone()))
    .into()
}

fn skeleton_card<'a>(pulse: f32) -> Element<'a, Message> {
    container(
        column![
            widget::skeleton(44, 44, 6.0, pulse),
            widget::skeleton(140, 14, 6.0, pulse),
            widget::skeleton(100, 10, 6.0, pulse),
        ]
        .spacing(space::MD),
    )
    .width(Fill)
    .padding(space::LG)
    .style(theme::card)
    .into()
}

/// "vor 5 Min.", "gestern", "vor 3 Tagen".
pub fn ago(unix: u64) -> String {
    let secs = astra_core::instance::now().saturating_sub(unix);
    match secs {
        0..60 => "gerade eben".into(),
        60..3600 => format!("vor {} Min.", secs / 60),
        3600..86_400 => format!("vor {} Std.", secs / 3600),
        86_400..172_800 => "gestern".into(),
        _ => format!("vor {} Tagen", secs / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_times() {
        let now = astra_core::instance::now();
        assert_eq!(ago(now), "gerade eben");
        assert_eq!(ago(now - 120), "vor 2 Min.");
        assert_eq!(ago(now - 90_000), "gestern");
        assert_eq!(ago(now - 3 * 86_400), "vor 3 Tagen");
    }
}
