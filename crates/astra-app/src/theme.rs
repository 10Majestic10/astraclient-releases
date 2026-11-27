//! Astra design system ("Immersive Stage", docs/design/DESIGN.md §6).
//! The only place colours, type, spacing, depth, motion and widget styles are defined.

use std::time::Duration;

use iced::overlay::menu;
use iced::widget::{button, container, pick_list, rule, text_input};
use iced::{Background, Border, Color, Font, Radians, Shadow, Theme, Vector, font, gradient};

/// Colour tokens. Components use these names, never raw hex.
pub mod color {
    use iced::Color;

    const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color::from_rgb8(r, g, b)
    }
    const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
        Color::from_rgba8(r, g, b, a)
    }

    pub const BG_BASE: Color = rgb(0x0B, 0x08, 0x14);
    /// Stage background (baked into the generated stage image).
    pub const STAGE_TOP: Color = rgb(0x16, 0x0F, 0x2C);
    pub const STAGE_MID: Color = rgb(0x0D, 0x09, 0x19);
    pub const STAGE_BOTTOM: Color = rgb(0x0A, 0x07, 0x13);
    pub const STAGE_LIGHT: Color = rgba(0x7C, 0x5C, 0xE6, 0.30);
    pub const STAGE_FLOOR_LIGHT: Color = rgba(0x34, 0x1E, 0x6E, 0.35);

    // Translucency note: iced/wgpu blends in LINEAR light, browsers in sRGB. A white overlay with
    // CSS alpha a needs roughly linear(a) here to look the same (e.g. 6 % → 0.0048), and a black
    // one 1 - (1 - a)^2.4. The values below are those conversions of DESIGN.md's CSS numbers.
    pub const SURFACE_SIDEBAR: Color = rgb(0x0F, 0x0B, 0x1C);
    pub const GLASS: Color = rgba(0x16, 0x10, 0x28, 0.72);
    pub const RAISED: Color = rgb(0x1D, 0x17, 0x33);
    /// CSS 5 % white.
    pub const HOVER: Color = rgba(0xFF, 0xFF, 0xFF, 0.0039);
    /// CSS 6 % white.
    pub const STROKE_SUBTLE: Color = rgba(0xFF, 0xFF, 0xFF, 0.0048);
    /// CSS 12 % white.
    pub const STROKE_STRONG: Color = rgba(0xFF, 0xFF, 0xFF, 0.0134);
    /// CSS 14 % white (top edge of the primary button).
    pub const PRIMARY_EDGE: Color = rgba(0xFF, 0xFF, 0xFF, 0.017);
    /// CSS 55 % near-black.
    pub const NAMETAG_PLATE: Color = rgba(0x08, 0x05, 0x10, 0.85);
    /// CSS 35 % black (floor shadow under the figure).
    pub const FLOOR_SHADOW: Color = rgba(0x00, 0x00, 0x00, 0.64);

    pub const TEXT: Color = rgb(0xF3, 0xF0, 0xFF);
    pub const TEXT_SECONDARY: Color = rgb(0xB3, 0xA9, 0xD4);
    /// Captions and meta text; still AA (4.5:1) on every surface.
    pub const TEXT_MUTED: Color = rgb(0x94, 0x8A, 0xB8);

    pub const ACCENT: Color = rgb(0xA7, 0x8B, 0xFA);
    /// CSS 11 % accent (active nav, tags).
    pub const ACCENT_SOFT: Color = rgba(0xA7, 0x8B, 0xFA, 0.015);
    /// The one filled primary action, as a vertical gradient. White text passes AA on both stops.
    pub const PRIMARY_TOP: Color = rgb(0x7C, 0x3A, 0xED);
    pub const PRIMARY_BOTTOM: Color = rgb(0x6D, 0x28, 0xD9);
    pub const PRIMARY_GLOW: Color = rgba(0x6D, 0x28, 0xD9, 0.35);

    /// Status colours. Deliberately no red anywhere in the product.
    pub const OK: Color = rgb(0x86, 0xD9, 0xB9);
    pub const WARN: Color = rgb(0xE9, 0xC7, 0x7B);
    pub const ERROR: Color = rgb(0xE8, 0xA0, 0xBF);
    /// CSS 8 % / 25 % error tint for the inline error box.
    pub const ERROR_TINT: Color = rgba(0xE8, 0xA0, 0xBF, 0.008);
    pub const ERROR_EDGE: Color = rgba(0xE8, 0xA0, 0xBF, 0.05);

    /// CSS 45 % / 60 % shadows.
    pub const SHADOW: Color = rgba(0x04, 0x02, 0x0A, 0.76);
    pub const SHADOW_STRONG: Color = rgba(0x04, 0x02, 0x0A, 0.89);
}

/// Linear-light alpha for a white/tint overlay given as CSS alpha, for values only known at
/// runtime (skeleton pulse, badge tints). See the note in `color`.
fn linear_alpha(css_alpha: f32) -> f32 {
    if css_alpha <= 0.040_45 {
        css_alpha / 12.92
    } else {
        ((css_alpha + 0.055) / 1.055).powf(2.4)
    }
}

/// Spacing scale (4 px grid).
pub mod space {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 20.0;
    pub const XXL: f32 = 24.0;
    pub const X3: f32 = 32.0;
}

pub mod radius {
    pub const TAG: f32 = 6.0;
    pub const CONTROL: f32 = 10.0;
    pub const CARD: f32 = 14.0;
    pub const PANEL: f32 = 20.0;
    pub const ROUND: f32 = 999.0;
}

/// Type scale in logical px.
pub mod size {
    pub const CAPTION: f32 = 12.0;
    pub const SMALL: f32 = 13.0;
    pub const BODY: f32 = 14.0;
    pub const TITLE: f32 = 16.0;
    pub const SECTION: f32 = 20.0;
    pub const NAMETAG: f32 = 18.0;
    pub const ICON: f32 = 18.0;
}

pub mod layout {
    pub const SIDEBAR_WIDTH: f32 = 240.0;
    pub const TOPBAR_HEIGHT: f32 = 64.0;
    pub const NEWS_WIDTH: f32 = 360.0;
    pub const NAV_ITEM_HEIGHT: f32 = 40.0;
    pub const PILL_HEIGHT: f32 = 36.0;
    pub const CHIP_HEIGHT: f32 = 40.0;
    pub const PLAY_HEIGHT: f32 = 52.0;
    /// iced buttons have no min-width; generous side padding gives the primary action presence.
    pub const PLAY_PADDING_X: f32 = 40.0;
    pub const FEATURE_IMAGE_HEIGHT: f32 = 172.0;
}

/// Motion tokens. Only opacity, colour and offset are animated.
pub mod motion {
    use super::Duration;
    pub const SLOW: Duration = Duration::from_millis(260);
    pub const TOAST: Duration = Duration::from_secs(4);
    /// Skeleton pulse period.
    pub const PULSE: Duration = Duration::from_millis(1400);
}

/// DM Sans (OFL): the UI font. Silkscreen (OFL): only for the Minecraft-style nametag.
pub const FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/DMSans.ttf");
pub const PIXEL_FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/Silkscreen-Regular.ttf");
pub const FONT: Font = Font::with_name("DM Sans");
pub const FONT_MEDIUM: Font = Font {
    weight: font::Weight::Medium,
    ..FONT
};
pub const FONT_SEMIBOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..FONT
};
pub const PIXEL_FONT: Font = Font::with_name("Silkscreen");

/// iced's own palette, so built-in widgets (scrollbars, tooltips) match without restyling.
pub fn iced_theme() -> Theme {
    Theme::custom(
        "Astra",
        iced::theme::Palette {
            background: color::BG_BASE,
            text: color::TEXT,
            primary: color::PRIMARY_TOP,
            success: color::OK,
            warning: color::WARN,
            danger: color::ERROR,
        },
    )
}

fn border(color: Color, radius: f32) -> Border {
    Border {
        color,
        width: 1.0,
        radius: radius.into(),
    }
}

/// E1: panels and cards resting on the stage.
fn shadow_e1() -> Shadow {
    Shadow {
        color: color::SHADOW,
        offset: Vector::new(0.0, 8.0),
        blur_radius: 24.0,
    }
}

/// E2: floating things (menus, toasts, hovered cards).
fn shadow_e2() -> Shadow {
    Shadow {
        color: color::SHADOW_STRONG,
        offset: Vector::new(0.0, 16.0),
        blur_radius: 40.0,
    }
}

fn is_hovered(status: button::Status) -> bool {
    matches!(status, button::Status::Hovered | button::Status::Pressed)
}

fn plain_button(
    text_color: Color,
    background: Option<Background>,
    border: Border,
) -> button::Style {
    button::Style {
        background,
        text_color,
        border,
        shadow: Shadow::default(),
        snap: true,
    }
}

// ---------- containers ----------

pub fn sidebar(_: &Theme) -> container::Style {
    container::Style {
        background: Some(color::SURFACE_SIDEBAR.into()),
        text_color: Some(color::TEXT),
        ..Default::default()
    }
}

pub fn glass_panel(_: &Theme) -> container::Style {
    container::Style {
        background: Some(color::GLASS.into()),
        border: border(color::STROKE_SUBTLE, radius::PANEL),
        shadow: shadow_e1(),
        ..Default::default()
    }
}

pub fn card(_: &Theme) -> container::Style {
    container::Style {
        background: Some(color::RAISED.into()),
        border: border(color::STROKE_SUBTLE, radius::CARD),
        ..Default::default()
    }
}

/// Toasts, menus, tooltips.
pub fn floating(_: &Theme) -> container::Style {
    container::Style {
        background: Some(color::RAISED.into()),
        border: border(color::STROKE_STRONG, radius::CARD),
        shadow: shadow_e2(),
        text_color: Some(color::TEXT),
        ..Default::default()
    }
}

pub fn tag(_: &Theme) -> container::Style {
    container::Style {
        background: Some(color::ACCENT_SOFT.into()),
        border: Border {
            radius: radius::TAG.into(),
            ..Default::default()
        },
        text_color: Some(color::ACCENT),
        ..Default::default()
    }
}

pub fn nametag(_: &Theme) -> container::Style {
    container::Style {
        background: Some(color::NAMETAG_PLATE.into()),
        border: border(color::STROKE_SUBTLE, radius::TAG),
        text_color: Some(Color::WHITE),
        ..Default::default()
    }
}

pub fn version_box(_: &Theme) -> container::Style {
    container::Style {
        border: border(color::STROKE_SUBTLE, radius::CONTROL),
        ..Default::default()
    }
}

/// Large icon tile of empty states.
pub fn icon_tile(_: &Theme) -> container::Style {
    container::Style {
        background: Some(color::GLASS.into()),
        border: border(color::STROKE_STRONG, radius::PANEL),
        shadow: shadow_e1(),
        ..Default::default()
    }
}

/// Round tinted badge behind a state icon.
pub fn icon_badge(tint: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(
            Color {
                a: linear_alpha(0.12),
                ..tint
            }
            .into(),
        ),
        border: Border {
            radius: radius::ROUND.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Non-interactive glass pill (activity, loading account).
pub fn glass_pill(_: &Theme) -> container::Style {
    container::Style {
        background: Some(color::GLASS.into()),
        border: border(color::STROKE_SUBTLE, radius::ROUND),
        ..Default::default()
    }
}

pub fn status_dot(tint: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(tint.into()),
        border: Border {
            radius: radius::ROUND.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn inline_error(_: &Theme) -> container::Style {
    container::Style {
        background: Some(color::ERROR_TINT.into()),
        border: border(color::ERROR_EDGE, radius::CONTROL),
        ..Default::default()
    }
}

/// `pulse` in 0..=1 brightens the placeholder (loading).
pub fn skeleton(pulse: f32, corner: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        // CSS 6 % white, breathing up to ~11 %.
        background: Some(
            Color::from_rgba(1.0, 1.0, 1.0, linear_alpha(0.06 * (1.0 + pulse))).into(),
        ),
        border: Border {
            radius: corner.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn thumb(top: Color, bottom: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(vertical_gradient(top, bottom)),
        border: border(color::STROKE_STRONG, radius::TAG),
        ..Default::default()
    }
}

/// Fades the bottom of a feature image into its card.
pub fn image_scrim(_: &Theme) -> container::Style {
    let g = gradient::Linear::new(Radians(std::f32::consts::PI))
        .add_stop(0.5, Color::TRANSPARENT)
        .add_stop(1.0, color::RAISED.scale_alpha(0.9));
    container::Style {
        background: Some(Background::Gradient(g.into())),
        ..Default::default()
    }
}

pub fn nav_indicator(_: &Theme) -> container::Style {
    container::Style {
        background: Some(color::ACCENT.into()),
        border: Border {
            radius: 2.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn hairline(_: &Theme) -> rule::Style {
    rule::Style {
        color: color::STROKE_SUBTLE,
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

pub fn vertical_gradient(top: Color, bottom: Color) -> Background {
    // In iced, an angle of PI runs from the top edge to the bottom edge.
    let g = gradient::Linear::new(Radians(std::f32::consts::PI))
        .add_stop(0.0, top)
        .add_stop(1.0, bottom);
    Background::Gradient(g.into())
}

// ---------- buttons ----------

pub fn nav_item(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = is_hovered(status);
        let background = if active {
            Some(color::ACCENT_SOFT.into())
        } else if hovered {
            Some(color::HOVER.into())
        } else {
            None
        };
        let text = if active || hovered {
            color::TEXT
        } else {
            color::TEXT_SECONDARY
        };
        plain_button(
            text,
            background,
            Border {
                radius: radius::CONTROL.into(),
                ..Default::default()
            },
        )
    }
}

/// The single primary action of a view.
pub fn primary(_: &Theme, status: button::Status) -> button::Style {
    let (glow_y, glow_blur, glow_alpha) = match status {
        button::Status::Hovered => (14.0, 34.0, 1.3),
        button::Status::Pressed => (6.0, 18.0, 0.8),
        button::Status::Active => (10.0, 28.0, 1.0),
        button::Status::Disabled => (0.0, 0.0, 0.0),
    };
    let disabled = status == button::Status::Disabled;
    let alpha = if disabled { 0.5 } else { 1.0 };
    button::Style {
        background: Some(vertical_gradient(
            color::PRIMARY_TOP.scale_alpha(alpha),
            color::PRIMARY_BOTTOM.scale_alpha(alpha),
        )),
        text_color: Color::WHITE.scale_alpha(if disabled { 0.7 } else { 1.0 }),
        border: Border {
            color: color::PRIMARY_EDGE,
            width: 1.0,
            radius: radius::CARD.into(),
        },
        shadow: Shadow {
            color: color::PRIMARY_GLOW.scale_alpha(glow_alpha),
            offset: Vector::new(0.0, glow_y),
            blur_radius: glow_blur,
        },
        snap: true,
    }
}

/// Outlined button for secondary actions ("Erneut versuchen").
pub fn secondary(_: &Theme, status: button::Status) -> button::Style {
    plain_button(
        color::TEXT,
        is_hovered(status).then_some(color::HOVER.into()),
        border(color::STROKE_STRONG, radius::CONTROL),
    )
}

/// Account chip and sign-in pill (rounded, glass).
pub fn chip(emphasis: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = is_hovered(status);
        let background = if emphasis && hovered {
            color::ACCENT_SOFT.scale_alpha(1.3)
        } else {
            color::GLASS
        };
        let stroke = if emphasis || hovered {
            color::STROKE_STRONG
        } else {
            color::STROKE_SUBTLE
        };
        plain_button(
            color::TEXT,
            Some(background.into()),
            border(stroke, radius::ROUND),
        )
    }
}

pub fn menu_item(_: &Theme, status: button::Status) -> button::Style {
    let hovered = is_hovered(status);
    plain_button(
        if hovered {
            color::TEXT
        } else {
            color::TEXT_SECONDARY
        },
        hovered.then_some(color::HOVER.into()),
        Border {
            radius: 8.0.into(),
            ..Default::default()
        },
    )
}

/// Feature news card: lifts on hover (stronger edge + E2 shadow).
pub fn news_card(_: &Theme, status: button::Status) -> button::Style {
    let hovered = is_hovered(status);
    button::Style {
        background: Some(color::RAISED.into()),
        text_color: color::TEXT,
        border: border(
            if hovered {
                color::STROKE_STRONG
            } else {
                color::STROKE_SUBTLE
            },
            radius::CARD,
        ),
        shadow: if hovered {
            shadow_e2()
        } else {
            Shadow::default()
        },
        snap: true,
    }
}

/// Compact news row: invisible until hovered.
pub fn news_row(_: &Theme, status: button::Status) -> button::Style {
    let hovered = is_hovered(status);
    plain_button(
        color::TEXT,
        hovered.then_some(color::RAISED.into()),
        border(
            if hovered {
                color::STROKE_SUBTLE
            } else {
                Color::TRANSPARENT
            },
            radius::CARD,
        ),
    )
}

// ---------- instances (Phase 7) ----------

/// Thumbnail gradient for an instance, stable per id (no user images yet).
pub fn instance_colors(id: &str) -> (Color, Color) {
    type Rgb = (u8, u8, u8);
    const PAIRS: [(Rgb, Rgb); 6] = [
        ((0x5B, 0x3F, 0xC4), (0x2F, 0xA5, 0x8F)),
        ((0xC5, 0x8F, 0x3A), (0x5B, 0x2F, 0x8F)),
        ((0x3F, 0x6F, 0xC4), (0x8B, 0x5C, 0xF6)),
        ((0x2F, 0x8F, 0x6B), (0x1E, 0x3A, 0x5C)),
        ((0x8B, 0x5C, 0xF6), (0xE8, 0xA0, 0xBF)),
        ((0x4C, 0x6E, 0x9E), (0x2A, 0x1B, 0x5C)),
    ];
    let hash = id
        .bytes()
        .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    let ((r1, g1, b1), (r2, g2, b2)) = PAIRS[hash as usize % PAIRS.len()];
    (Color::from_rgb8(r1, g1, b1), Color::from_rgb8(r2, g2, b2))
}

/// Dims the app behind a dialog.
pub fn scrim(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgba(0.02, 0.01, 0.04, 0.72).into()),
        ..Default::default()
    }
}

pub fn dialog(_: &Theme) -> container::Style {
    container::Style {
        background: Some(color::RAISED.into()),
        border: border(color::STROKE_STRONG, radius::PANEL),
        shadow: shadow_e2(),
        text_color: Some(color::TEXT),
        ..Default::default()
    }
}

/// Large selectable card (instance grid, creation choices, search results).
pub fn tile(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = is_hovered(status);
        button::Style {
            background: Some(
                if selected {
                    color::ACCENT_SOFT.scale_alpha(1.4)
                } else {
                    color::RAISED
                }
                .into(),
            ),
            text_color: color::TEXT,
            border: border(
                if selected {
                    color::ACCENT.scale_alpha(0.6)
                } else if hovered {
                    color::STROKE_STRONG
                } else {
                    color::STROKE_SUBTLE
                },
                radius::CARD,
            ),
            shadow: if hovered && !matches!(status, button::Status::Disabled) {
                shadow_e2()
            } else {
                Shadow::default()
            },
            snap: true,
        }
    }
}

/// Segmented control / tabs: the active segment is tinted, disabled ones are faded.
pub fn segment(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let disabled = matches!(status, button::Status::Disabled);
        let hovered = is_hovered(status);
        let text = if disabled {
            color::TEXT_MUTED.scale_alpha(0.55)
        } else if active || hovered {
            color::TEXT
        } else {
            color::TEXT_SECONDARY
        };
        let background = if active {
            Some(color::ACCENT_SOFT.scale_alpha(1.6).into())
        } else if hovered && !disabled {
            Some(color::HOVER.into())
        } else {
            None
        };
        plain_button(
            text,
            background,
            border(
                if active {
                    color::ACCENT.scale_alpha(0.5)
                } else {
                    Color::TRANSPARENT
                },
                radius::CONTROL,
            ),
        )
    }
}

/// Destructive action: outlined in the error tone, never a filled red button.
pub fn danger(_: &Theme, status: button::Status) -> button::Style {
    plain_button(
        color::ERROR,
        is_hovered(status).then_some(color::ERROR_TINT.into()),
        border(color::ERROR_EDGE, radius::CONTROL),
    )
}

/// Ghost icon button (close, back, overflow).
pub fn ghost(_: &Theme, status: button::Status) -> button::Style {
    let hovered = is_hovered(status);
    plain_button(
        if hovered {
            color::TEXT
        } else {
            color::TEXT_SECONDARY
        },
        hovered.then_some(color::HOVER.into()),
        Border {
            radius: radius::CONTROL.into(),
            ..Default::default()
        },
    )
}

pub fn input(_: &Theme, status: text_input::Status) -> text_input::Style {
    let focused = matches!(status, text_input::Status::Focused { .. });
    let hovered = matches!(
        status,
        text_input::Status::Hovered | text_input::Status::Focused { is_hovered: true }
    );
    text_input::Style {
        background: color::GLASS.into(),
        border: border(
            if focused {
                color::ACCENT.scale_alpha(0.7)
            } else if hovered {
                color::STROKE_STRONG
            } else {
                color::STROKE_SUBTLE
            },
            radius::CONTROL,
        ),
        icon: color::TEXT_MUTED,
        placeholder: color::TEXT_MUTED,
        value: color::TEXT,
        selection: color::ACCENT.scale_alpha(0.35),
    }
}

pub fn select(_: &Theme, status: pick_list::Status) -> pick_list::Style {
    let active = !matches!(status, pick_list::Status::Active);
    pick_list::Style {
        text_color: color::TEXT,
        placeholder_color: color::TEXT_MUTED,
        handle_color: color::TEXT_SECONDARY,
        background: color::GLASS.into(),
        border: border(
            if active {
                color::STROKE_STRONG
            } else {
                color::STROKE_SUBTLE
            },
            radius::CONTROL,
        ),
    }
}

pub fn select_menu(_: &Theme) -> menu::Style {
    menu::Style {
        background: color::RAISED.into(),
        border: border(color::STROKE_STRONG, radius::CONTROL),
        text_color: color::TEXT_SECONDARY,
        selected_text_color: color::TEXT,
        selected_background: color::ACCENT_SOFT.scale_alpha(1.6).into(),
        shadow: shadow_e2(),
    }
}

#[cfg(test)]
mod tests {
    use super::color::*;
    use iced::Color;

    /// WCAG 2.x relative luminance.
    fn luminance(c: Color) -> f32 {
        let ch = |v: f32| {
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
    }

    fn contrast(fg: Color, bg: Color) -> f32 {
        let (a, b) = (luminance(fg) + 0.05, luminance(bg) + 0.05);
        a.max(b) / a.min(b)
    }

    /// sRGB-space mix: how the CPU bakes the stage image (same maths as CSS).
    fn over_srgb(top: Color, bottom: Color) -> Color {
        let mix = |t: f32, b: f32| t * top.a + b * (1.0 - top.a);
        Color::from_rgb(
            mix(top.r, bottom.r),
            mix(top.g, bottom.g),
            mix(top.b, bottom.b),
        )
    }

    /// Linear-light mix: how iced/wgpu composites translucent widgets at runtime.
    fn over(top: Color, bottom: Color) -> Color {
        let to_lin = |v: f32| {
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let to_srgb = |v: f32| {
            if v <= 0.003_130_8 {
                v * 12.92
            } else {
                1.055 * v.powf(1.0 / 2.4) - 0.055
            }
        };
        let mix = |t: f32, b: f32| to_srgb(to_lin(t) * top.a + to_lin(b) * (1.0 - top.a));
        Color::from_rgb(
            mix(top.r, bottom.r),
            mix(top.g, bottom.g),
            mix(top.b, bottom.b),
        )
    }

    #[test]
    fn linear_overlay_tokens_match_their_css_intent() {
        // 6 % CSS white over the sidebar must land near the CSS result, not far brighter.
        let css = over_srgb(Color::from_rgba(1.0, 1.0, 1.0, 0.06), SURFACE_SIDEBAR);
        let gpu = over(STROKE_SUBTLE, SURFACE_SIDEBAR);
        assert!(
            (css.r - gpu.r).abs() < 0.02 && (css.g - gpu.g).abs() < 0.02,
            "{css:?} vs {gpu:?}"
        );
    }

    #[test]
    fn text_meets_wcag_aa_on_every_surface() {
        // Brightest stage spot = full stage light over the top colour (baked on the CPU).
        let stage_bright = over_srgb(STAGE_LIGHT, STAGE_TOP);
        let all = [TEXT, TEXT_SECONDARY, TEXT_MUTED, ACCENT];
        // Each surface is checked against the text colours actually used on it.
        // Rule: muted text never sits directly on the stage light (only on cards, glass, sidebar).
        let surfaces: [(&str, Color, &[Color]); 8] = [
            ("sidebar", SURFACE_SIDEBAR, &all),
            ("card", RAISED, &all),
            ("glass over bright stage", over(GLASS, stage_bright), &all),
            ("nav active", over(ACCENT_SOFT, SURFACE_SIDEBAR), &all),
            ("hover on card", over(HOVER, RAISED), &all),
            ("stage dark", STAGE_BOTTOM, &[TEXT, TEXT_SECONDARY, ACCENT]),
            (
                "stage bright",
                stage_bright,
                &[TEXT, TEXT_SECONDARY, ACCENT],
            ),
            (
                "inline error",
                over(ERROR_TINT, stage_bright),
                &[TEXT, TEXT_SECONDARY],
            ),
        ];
        for (name, bg, used) in surfaces {
            for &fg in used {
                let ratio = contrast(fg, bg);
                assert!(ratio >= 4.5, "{fg:?} on {name}: {ratio:.2} < 4.5");
            }
        }
    }

    #[test]
    fn muted_text_is_too_weak_for_the_bare_stage() {
        // Documents why the rule above exists; if this ever passes, the rule can go.
        assert!(contrast(TEXT_MUTED, over_srgb(STAGE_LIGHT, STAGE_TOP)) < 4.5);
    }

    #[test]
    fn white_on_primary_gradient_meets_wcag_aa() {
        for stop in [PRIMARY_TOP, PRIMARY_BOTTOM] {
            assert!(contrast(Color::WHITE, stop) >= 4.5);
        }
    }

    #[test]
    fn status_colours_are_readable() {
        for c in [OK, WARN, ERROR] {
            assert!(contrast(c, RAISED) >= 4.5);
        }
    }
}
