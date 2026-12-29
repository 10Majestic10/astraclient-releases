//! Keyboard control (Phase 4): every page and the skin turn work without a mouse.
//!
//! | Keys                  | Action                         |
//! |-----------------------|--------------------------------|
//! | Strg+1 … Strg+7       | open page in sidebar order     |
//! | Strg+Tab / +Umschalt  | next / previous page           |
//! | ← / →                 | turn the skin (on Start)       |
//! | Esc                   | close menu or message          |
//!
//! iced 0.14 buttons cannot take keyboard focus, so global shortcuts are the keyboard path.

use iced::keyboard::{Key, Modifiers, key::Named};

use crate::route::Route;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shortcut {
    Go(Route),
    Next,
    Previous,
    /// Turn the skin by one step: -1 = left, +1 = right.
    Turn(f32),
    Escape,
}

/// All pages in sidebar order (top entries, then Settings at the bottom).
pub const PAGES: [Route; 7] = [
    Route::Start,
    Route::Profile,
    Route::Mods,
    Route::Skins,
    Route::Capes,
    Route::Clips,
    Route::Settings,
];

pub fn shortcut(key: &Key, modifiers: Modifiers) -> Option<Shortcut> {
    match key {
        Key::Named(Named::Tab) if modifiers.control() => Some(if modifiers.shift() {
            Shortcut::Previous
        } else {
            Shortcut::Next
        }),
        Key::Named(Named::ArrowLeft) if modifiers.is_empty() => Some(Shortcut::Turn(-1.0)),
        Key::Named(Named::ArrowRight) if modifiers.is_empty() => Some(Shortcut::Turn(1.0)),
        Key::Named(Named::Escape) => Some(Shortcut::Escape),
        Key::Character(c) if modifiers.control() && !modifiers.alt() => c
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|i| PAGES.get(i).copied())
            .map(Shortcut::Go),
        _ => None,
    }
}

/// Next or previous page, wrapping around.
pub fn step(from: Route, forward: bool) -> Route {
    let i = PAGES.iter().position(|&r| r == from).unwrap_or(0);
    let n = PAGES.len();
    PAGES[if forward {
        (i + 1) % n
    } else {
        (i + n - 1) % n
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(s: &str) -> Key {
        Key::Character(s.into())
    }

    #[test]
    fn ctrl_digits_open_pages_in_sidebar_order() {
        for (i, route) in PAGES.into_iter().enumerate() {
            let key = ch(&(i + 1).to_string());
            assert_eq!(shortcut(&key, Modifiers::CTRL), Some(Shortcut::Go(route)));
        }
        assert_eq!(shortcut(&ch("8"), Modifiers::CTRL), None);
        assert_eq!(shortcut(&ch("0"), Modifiers::CTRL), None);
        assert_eq!(
            shortcut(&ch("1"), Modifiers::empty()),
            None,
            "plain digits stay free for typing"
        );
    }

    #[test]
    fn ctrl_tab_cycles_and_wraps() {
        let tab = Key::Named(Named::Tab);
        assert_eq!(shortcut(&tab, Modifiers::CTRL), Some(Shortcut::Next));
        assert_eq!(
            shortcut(&tab, Modifiers::CTRL | Modifiers::SHIFT),
            Some(Shortcut::Previous)
        );
        assert_eq!(step(Route::Settings, true), Route::Start);
        assert_eq!(step(Route::Start, false), Route::Settings);
        assert_eq!(step(Route::Profile, true), Route::Mods);
    }

    #[test]
    fn arrows_turn_only_without_modifiers() {
        assert_eq!(
            shortcut(&Key::Named(Named::ArrowLeft), Modifiers::empty()),
            Some(Shortcut::Turn(-1.0))
        );
        assert_eq!(
            shortcut(&Key::Named(Named::ArrowRight), Modifiers::SHIFT),
            None
        );
    }

    #[test]
    fn pages_match_the_sidebar() {
        assert_eq!(&PAGES[..6], &Route::MAIN);
    }
}
