//! Reusable, stateless building blocks (DESIGN.md §7). Views compose these; styling lives in theme.rs.

use iced::widget::canvas::{self, Frame, Path, Stroke, path::Arc};
use iced::widget::{Space, button, column, container, row, text};
use iced::{
    Center, Color, Element, Fill, Length, Point, Radians, Rectangle, Renderer, Theme, mouse,
};

use crate::icon::{Icon, icon};

/// Decodes an icon and shrinks it to at most `edge` pixels (keeps the aspect ratio). Modrinth
/// icons are often 512x512: kept whole, 100 of them cost ~70 MB of RAM and atlas space for a
/// 48-56 px picture. Call it inside a task, never in `update`/`view`.
pub fn thumbnail(bytes: &[u8], edge: u32) -> Option<iced::widget::image::Handle> {
    let img = ::image::load_from_memory(bytes).ok()?;
    let img = if img.width() > edge || img.height() > edge {
        img.thumbnail(edge, edge)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    Some(iced::widget::image::Handle::from_rgba(
        rgba.width(),
        rgba.height(),
        rgba.into_raw(),
    ))
}
use crate::theme::{self, color, layout, size, space};

pub fn tag<'a, M: 'a>(label: &'a str) -> Element<'a, M> {
    container(text(label).size(size::CAPTION).font(theme::FONT_MEDIUM))
        .padding([3.0, space::SM])
        .style(theme::tag)
        .into()
}

/// Loading placeholder. `pulse` (0..=1) comes from the app clock while something is loading.
pub fn skeleton<'a, M: 'a>(
    width: impl Into<Length>,
    height: impl Into<Length>,
    corner: f32,
    pulse: f32,
) -> Element<'a, M> {
    container(Space::new())
        .width(width)
        .height(height)
        .style(theme::skeleton(pulse, corner))
        .into()
}

/// The one filled action of a view. `None` = disabled.
pub fn primary_button<'a, M: Clone + 'a>(
    leading: Option<Icon>,
    label: &'a str,
    on_press: Option<M>,
) -> Element<'a, M> {
    let mut content = row![].spacing(space::MD).align_y(Center);
    if let Some(i) = leading {
        content = content.push(icon(i, size::ICON, Color::WHITE));
    }
    button(
        container(content.push(text(label).size(size::TITLE).font(theme::FONT_SEMIBOLD)))
            .center_x(Fill)
            .center_y(Fill),
    )
    .height(layout::PLAY_HEIGHT)
    .width(Length::Shrink)
    .padding([0.0, layout::PLAY_PADDING_X])
    .style(theme::primary)
    .on_press_maybe(on_press)
    .into()
}

pub fn secondary_button<'a, M: Clone + 'a>(
    leading: Icon,
    label: &'a str,
    on_press: M,
) -> Element<'a, M> {
    button(
        row![
            icon(leading, 16.0, color::TEXT),
            text(label).size(size::SMALL).font(theme::FONT_MEDIUM)
        ]
        .spacing(space::SM)
        .align_y(Center),
    )
    .padding([space::SM, 14.0])
    .style(theme::secondary)
    .on_press(on_press)
    .into()
}

/// Icon-only control; always paired with a tooltip so it has a readable name.
/// Big centred empty state for areas that do not exist yet.
pub fn empty_state<'a, M: 'a>(
    i: Icon,
    title: &'a str,
    body: &'a str,
    badge: &'a str,
) -> Element<'a, M> {
    column![
        container(icon(i, 26.0, color::ACCENT))
            .center(64)
            .style(theme::icon_tile),
        Space::new().height(space::SM),
        text(title).size(size::SECTION).font(theme::FONT_SEMIBOLD),
        text(body)
            .size(size::BODY)
            .color(color::TEXT_SECONDARY)
            .center()
            .width(440),
        Space::new().height(space::XS),
        tag(badge),
    ]
    .spacing(space::SM)
    .align_x(Center)
    .into()
}

/// Empty or error state inside a card (news, lists). Error states get the error tint and a way out.
pub fn state_card<'a, M: Clone + 'a>(
    i: Icon,
    tint: Color,
    title: &'a str,
    body: &'a str,
    action: Option<(Icon, &'a str, M)>,
) -> Element<'a, M> {
    let mut content = column![
        container(icon(i, size::ICON, tint))
            .center(44)
            .style(theme::icon_badge(tint)),
        Space::new().height(space::XS),
        text(title)
            .size(size::BODY)
            .font(theme::FONT_SEMIBOLD)
            .center(),
        text(body)
            .size(size::SMALL)
            .color(color::TEXT_SECONDARY)
            .center(),
    ]
    .spacing(space::SM)
    .align_x(Center)
    .width(Fill);
    if let Some((i, label, msg)) = action {
        content = content
            .push(Space::new().height(space::XS))
            .push(secondary_button(i, label, msg));
    }
    container(content)
        .padding([28.0, space::XL])
        .width(Fill)
        .style(theme::card)
        .into()
}

// ---------- canvas pieces ----------

/// Abstract news artwork until the backend delivers real images.
/// Shapes stay clear of the corners so the rounded `radius` is never overdrawn.
pub struct Art {
    pub colors: [Color; 3],
    pub radius: iced::border::Radius,
}

impl<M> canvas::Program<M> for Art {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let [a, b, base] = self.colors;
        let (w, h) = (bounds.width, bounds.height);
        let mut frame = Frame::new(renderer, bounds.size());
        let bg = canvas::gradient::Linear::new(Point::ORIGIN, Point::new(w, h))
            .add_stop(0.0, base)
            .add_stop(1.0, Color::from_rgb8(0x12, 0x0C, 0x22));
        frame.fill(
            &Path::rounded_rectangle(Point::ORIGIN, bounds.size(), self.radius),
            bg,
        );
        let r = w.min(h);
        frame.fill(&Path::circle(Point::new(w * 0.30, h * 0.36), r * 0.22), a);
        frame.fill(&Path::circle(Point::new(w * 0.68, h * 0.62), r * 0.27), b);
        vec![frame.into_geometry()]
    }
}

/// Circular progress for background activity.
pub struct Ring(pub f32);

impl<M> canvas::Program<M> for Ring {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let center = frame.center();
        let radius = bounds.width.min(bounds.height) / 2.0 - 2.0;
        let stroke = |c: Color| Stroke::default().with_color(c).with_width(3.0);
        frame.stroke(&Path::circle(center, radius), stroke(color::STROKE_STRONG));
        let start = -std::f32::consts::FRAC_PI_2;
        let arc = Path::new(|p| {
            p.arc(Arc {
                center,
                radius,
                start_angle: Radians(start),
                end_angle: Radians(start + self.0.clamp(0.0, 1.0) * std::f32::consts::TAU),
            })
        });
        frame.stroke(&arc, stroke(color::ACCENT));
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn thumbnails_shrink_big_icons_and_reject_garbage() {
        let mut png = Vec::new();
        ::image::RgbaImage::new(512, 256)
            .write_to(
                &mut std::io::Cursor::new(&mut png),
                ::image::ImageFormat::Png,
            )
            .unwrap();
        let h = super::thumbnail(&png, 96).unwrap();
        let iced::widget::image::Handle::Rgba { width, height, .. } = h else {
            panic!("expected pixels");
        };
        assert_eq!((width, height), (96, 48));
        assert!(super::thumbnail(b"no image", 96).is_none());
    }

    // Radius tokens used by components must stay ordered (tag < control < card < panel),
    // otherwise nested shapes look wrong.
    #[test]
    fn radius_scale_is_ordered() {
        use crate::theme::radius::*;
        const { assert!(TAG < CONTROL && CONTROL < CARD && CARD < PANEL) };
    }
}
