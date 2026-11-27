//! News column on Start: one feature card, then compact rows; a post opens in a reading view.
//! Data comes from astra-core::news (GitHub Pages feed, cached on disk).

use std::collections::HashMap;

use astra_core::news::date_label;
use iced::widget::{
    Space, button, canvas, column, container, image, markdown, row, scrollable, stack, text,
};
use iced::{Center, Color, Element, Fill, Length, border};

use crate::app::Message;
use crate::icon::{Icon, icon};
use crate::model::{News, NewsItem};
use crate::theme::{self, color, layout, radius, size, space};
use crate::widget;

pub type Images = HashMap<String, image::Handle>;

pub fn view<'a>(news: &'a News, images: &'a Images, pulse: f32) -> Element<'a, Message> {
    let meta: Element<'a, Message> = match news {
        News::Loading => text("Wird geladen …")
            .size(size::CAPTION)
            .color(color::TEXT_MUTED)
            .into(),
        _ => iced::widget::tooltip(
            button(container(icon(Icon::Refresh, 15.0, color::TEXT_MUTED)).center(28))
                .padding(0)
                .style(theme::ghost)
                .on_press(Message::NewsRefresh),
            container(text("Aktualisieren").size(size::CAPTION))
                .padding([4.0, space::SM])
                .style(theme::floating),
            iced::widget::tooltip::Position::Bottom,
        )
        .into(),
    };
    let head = row![
        text("Neuigkeiten")
            .size(size::TITLE)
            .font(theme::FONT_SEMIBOLD),
        Space::new().width(Fill),
        meta,
    ]
    .align_y(Center)
    .padding([space::LG, space::XL]);

    let body: Element<'a, Message> = match news {
        News::Empty => widget::state_card(
            Icon::Newspaper,
            color::ACCENT,
            "Noch keine Neuigkeiten",
            "Sobald es Neuigkeiten zu Astra Client gibt, erscheinen sie hier.",
            None,
        ),
        News::Failed => widget::state_card(
            Icon::WifiOff,
            color::WARN,
            "News konnten nicht geladen werden",
            "Keine Verbindung. Prüfe deine Internetverbindung.",
            Some((Icon::Refresh, "Erneut versuchen", Message::NewsRefresh)),
        ),
        News::Loading => column![
            feature_skeleton(pulse),
            row_skeleton(pulse),
            row_skeleton(pulse),
            row_skeleton(pulse)
        ]
        .spacing(space::SM)
        .into(),
        News::Items(items) => scrollable(
            column(items.iter().enumerate().map(|(i, n)| {
                let img = n.image.as_ref().and_then(|_| images.get(&n.id));
                if i == 0 {
                    feature(n, img)
                } else {
                    compact(n, img)
                }
            }))
            .spacing(space::SM),
        )
        .height(Fill)
        .into(),
    };

    container(column![
        head,
        container(body).padding(iced::Padding {
            bottom: space::MD,
            ..iced::Padding::from([0.0, space::MD])
        })
    ])
    .width(layout::NEWS_WIDTH)
    .height(Fill)
    .style(theme::glass_panel)
    .into()
}

/// Abstract artwork for posts without an image, stable per post.
pub fn art(id: &str) -> [Color; 3] {
    const SETS: [[(u8, u8, u8); 3]; 4] = [
        [(0x8B, 0x6C, 0xF0), (0x3F, 0xB5, 0xA3), (0x2A, 0x1B, 0x5C)],
        [(0xE9, 0xC7, 0x7B), (0x7C, 0x3A, 0xED), (0x3A, 0x25, 0x63)],
        [(0x6D, 0xD3, 0xC0), (0xA7, 0x8B, 0xFA), (0x1E, 0x2C, 0x52)],
        [(0xC4, 0xB5, 0xFD), (0xE8, 0xA0, 0xBF), (0x2B, 0x1A, 0x48)],
    ];
    let h = id
        .bytes()
        .fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    SETS[h as usize % SETS.len()].map(|(r, g, b)| Color::from_rgb8(r, g, b))
}

fn picture<'a>(
    n: &'a NewsItem,
    img: Option<&'a image::Handle>,
    width: impl Into<Length>,
    height: f32,
    corner: border::Radius,
) -> Element<'a, Message> {
    match img {
        Some(h) => image(h.clone())
            .width(width)
            .height(height)
            .content_fit(iced::ContentFit::Cover)
            .border_radius(corner)
            .into(),
        None => canvas(widget::Art {
            colors: art(&n.id),
            radius: corner,
        })
        .width(width)
        .height(height)
        .into(),
    }
}

fn feature<'a>(n: &'a NewsItem, img: Option<&'a image::Handle>) -> Element<'a, Message> {
    let top = border::Radius::default()
        .top_left(radius::CARD - 1.0)
        .top_right(radius::CARD - 1.0);
    let picture = stack![
        picture(n, img, Fill, layout::FEATURE_IMAGE_HEIGHT, top),
        container(Space::new())
            .width(Fill)
            .height(layout::FEATURE_IMAGE_HEIGHT)
            .style(theme::image_scrim),
    ];
    let mut body = column![].spacing(space::SM).padding(iced::Padding {
        bottom: space::LG,
        ..iced::Padding::from([space::XS, space::LG])
    });
    if let Some(t) = &n.tag {
        body = body.push(widget::tag(t.as_str()));
    }
    body = body.push(
        text(n.title.as_str())
            .size(size::TITLE)
            .font(theme::FONT_SEMIBOLD),
    );
    if !n.excerpt.is_empty() {
        body = body.push(
            text(n.excerpt.as_str())
                .size(size::SMALL)
                .color(color::TEXT_SECONDARY),
        );
    }
    body = body.push(
        text(date_label(&n.publish_at))
            .size(size::CAPTION)
            .color(color::TEXT_MUTED),
    );
    button(column![picture, body])
        .padding(1)
        .width(Fill)
        .style(theme::news_card)
        .on_press(Message::NewsOpen(n.id.clone()))
        .into()
}

fn compact<'a>(n: &'a NewsItem, img: Option<&'a image::Handle>) -> Element<'a, Message> {
    button(
        row![
            picture(n, img, 64, 64.0, 10.0.into()),
            column![
                text(n.title.as_str())
                    .size(size::BODY)
                    .font(theme::FONT_MEDIUM),
                text(date_label(&n.publish_at))
                    .size(size::CAPTION)
                    .color(color::TEXT_MUTED),
            ]
            .spacing(space::XS),
        ]
        .spacing(space::MD)
        .align_y(Center),
    )
    .padding(10)
    .width(Fill)
    .style(theme::news_row)
    .on_press(Message::NewsOpen(n.id.clone()))
    .into()
}

/// The reading view of one post (shown in a modal by `App`).
pub fn detail<'a>(
    n: &'a NewsItem,
    img: Option<&'a image::Handle>,
    body: &'a [markdown::Item],
) -> Element<'a, Message> {
    let mut style = markdown::Style::from_palette(theme::iced_theme().palette());
    style.font = theme::FONT;
    style.link_color = color::ACCENT;
    let settings = markdown::Settings::with_text_size(size::BODY, style);

    let mut head = row![].spacing(space::SM).align_y(Center);
    if let Some(t) = &n.tag {
        head = head.push(widget::tag(t.as_str()));
    }
    head = head
        .push(
            text(date_label(&n.publish_at))
                .size(size::CAPTION)
                .color(color::TEXT_MUTED),
        )
        .push(Space::new().width(Fill))
        .push(
            button(container(icon(Icon::X, 18.0, color::TEXT_SECONDARY)).center(36))
                .padding(0)
                .style(theme::ghost)
                .on_press(Message::NewsClose),
        );

    let top = border::Radius::default()
        .top_left(radius::PANEL - 1.0)
        .top_right(radius::PANEL - 1.0);
    column![
        picture(n, img, Fill, 200.0, top),
        column![
            head,
            text(n.title.as_str())
                .size(size::SECTION)
                .font(theme::FONT_SEMIBOLD),
            scrollable(markdown::view(body, settings).map(Message::NewsLink))
                .height(Length::Fixed(340.0)),
        ]
        .spacing(space::MD)
        .padding(space::XXL),
    ]
    .into()
}

/// Asks before a link from a post leaves the app.
pub fn confirm_link(url: &str) -> Element<'_, Message> {
    column![
        text("Link öffnen?")
            .size(size::SECTION)
            .font(theme::FONT_SEMIBOLD),
        text("Dieser Link führt aus Astra Client hinaus in deinen Browser:")
            .size(size::BODY)
            .color(color::TEXT_SECONDARY),
        container(text(url).size(size::SMALL))
            .padding([space::SM, space::MD])
            .width(Fill)
            .style(theme::card),
        row![
            Space::new().width(Fill),
            crate::instances::ui::secondary(None, "Abbrechen", Some(Message::NewsLinkCancel)),
            crate::instances::ui::action(
                Icon::External,
                "Im Browser öffnen",
                Some(Message::NewsLinkOpen)
            ),
        ]
        .spacing(space::SM),
    ]
    .spacing(space::MD)
    .padding(space::XXL)
    .into()
}

fn feature_skeleton<'a>(pulse: f32) -> Element<'a, Message> {
    container(column![
        widget::skeleton(Fill, layout::FEATURE_IMAGE_HEIGHT, radius::CARD, pulse),
        column![
            widget::skeleton(72, 14, 6.0, pulse),
            widget::skeleton(Fill, 16, 6.0, pulse),
            widget::skeleton(220, 12, 6.0, pulse),
        ]
        .spacing(10)
        .padding(space::LG),
    ])
    .style(theme::card)
    .into()
}

fn row_skeleton<'a>(pulse: f32) -> Element<'a, Message> {
    row![
        widget::skeleton(64, 64, 10.0, pulse),
        column![
            widget::skeleton(Fill, 12, 6.0, pulse),
            widget::skeleton(96, 10, 6.0, pulse)
        ]
        .spacing(space::SM),
    ]
    .spacing(space::MD)
    .align_y(Center)
    .padding(10)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artwork_is_stable_per_post() {
        assert_eq!(
            art("2026-11-27-news-sind-da"),
            art("2026-11-27-news-sind-da")
        );
    }
}
