//! Profile: account area (in development) and the only place where Minecraft instances are
//! listed, selected and created. Start shows the selection, never the management.

use iced::widget::{Space, button, column, container, row, text};
use iced::{Center, Element, Fill};

use crate::app::Message;
use crate::icon::Icon;
use crate::model::{Instance, Instances, Model};
use crate::route::Route;
use crate::theme::{self, color, size, space};
use crate::widget;

const CONTENT_MAX_WIDTH: f32 = 760.0;

pub fn view<'a>(model: &'a Model, pulse: f32) -> Element<'a, Message> {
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

    container(
        column![
            header,
            instances(&model.instances, model.selected_instance, pulse)
        ]
        .spacing(space::XXL)
        .max_width(CONTENT_MAX_WIDTH),
    )
    .center_x(Fill)
    .padding([space::X3, space::XXL])
    .into()
}

fn instances<'a>(instances: &'a Instances, selected: usize, pulse: f32) -> Element<'a, Message> {
    let count = match instances {
        Instances::Loading => "Wird geladen …".to_string(),
        Instances::Ready(list) if list.is_empty() => "Noch keine".to_string(),
        Instances::Ready(list) if list.len() == 1 => "1 Instanz".to_string(),
        Instances::Ready(list) => format!("{} Instanzen", list.len()),
    };
    // The one primary action of Profile, and the only "create instance" control in the client.
    // Disabled while the list is still loading.
    let create = widget::primary_button(
        Some(Icon::Plus),
        "Neue Instanz erstellen",
        (*instances != Instances::Loading)
            .then_some(Message::Unavailable("Instanzen werden gerade entwickelt.")),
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

    let body: Element<'a, Message> = match instances {
        Instances::Loading => column((0..3).map(|_| skeleton_row(pulse)))
            .spacing(space::SM)
            .into(),
        Instances::Ready(list) if list.is_empty() => widget::state_card(
            Icon::Package,
            color::ACCENT,
            "Noch keine Instanzen",
            "Lege deine erste Instanz an, um Minecraft zu starten.",
            None,
        ),
        Instances::Ready(list) => column(
            list.iter()
                .enumerate()
                .map(|(i, inst)| instance_row(i, inst, i == selected)),
        )
        .spacing(space::XS)
        .into(),
    };

    container(column![head, body].spacing(space::XL))
        .padding(space::XL)
        .width(Fill)
        .style(theme::glass_panel)
        .into()
}

fn instance_row(index: usize, inst: &Instance, selected: bool) -> Element<'_, Message> {
    let mut content = row![
        container(Space::new())
            .width(36)
            .height(36)
            .style(theme::thumb(inst.colors.0, inst.colors.1)),
        column![
            text(inst.name.as_str())
                .size(size::BODY)
                .font(theme::FONT_MEDIUM),
            text(format!("{} {}", inst.loader, inst.version))
                .size(size::CAPTION)
                .color(color::TEXT_SECONDARY),
        ]
        .spacing(2),
        Space::new().width(Fill),
    ]
    .spacing(space::MD)
    .align_y(Center);
    if selected {
        content = content.push(widget::tag("Ausgewählt"));
    }
    button(content)
        .width(Fill)
        .padding(10)
        .style(theme::pill(selected))
        .on_press(Message::SelectInstance(index))
        .into()
}

fn skeleton_row<'a>(pulse: f32) -> Element<'a, Message> {
    row![
        widget::skeleton(36, 36, 6.0, pulse),
        column![
            widget::skeleton(140, 12, 6.0, pulse),
            widget::skeleton(90, 10, 6.0, pulse)
        ]
        .spacing(space::SM),
    ]
    .spacing(space::MD)
    .align_y(Center)
    .padding(10)
    .into()
}
