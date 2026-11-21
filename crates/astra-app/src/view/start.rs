//! Start, the home page: figure with nametag and the one play action. News sit beside it
//! (rendered by `App` for this route only). Instances are chosen on Profile; Start only shows
//! which one is selected and never offers to create one.

use iced::widget::canvas::{self, Frame, Path};
use iced::widget::{Space, canvas as canvas_widget, column, container, row, text};
use iced::{Center, Color, Element, Point, Rectangle, Renderer, Theme, mouse};

use crate::app::Message;
use crate::icon::{Icon, icon};
use crate::model::{Account, Model};
use crate::route::Route;
use crate::theme::{self, color, layout, size, space};
use crate::widget;

pub fn view<'a>(model: &'a Model, pulse: f32) -> Element<'a, Message> {
    let name = match &model.account {
        Account::SignedIn { name } | Account::Expired { name } => Some(name.as_str()),
        Account::SignedOut | Account::Loading => None,
    };
    let loading = model.account == Account::Loading;

    // Logged out shows no invented name; the plate keeps its space so nothing jumps on sign-in.
    let nametag: Element<'a, Message> = match name {
        Some(n) => container(
            text(n)
                .font(theme::PIXEL_FONT)
                .size(size::NAMETAG)
                .color(Color::WHITE),
        )
        .padding([7.0, space::MD])
        .style(theme::nametag)
        .into(),
        None if loading => widget::skeleton(120, 32, 6.0, pulse),
        None => Space::new().height(32).into(),
    };
    let figure: Element<'a, Message> = if loading {
        container(widget::skeleton(150, 330, 24.0, pulse))
            .center_x(300)
            .align_bottom(370)
            .into()
    } else {
        canvas_widget(Figure).width(300).height(370).into()
    };

    let (cta_icon, cta, action, meta): (Option<Icon>, &str, Option<Message>, String) =
        match (&model.account, model.selected()) {
            (Account::Loading, _) => (
                None,
                "Wird vorbereitet …",
                None,
                "Instanzen werden geladen".into(),
            ),
            (Account::SignedOut, _) => (
                Some(Icon::LogIn),
                "Anmelden, um zu spielen",
                Some(Message::Unavailable(
                    "Die Microsoft-Anmeldung wird gerade entwickelt.",
                )),
                "Mit deinem Microsoft-Konto, das Minecraft besitzt".into(),
            ),
            // One primary action: with an expired session, signing in again is the only useful step.
            (Account::Expired { .. }, i) => (
                Some(Icon::LogIn),
                "Erneut anmelden",
                Some(Message::Unavailable(
                    "Die Microsoft-Anmeldung wird gerade entwickelt.",
                )),
                i.map(instance_meta).unwrap_or_default(),
            ),
            // Instances are created on Profile only; Start just points there.
            (Account::SignedIn { .. }, None) => (
                Some(Icon::User),
                "Zu den Instanzen",
                Some(Message::Navigate(Route::Profile)),
                "Noch keine Instanz vorhanden".into(),
            ),
            (Account::SignedIn { .. }, Some(i)) => (
                Some(Icon::Play),
                "Spielen",
                Some(Message::Unavailable(
                    "Das Starten von Minecraft wird gerade entwickelt.",
                )),
                instance_meta(i),
            ),
        };

    // Instance options live on Profile, so Start has exactly one control here.
    let play =
        row![container(widget::primary_button(cta_icon, cta, action)).width(iced::Length::Shrink)];

    let mut hero = column![
        nametag,
        Space::new().height(space::LG),
        figure,
        // Secondary, not muted: muted text is too weak directly on the stage light (theme tests).
        text("Platzhalter – dein 3D-Skin folgt")
            .size(size::CAPTION)
            .color(color::TEXT_SECONDARY),
        Space::new().height(28),
        container(play)
            .width(iced::Length::Shrink)
            .height(layout::PLAY_HEIGHT),
        text(meta).size(size::SMALL).color(color::TEXT_SECONDARY),
    ]
    .spacing(space::SM)
    .align_x(Center);

    if let Account::Expired { .. } = model.account {
        hero = hero.push(Space::new().height(space::XS)).push(
            container(
                row![
                    icon(Icon::CircleAlert, size::ICON, color::ERROR),
                    column![
                        text("Sitzung abgelaufen").size(size::SMALL).font(theme::FONT_SEMIBOLD),
                        text("Melde dich erneut an, um online zu spielen. Deine Instanzen bleiben erhalten.")
                            .size(size::SMALL)
                            .color(color::TEXT_SECONDARY),
                    ]
                    .spacing(2),
                ]
                .spacing(space::MD),
            )
            .padding([10.0, space::MD])
            .max_width(380)
            .style(theme::inline_error),
        );
    }
    hero.into()
}

fn instance_meta(i: &crate::model::Instance) -> String {
    format!("{}  ·  {} {}", i.name, i.loader, i.version)
}

/// Neutral blocky figure in 3/4 view (not a Mojang skin): stands in until the 3D renderer (Phase 5).
struct Figure;

impl canvas::Program<Message> for Figure {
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
        let (s, kx, ky) = (10.0_f32, 0.42_f32, 0.26_f32);
        let p = |x: f32, y: f32, z: f32| {
            Point::new(92.0 + x * s + z * s * kx, 352.0 - y * s - z * s * ky)
        };
        let quad = |f: &mut Frame, pts: [Point; 4], c: Color| {
            f.fill(
                &Path::new(|b| {
                    b.move_to(pts[0]);
                    pts[1..].iter().for_each(|&q| b.line_to(q));
                    b.close();
                }),
                c,
            );
        };
        let shade = |c: Color, k: f32| {
            Color::from_rgb((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0))
        };
        let cuboid = |f: &mut Frame, x: f32, y: f32, z: f32, w: f32, h: f32, d: f32, c: Color| {
            quad(
                f,
                [
                    p(x + w, y, z),
                    p(x + w, y, z + d),
                    p(x + w, y + h, z + d),
                    p(x + w, y + h, z),
                ],
                shade(c, 0.68),
            );
            quad(
                f,
                [
                    p(x, y + h, z),
                    p(x + w, y + h, z),
                    p(x + w, y + h, z + d),
                    p(x, y + h, z + d),
                ],
                shade(c, 1.16),
            );
            quad(
                f,
                [
                    p(x, y, z),
                    p(x + w, y, z),
                    p(x + w, y + h, z),
                    p(x, y + h, z),
                ],
                c,
            );
        };
        let rgb = Color::from_rgb8;
        let (skin, shirt, pants, shoe) = (
            rgb(0xC9, 0xBF, 0xE0),
            rgb(0x5E, 0x4B, 0xB0),
            rgb(0x2F, 0x28, 0x58),
            rgb(0x1E, 0x1A, 0x36),
        );

        // Soft floor shadow first, so the figure stands on it.
        let floor = Path::new(|b| {
            b.ellipse(canvas::path::arc::Elliptical {
                center: Point::new(150.0, 356.0),
                radii: iced::Vector::new(92.0, 12.0),
                rotation: iced::Radians(0.0),
                start_angle: iced::Radians(0.0),
                end_angle: iced::Radians(std::f32::consts::TAU),
            })
        });
        frame.fill(&floor, color::FLOOR_SHADOW);

        // Back to front.
        cuboid(&mut frame, -4.0, 12.0, 0.0, 4.0, 12.0, 4.0, skin);
        cuboid(&mut frame, -4.0, 19.0, 0.0, 4.0, 5.0, 4.0, shirt);
        for x in [0.0, 4.0] {
            cuboid(&mut frame, x, 0.0, 0.0, 4.0, 12.0, 4.0, pants);
            cuboid(&mut frame, x, 0.0, 0.0, 4.0, 1.5, 4.0, shoe);
        }
        cuboid(&mut frame, 0.0, 12.0, 0.0, 8.0, 12.0, 4.0, shirt);
        cuboid(&mut frame, 8.0, 12.0, 0.0, 4.0, 12.0, 4.0, skin);
        cuboid(&mut frame, 8.0, 19.0, 0.0, 4.0, 5.0, 4.0, shirt);
        cuboid(&mut frame, 0.0, 24.0, -2.0, 8.0, 8.0, 8.0, skin);
        let face = |f: &mut Frame, x: f32, y: f32, w: f32, h: f32, c: Color| {
            quad(
                f,
                [
                    p(x, y, -2.0),
                    p(x + w, y, -2.0),
                    p(x + w, y + h, -2.0),
                    p(x, y + h, -2.0),
                ],
                c,
            );
        };
        face(&mut frame, 0.0, 30.0, 8.0, 2.0, rgb(0x8E, 0x7F, 0xC2));
        face(&mut frame, 1.4, 27.0, 1.4, 1.2, rgb(0x2A, 0x21, 0x47));
        face(&mut frame, 5.2, 27.0, 1.4, 1.2, rgb(0x2A, 0x21, 0x47));
        vec![frame.into_geometry()]
    }
}
