use iced::widget::{Space, button, canvas, column, container, image, row, text};
use iced::{Center, Element, Fill};

use crate::app::Message;
use crate::icon::{Icon, icon};
use crate::model::{Account, Model};
use crate::theme::{self, color, layout, size, space};
use crate::widget;
use astra_core::skin::Skin;

/// Global bar: background activity and the account. Instances live on Profile, not here.
pub fn view<'a>(model: &'a Model, avatar: &'a image::Handle, pulse: f32) -> Element<'a, Message> {
    let mut right = row![].spacing(space::SM).align_y(Center);
    if let Some(activity) = &model.activity {
        right = right.push(
            container(
                row![
                    canvas(widget::Ring(activity.progress)).width(18).height(18),
                    text(format!(
                        "{} · {:.0} %",
                        activity.label,
                        activity.progress * 100.0
                    ))
                    .size(size::SMALL)
                    .color(color::TEXT_SECONDARY),
                ]
                .spacing(10)
                .align_y(Center),
            )
            .padding([0.0, space::MD])
            .center_y(layout::PILL_HEIGHT)
            .style(theme::glass_pill),
        );
    }
    right = right.push(account(&model.account, avatar, pulse));

    container(
        row![Space::new().width(Fill), right]
            .align_y(Center)
            .padding([0.0, space::XXL]),
    )
    .center_y(layout::TOPBAR_HEIGHT)
    .width(Fill)
    .into()
}

fn account<'a>(
    account: &'a Account,
    avatar: &'a image::Handle,
    pulse: f32,
) -> Element<'a, Message> {
    let (name, status): (&str, Element<'a, Message>) = match account {
        Account::SignedOut => {
            return button(
                row![
                    icon(Icon::LogIn, size::ICON, color::ACCENT),
                    text("Mit Microsoft anmelden")
                        .size(size::SMALL)
                        .font(theme::FONT_SEMIBOLD),
                ]
                .spacing(space::SM)
                .height(Fill)
                .align_y(Center),
            )
            .height(layout::CHIP_HEIGHT)
            .padding([0.0, space::LG])
            .style(theme::chip(true))
            .on_press(Message::SignIn)
            .into();
        }
        // The browser has the user's attention; this chip only says so and offers a way out.
        Account::SigningIn => {
            return button(
                row![
                    text("Anmeldung im Browser …")
                        .size(size::SMALL)
                        .color(color::TEXT_SECONDARY),
                    icon(Icon::X, size::ICON, color::TEXT_MUTED),
                ]
                .spacing(space::SM)
                .height(Fill)
                .align_y(Center),
            )
            .height(layout::CHIP_HEIGHT)
            .padding([0.0, space::LG])
            .style(theme::chip(false))
            .on_press(Message::CancelSignIn)
            .into();
        }
        Account::Loading => {
            return container(
                row![
                    widget::skeleton(30, 30, 8.0, pulse),
                    widget::skeleton(84, 14, 6.0, pulse)
                ]
                .spacing(10)
                .align_y(Center),
            )
            .padding(iced::Padding {
                top: 5.0,
                right: 14.0,
                bottom: 5.0,
                left: 5.0,
            })
            .style(theme::glass_pill)
            .into();
        }
        Account::SignedIn { name } => (
            name,
            row![
                container(Space::new())
                    .width(6)
                    .height(6)
                    .style(theme::status_dot(color::OK)),
                text("Angemeldet")
                    .size(size::CAPTION)
                    .color(color::TEXT_MUTED),
            ]
            .spacing(6)
            .align_y(Center)
            .into(),
        ),
        Account::Expired { name } => (
            name,
            row![
                icon(Icon::TriangleAlert, 12.0, color::WARN),
                text("Erneut anmelden")
                    .size(size::CAPTION)
                    .color(color::WARN),
            ]
            .spacing(6)
            .align_y(Center)
            .into(),
        ),
    };

    button(
        row![
            image(avatar.clone())
                .width(30)
                .height(30)
                .filter_method(image::FilterMethod::Nearest)
                .border_radius(8.0),
            column![
                text(name).size(size::SMALL).font(theme::FONT_SEMIBOLD),
                status
            ]
            .spacing(1),
            icon(Icon::ChevronDown, 16.0, color::TEXT_MUTED),
        ]
        .spacing(10)
        .align_y(Center),
    )
    .height(layout::CHIP_HEIGHT)
    .padding([0.0, 10.0])
    .padding(iced::Padding {
        left: 5.0,
        right: 10.0,
        top: 0.0,
        bottom: 0.0,
    })
    .style(theme::chip(false))
    .on_press(Message::ToggleAccountMenu)
    .into()
}

/// Account menu, shown as an overlay below the chip. Sign-out is separated and last.
pub fn account_menu<'a>() -> Element<'a, Message> {
    let item = |i: Icon, label: &'a str, msg: Message| {
        button(
            row![
                icon(i, 16.0, color::TEXT_SECONDARY),
                text(label).size(size::SMALL)
            ]
            .spacing(10)
            .align_y(Center),
        )
        .width(Fill)
        .padding([9.0, 10.0])
        .style(theme::menu_item)
        .on_press(msg)
    };
    container(column![
        item(
            Icon::User,
            "Profil ansehen",
            Message::Navigate(crate::route::Route::Profile)
        ),
        item(
            Icon::Shirt,
            "Skin ändern",
            Message::Navigate(crate::route::Route::Skins)
        ),
        container(iced::widget::rule::horizontal(1).style(theme::hairline)).padding([6.0, 4.0]),
        item(Icon::LogOut, "Abmelden", Message::SignOut),
    ])
    .width(220)
    .padding(6)
    .style(theme::floating)
    .into()
}

/// The face of a skin (8×8, hat layer on top), shown as the account avatar.
pub fn avatar(skin: &Skin) -> image::Handle {
    let pixel = |x: usize, y: usize| {
        let i = (y * 64 + x) * 4;
        &skin.rgba[i..i + 4]
    };
    let mut px = Vec::with_capacity(8 * 8 * 4);
    for y in 8..16 {
        for x in 8..16 {
            let hat = pixel(x + 32, y);
            px.extend_from_slice(if hat[3] > 0 { hat } else { pixel(x, y) });
        }
    }
    image::Handle::from_rgba(8, 8, px)
}

/// 8×8 pixel head for the avatar until the skin has loaded.
pub fn placeholder_avatar() -> image::Handle {
    let (skin, hair, eye) = (
        [0xC9, 0xBF, 0xE0, 0xFF],
        [0x5E, 0x4B, 0xB0, 0xFF],
        [0x2A, 0x21, 0x47, 0xFF],
    );
    let mut px = Vec::with_capacity(8 * 8 * 4);
    for y in 0..8 {
        for x in 0..8 {
            px.extend_from_slice(match (x, y) {
                (_, 0..=1) => &hair,
                (1 | 2 | 5 | 6, 4) => &eye,
                _ => &skin,
            });
        }
    }
    image::Handle::from_rgba(8, 8, px)
}
