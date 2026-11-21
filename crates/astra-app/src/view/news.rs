use iced::widget::{Space, button, canvas, column, container, row, scrollable, stack, text};
use iced::{Center, Element, Fill, border};

use crate::app::Message;
use crate::icon::Icon;
use crate::model::{News, NewsItem};
use crate::theme::{self, color, layout, radius, size, space};
use crate::widget;

const UNAVAILABLE: &str = "News vom Astra-Server werden gerade entwickelt.";

pub fn view<'a>(news: &'a News, pulse: f32) -> Element<'a, Message> {
    let meta = match news {
        News::Empty => "",
        News::Loading => "Wird geladen …",
        News::Failed => "Offline",
        News::Items(_) => "Beispieldaten",
    };
    let head = row![
        text("Neuigkeiten")
            .size(size::TITLE)
            .font(theme::FONT_SEMIBOLD),
        Space::new().width(Fill),
        text(meta).size(size::CAPTION).color(color::TEXT_MUTED),
    ]
    .align_y(Center)
    .padding([space::XL, space::XL]);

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
            color::ERROR,
            "News konnten nicht geladen werden",
            "Keine Verbindung zum Astra-Server. Prüfe deine Internetverbindung.",
            Some((
                Icon::Refresh,
                "Erneut versuchen",
                Message::Unavailable(UNAVAILABLE),
            )),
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
            column(
                items
                    .iter()
                    .enumerate()
                    .map(|(i, n)| if i == 0 { feature(n) } else { compact(n) }),
            )
            .spacing(space::SM),
        )
        .height(Fill)
        .into(),
    };

    container(column![
        head,
        container(body)
            .padding([0.0, space::MD])
            .padding(iced::Padding {
                bottom: space::MD,
                ..iced::Padding::from([0.0, space::MD])
            })
    ])
    .width(layout::NEWS_WIDTH)
    .height(Fill)
    .style(theme::glass_panel)
    .into()
}

fn feature(n: &NewsItem) -> Element<'_, Message> {
    let top = border::Radius::default()
        .top_left(radius::CARD - 1.0)
        .top_right(radius::CARD - 1.0);
    let image = stack![
        canvas(widget::Art {
            colors: n.art,
            radius: top
        })
        .width(Fill)
        .height(layout::FEATURE_IMAGE_HEIGHT),
        container(Space::new())
            .width(Fill)
            .height(layout::FEATURE_IMAGE_HEIGHT)
            .style(theme::image_scrim),
    ];
    let mut body = column![]
        .spacing(space::SM)
        .padding([space::XS, space::LG])
        .padding(iced::Padding {
            bottom: space::LG,
            ..iced::Padding::from([space::XS, space::LG])
        });
    if let Some(t) = n.tag {
        body = body.push(widget::tag(t));
    }
    body = body
        .push(text(n.title).size(size::TITLE).font(theme::FONT_SEMIBOLD))
        .push(
            text(n.excerpt)
                .size(size::SMALL)
                .color(color::TEXT_SECONDARY),
        )
        .push(text(n.date).size(size::CAPTION).color(color::TEXT_MUTED));

    button(column![image, body])
        .padding(1)
        .width(Fill)
        .style(theme::news_card)
        .on_press(Message::Unavailable(UNAVAILABLE))
        .into()
}

fn compact(n: &NewsItem) -> Element<'_, Message> {
    button(
        row![
            canvas(widget::Art {
                colors: n.art,
                radius: 10.0.into()
            })
            .width(64)
            .height(64),
            column![
                text(n.title).size(size::BODY).font(theme::FONT_MEDIUM),
                text(n.date).size(size::CAPTION).color(color::TEXT_MUTED),
            ]
            .spacing(space::XS),
        ]
        .spacing(space::MD)
        .align_y(Center),
    )
    .padding(10)
    .width(Fill)
    .style(theme::news_row)
    .on_press(Message::Unavailable(UNAVAILABLE))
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
