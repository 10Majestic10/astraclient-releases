//! Screen regions (DESIGN.md §10). Each takes only the data it shows; `App` owns state and wiring.
//! Pages: `start` (home + news), `profile` (instances), `coming_soon` for the rest.

pub mod news;
pub mod profile;
pub mod sidebar;
pub mod stage;
pub mod start;
pub mod topbar;

use iced::Element;

use crate::app::Message;
use crate::route::Route;
use crate::widget;

/// Areas that do not exist yet: say what will come, invent nothing.
pub fn coming_soon<'a>(route: Route) -> Element<'a, Message> {
    widget::empty_state(
        sidebar::route_icon(route),
        route.label(),
        route.description(),
        "In Entwicklung",
    )
}
