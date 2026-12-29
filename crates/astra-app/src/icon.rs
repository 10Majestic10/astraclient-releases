//! Lucide icons (ISC, assets/icons/LICENSE-lucide.txt), one stroke width (1.75) everywhere,
//! tinted through design tokens. Plus the Astra star logo.

use iced::widget::{Svg, svg};
use iced::{Color, Theme};

macro_rules! icons {
    ($($name:ident => $file:literal),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Icon { $($name),* }

        impl Icon {
            fn bytes(self) -> &'static [u8] {
                match self {
                    $(Icon::$name => include_bytes!(concat!("../../../assets/icons/", $file, ".svg"))),*
                }
            }
        }
    };
}

icons! {
    House => "house",
    User => "user-round",
    Package => "package",
    Shirt => "shirt",
    Flag => "flag",
    Settings => "settings",
    Plus => "plus",
    Play => "play",
    ChevronDown => "chevron-down",
    LogIn => "log-in",
    LogOut => "log-out",
    Refresh => "refresh-cw",
    TriangleAlert => "triangle-alert",
    CircleAlert => "circle-alert",
    WifiOff => "wifi-off",
    Newspaper => "newspaper",
    X => "x",
    ArrowLeft => "arrow-left",
    FileText => "file-text",
    Search => "search",
    Download => "download",
    Trash => "trash-2",
    FolderOpen => "folder-open",
    FileUp => "file-up",
    Image => "image",
    Sparkles => "sparkles",
    Database => "database",
    Check => "check",
    Update => "circle-arrow-up",
    External => "external-link",
    Lock => "lock",
    Star => "star",
    StarFilled => "star-filled",
    Film => "film",
    Pencil => "pencil",
}

pub fn icon<'a>(icon: Icon, size: f32, color: Color) -> Svg<'a, Theme> {
    svg(svg::Handle::from_memory(icon.bytes()))
        .width(size)
        .height(size)
        .style(move |_, _| svg::Style { color: Some(color) })
}

/// Four-point star: the Astra mark (own artwork).
const LOGO: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#fff" d="M12 1.5C12.55 7.1 16.9 11.45 22.5 12 16.9 12.55 12.55 16.9 12 22.5 11.45 16.9 7.1 12.55 1.5 12 7.1 11.45 11.45 7.1 12 1.5Z"/></svg>"##;

pub fn logo<'a>(size: f32) -> Svg<'a, Theme> {
    svg(svg::Handle::from_memory(LOGO)).width(size).height(size)
}
