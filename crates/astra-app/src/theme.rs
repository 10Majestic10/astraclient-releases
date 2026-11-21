//! Astra design system: the only place colours, type, spacing and widget styles are defined.
//!
//! Direction (UI/UX Pro Max): Minimalism on a dark violet base. Calm surfaces, one accent,
//! no glow, no red. Every text colour is contrast-checked against its background in tests.

use iced::widget::{button, container, rule};
use iced::{Background, Border, Font, Radians, Shadow, Theme, font, gradient};

/// Colour tokens. Components use these names, never raw hex.
pub mod color {
    use iced::Color;

    const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color::from_rgb8(r, g, b)
    }

    /// Main stage gradient (top → bottom). The skin stands on this from Phase 5.
    pub const BG_TOP: Color = rgb(0x1B, 0x13, 0x36);
    pub const BG_BOTTOM: Color = rgb(0x0C, 0x09, 0x17);
    /// Sidebar.
    pub const SURFACE: Color = rgb(0x10, 0x0C, 0x1D);
    /// Cards on the stage.
    pub const SURFACE_RAISED: Color = rgb(0x1C, 0x16, 0x30);
    pub const HAIRLINE: Color = Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.07);

    pub const TEXT: Color = rgb(0xF3, 0xF0, 0xFF);
    pub const TEXT_SECONDARY: Color = rgb(0xB3, 0xA9, 0xD4);
    /// Captions and meta text; still AA (4.5:1) on every surface.
    pub const TEXT_MUTED: Color = rgb(0x8F, 0x85, 0xB3);

    /// Accent for text, indicators and icons on dark surfaces.
    pub const ACCENT: Color = rgb(0xA7, 0x8B, 0xFA);
    /// Filled primary action. White text on it passes AA, which #8B5CF6 would not.
    pub const PRIMARY: Color = rgb(0x7C, 0x3A, 0xED);

    pub const NAV_ACTIVE_BG: Color = Color::from_rgba8(0xA7, 0x8B, 0xFA, 0.11);
    pub const HOVER_BG: Color = Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.05);

    /// Status colours. Deliberately no red anywhere in the product.
    pub const DANGER: Color = rgb(0xE8, 0xA0, 0xBF);
    pub const SUCCESS: Color = rgb(0x86, 0xD9, 0xB9);
    pub const WARNING: Color = rgb(0xE9, 0xC7, 0x7B);
}

/// Spacing scale (4 px grid).
pub mod space {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
}

pub mod radius {
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
}

/// Type scale in logical px.
pub mod size {
    pub const CAPTION: f32 = 12.0;
    pub const BODY: f32 = 14.0;
    pub const TITLE: f32 = 16.0;
    pub const HEADING: f32 = 22.0;
}

pub mod layout {
    pub const SIDEBAR_WIDTH: f32 = 232.0;
    pub const TOPBAR_HEIGHT: f32 = 64.0;
    pub const NEWS_WIDTH: f32 = 340.0;
    pub const NAV_ITEM_HEIGHT: f32 = 40.0;
    pub const CARD_MAX_WIDTH: f32 = 420.0;
}

/// DM Sans (OFL), bundled so the app looks identical on every machine.
pub const FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/DMSans.ttf");
pub const FONT: Font = Font::with_name("DM Sans");
pub const FONT_MEDIUM: Font = Font {
    weight: font::Weight::Medium,
    ..FONT
};
pub const FONT_SEMIBOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..FONT
};

/// iced's own palette, so built-in widgets (scrollbars, inputs later) match without restyling.
pub fn iced_theme() -> Theme {
    Theme::custom(
        "Astra",
        iced::theme::Palette {
            background: color::BG_BOTTOM,
            text: color::TEXT,
            primary: color::PRIMARY,
            success: color::SUCCESS,
            warning: color::WARNING,
            danger: color::DANGER,
        },
    )
}

pub fn stage(_: &Theme) -> container::Style {
    // Slight diagonal so the light reads as coming from the top, behind the future skin.
    let gradient = gradient::Linear::new(Radians(std::f32::consts::PI * 0.92))
        .add_stop(0.0, color::BG_TOP)
        .add_stop(1.0, color::BG_BOTTOM);
    container::Style {
        background: Some(Background::Gradient(gradient.into())),
        text_color: Some(color::TEXT),
        ..Default::default()
    }
}

pub fn sidebar(_: &Theme) -> container::Style {
    container::Style {
        background: Some(color::SURFACE.into()),
        text_color: Some(color::TEXT),
        ..Default::default()
    }
}

pub fn card(_: &Theme) -> container::Style {
    container::Style {
        background: Some(color::SURFACE_RAISED.into()),
        border: Border {
            color: color::HAIRLINE,
            width: 1.0,
            radius: radius::MD.into(),
        },
        ..Default::default()
    }
}

/// Small rounded bar left of the active sidebar entry (colour is not the only cue: also weight + background).
pub fn nav_indicator(active: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: active.then_some(color::ACCENT.into()),
        border: Border {
            radius: 2.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn nav_item(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let background = if active {
            Some(color::NAV_ACTIVE_BG.into())
        } else if hovered {
            Some(color::HOVER_BG.into())
        } else {
            None
        };
        button::Style {
            background,
            text_color: if active || hovered {
                color::TEXT
            } else {
                color::TEXT_SECONDARY
            },
            border: Border {
                radius: radius::SM.into(),
                ..Default::default()
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn hairline(_: &Theme) -> rule::Style {
    rule::Style {
        color: color::HAIRLINE,
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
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

    /// Composites a translucent colour over an opaque one, as the GPU does.
    fn over(top: Color, bottom: Color) -> Color {
        let mix = |t: f32, b: f32| t * top.a + b * (1.0 - top.a);
        Color::from_rgb(
            mix(top.r, bottom.r),
            mix(top.g, bottom.g),
            mix(top.b, bottom.b),
        )
    }

    #[test]
    fn text_meets_wcag_aa_on_every_surface() {
        let surfaces = [
            ("sidebar", SURFACE),
            ("card", SURFACE_RAISED),
            ("stage top", BG_TOP),
            ("stage bottom", BG_BOTTOM),
            ("nav active", over(NAV_ACTIVE_BG, SURFACE)),
            ("nav hover", over(HOVER_BG, SURFACE)),
        ];
        for (name, bg) in surfaces {
            for (fg_name, fg, min) in [
                ("text", TEXT, 4.5),
                ("secondary", TEXT_SECONDARY, 4.5),
                ("muted", TEXT_MUTED, 4.5),
                ("accent", ACCENT, 4.5),
            ] {
                let ratio = contrast(fg, bg);
                assert!(ratio >= min, "{fg_name} on {name}: {ratio:.2} < {min}");
            }
        }
    }

    #[test]
    fn white_on_primary_meets_wcag_aa() {
        // The Phase 8 "Spielen" button puts white text on PRIMARY.
        assert!(contrast(Color::WHITE, PRIMARY) >= 4.5);
    }

    #[test]
    fn status_colours_are_readable() {
        for c in [DANGER, SUCCESS, WARNING] {
            assert!(contrast(c, SURFACE_RAISED) >= 4.5);
        }
    }
}
