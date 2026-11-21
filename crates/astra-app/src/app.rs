//! Application state, messages and the screen layout.
//! Rule: `update` and `view` never touch disk or network; I/O runs in `Task`s on the executor.

use astra_core::{Config, Paths};
use iced::widget::{button, column, container, row, rule, space, text};
use iced::{Center, Element, Fill, Size, Subscription, Task, Theme, window};

use crate::route::Route;
use crate::theme::{self, color, layout, size, space as sp};

pub struct App {
    route: Route,
    config: Config,
    paths: Paths,
}

#[derive(Debug, Clone)]
pub enum Message {
    Navigate(Route),
    WindowResized(Size),
    CloseRequested,
    ConfigSaved(Result<(), String>),
}

impl App {
    pub fn new(config: Config, paths: Paths) -> Self {
        tracing::info!("ui booted");
        Self {
            route: Route::default(),
            config,
            paths,
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(route) => self.route = route,
            Message::WindowResized(size) => {
                self.config.window.width = size.width;
                self.config.window.height = size.height;
            }
            // Save settings off the UI thread, then exit. Exit even if saving failed.
            Message::CloseRequested => {
                tracing::info!("close requested, saving config");
                let (config, path) = (self.config.clone(), self.paths.config_file());
                return Task::perform(
                    async move { config.save(&path).map_err(|e| e.to_string()) },
                    Message::ConfigSaved,
                );
            }
            Message::ConfigSaved(result) => {
                if let Err(e) = result {
                    tracing::warn!("could not save config: {e}");
                }
                tracing::info!("exiting");
                return iced::exit();
            }
        }
        Task::none()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            window::resize_events().map(|(_, size)| Message::WindowResized(size)),
            window::close_requests().map(|_| Message::CloseRequested),
        ])
    }

    pub fn theme(&self) -> Theme {
        theme::iced_theme()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let stage = container(column![
            self.topbar(),
            rule::horizontal(1).style(theme::hairline),
            row![
                self.main_area(),
                rule::vertical(1).style(theme::hairline),
                self.news()
            ],
        ])
        .style(theme::stage)
        .width(Fill)
        .height(Fill);

        row![
            self.sidebar(),
            rule::vertical(1).style(theme::hairline),
            stage
        ]
        .into()
    }

    fn sidebar(&self) -> Element<'_, Message> {
        let main_entries = column(Route::MAIN.map(|r| self.nav_item(r))).spacing(sp::XS);

        container(
            column![
                // Phase 4 puts the white star logo left of this wordmark.
                container(
                    text("Astra Client")
                        .size(size::TITLE)
                        .font(theme::FONT_SEMIBOLD)
                )
                .center_y(layout::TOPBAR_HEIGHT - sp::LG)
                // Same inset as the nav buttons, so wordmark and entries share one left edge.
                .padding([0.0, sp::SM]),
                space::vertical().height(sp::LG),
                main_entries,
                space::vertical(),
                self.nav_item(Route::Settings),
            ]
            .padding([sp::SM, sp::LG]),
        )
        .style(theme::sidebar)
        .width(layout::SIDEBAR_WIDTH)
        .height(Fill)
        .into()
    }

    fn nav_item(&self, route: Route) -> Element<'_, Message> {
        let active = route == self.route;
        let indicator = container(space::horizontal())
            .width(3)
            .height(16)
            .style(theme::nav_indicator(active));
        let label = text(route.label()).size(size::BODY).font(if active {
            theme::FONT_SEMIBOLD
        } else {
            theme::FONT_MEDIUM
        });

        button(
            row![indicator, label]
                .spacing(sp::MD)
                .align_y(Center)
                .height(Fill),
        )
        .width(Fill)
        .height(layout::NAV_ITEM_HEIGHT)
        .padding([0.0, sp::SM])
        .style(theme::nav_item(active))
        .on_press(Message::Navigate(route))
        .into()
    }

    fn topbar(&self) -> Element<'_, Message> {
        // Phase 7/8 fill these; until then only honest empty states, no invented data.
        container(
            row![
                text("Keine Instanzen")
                    .size(size::BODY)
                    .color(color::TEXT_SECONDARY),
                space::horizontal(),
                text("Nicht angemeldet")
                    .size(size::BODY)
                    .color(color::TEXT_SECONDARY),
            ]
            .padding([0.0, sp::XL]),
        )
        .width(Fill)
        .center_y(layout::TOPBAR_HEIGHT)
        .into()
    }

    fn main_area(&self) -> Element<'_, Message> {
        container(coming_soon(self.route))
            .center(Fill)
            .padding(sp::XXL)
            .into()
    }

    fn news(&self) -> Element<'_, Message> {
        // Phase 9 loads real posts from the backend; this is the honest empty state.
        let empty = container(
            column![
                text("Noch keine News")
                    .size(size::BODY)
                    .font(theme::FONT_MEDIUM),
                text("Neuigkeiten zu Astra Client erscheinen hier.")
                    .size(size::CAPTION)
                    .color(color::TEXT_MUTED),
            ]
            .spacing(sp::XS),
        )
        .padding(sp::LG)
        .width(Fill)
        .style(theme::card);

        container(
            column![
                text("News").size(size::TITLE).font(theme::FONT_SEMIBOLD),
                empty
            ]
            .spacing(sp::LG),
        )
        .padding(sp::XL)
        .width(layout::NEWS_WIDTH)
        .height(Fill)
        .into()
    }
}

/// Placeholder for areas that do not exist yet: says what will come, invents nothing.
fn coming_soon(route: Route) -> Element<'static, Message> {
    container(
        column![
            text("Kommt bald")
                .size(size::CAPTION)
                .font(theme::FONT_MEDIUM)
                .color(color::ACCENT),
            text(route.label())
                .size(size::HEADING)
                .font(theme::FONT_SEMIBOLD),
            text(route.description())
                .size(size::BODY)
                .color(color::TEXT_SECONDARY)
                .center(),
        ]
        .spacing(sp::SM)
        .align_x(Center),
    )
    .padding(sp::XL)
    .max_width(layout::CARD_MAX_WIDTH)
    .style(theme::card)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let paths = Paths {
            root: std::env::temp_dir().join("astra-app-tests"),
        };
        App::new(Config::default(), paths)
    }

    #[test]
    fn starts_on_profile_and_navigates_to_every_route() {
        let mut app = app();
        assert_eq!(app.route, Route::Profile);
        for route in Route::MAIN.into_iter().chain([Route::Settings]) {
            let _ = app.update(Message::Navigate(route));
            assert_eq!(app.route, route);
        }
    }

    #[test]
    fn resize_is_remembered_for_saving() {
        let mut app = app();
        let _ = app.update(Message::WindowResized(Size::new(1500.0, 900.0)));
        assert_eq!(
            (app.config.window.width, app.config.window.height),
            (1500.0, 900.0)
        );
    }
}
