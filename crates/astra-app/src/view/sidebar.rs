use iced::widget::{Space, button, column, container, row, text};
use iced::{Center, Element, Fill};

use crate::app::Message;
use crate::icon::{Icon, icon, logo};
use crate::route::Route;
use crate::theme::{self, color, layout, size, space};

/// `enter` (0..=1) grows the active indicator after a route change.
pub fn view<'a>(active: Route, enter: f32) -> Element<'a, Message> {
    let brand = container(
        row![
            logo(22.0),
            text("Astra").size(size::TITLE).font(theme::FONT_SEMIBOLD),
            text("Client").size(size::TITLE).color(color::TEXT_MUTED),
        ]
        .spacing(space::SM)
        .align_y(Center),
    )
    .center_y(layout::TOPBAR_HEIGHT)
    .padding([0.0, space::SM]);

    let version = container(
        row![
            // Brand mark, not a status icon: there is no update check, so nothing to report.
            logo(14.0),
            column![
                text(format!("Version {}", env!("CARGO_PKG_VERSION")))
                    .size(size::SMALL)
                    .font(theme::FONT_MEDIUM)
                    .color(color::TEXT_SECONDARY),
                text("Vorabversion")
                    .size(size::CAPTION)
                    .color(color::TEXT_MUTED),
            ],
        ]
        .spacing(10)
        .align_y(Center),
    )
    .padding([10.0, space::MD])
    .width(Fill)
    .style(theme::version_box);

    container(
        column![
            brand,
            Space::new().height(space::LG),
            column(Route::MAIN.map(|r| nav_item(r, r == active, enter))).spacing(2),
            Space::new().height(Fill),
            version,
            Space::new().height(space::SM),
            nav_item(Route::Settings, active == Route::Settings, enter),
        ]
        .padding([0.0, space::LG])
        .padding(iced::Padding {
            bottom: space::LG,
            ..iced::Padding::from([0.0, space::LG])
        }),
    )
    .style(theme::sidebar)
    .width(layout::SIDEBAR_WIDTH)
    .height(Fill)
    .into()
}

fn nav_item<'a>(route: Route, active: bool, enter: f32) -> Element<'a, Message> {
    let (glyph, label) = (route_icon(route), route.label());
    let tint = if active {
        color::ACCENT
    } else {
        color::TEXT_SECONDARY
    };
    let indicator: Element<'a, Message> = if active {
        container(Space::new())
            .width(3)
            .height(16.0 * (0.4 + 0.6 * enter))
            .style(theme::nav_indicator)
            .into()
    } else {
        Space::new().width(3).into()
    };
    let label = text(label).size(size::BODY).font(if active {
        theme::FONT_SEMIBOLD
    } else {
        theme::FONT_MEDIUM
    });

    button(
        row![indicator, icon(glyph, size::ICON, tint), label]
            .spacing(10)
            .align_y(Center)
            .height(Fill),
    )
    .width(Fill)
    .height(layout::NAV_ITEM_HEIGHT)
    .padding(iced::Padding {
        left: 0.0,
        right: space::MD,
        ..Default::default()
    })
    .style(theme::nav_item(active))
    .on_press(Message::Navigate(route))
    .into()
}

pub fn route_icon(route: Route) -> Icon {
    match route {
        Route::Start => Icon::House,
        Route::Profile => Icon::User,
        Route::Mods => Icon::Package,
        Route::Skins => Icon::Shirt,
        Route::Capes => Icon::Flag,
        Route::Settings => Icon::Settings,
    }
}
