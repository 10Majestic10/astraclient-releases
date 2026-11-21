//! Application state, messages and the layout skeleton.
//! Rule: `update` and `view` never touch disk or network; I/O runs in `Task`s on the executor.

use astra_core::{Config, Paths};
use iced::widget::{button, column, container, row, space, text};
use iced::{Color, Element, Fill, Size, Subscription, Task, Theme, window};

use crate::route::Route;

// shortcut: placeholder colours only, Phase 3 replaces them with the theme module.
const BG: Color = Color::from_rgb8(0x0D, 0x0A, 0x18);
const PANEL: Color = Color::from_rgb8(0x16, 0x11, 0x28);
const BORDER: Color = Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.06);
const TEXT: Color = Color::from_rgb8(0xF5, 0xF3, 0xFF);
const MUTED: Color = Color::from_rgb8(0xB4, 0xA9, 0xD6);

const SIDEBAR_WIDTH: f32 = 220.0;
const TOPBAR_HEIGHT: f32 = 64.0;
const NEWS_WIDTH: f32 = 320.0;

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

    pub fn style(&self, _theme: &Theme) -> iced::theme::Style {
        iced::theme::Style {
            background_color: BG,
            text_color: TEXT,
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        row![
            self.sidebar(),
            column![self.topbar(), row![self.main_area(), self.news()]]
        ]
        .into()
    }

    fn sidebar(&self) -> Element<'_, Message> {
        let entry = |route: Route| {
            let style = if route == self.route {
                button::primary
            } else {
                button::text
            };
            button(text(route.label()))
                .width(Fill)
                .style(style)
                .on_press(Message::Navigate(route))
        };
        let main_entries = column(Route::MAIN.map(|r| entry(r).into())).spacing(4);

        panel(
            column![
                text("Astra Client").size(18),
                space::vertical().height(24),
                main_entries,
                space::vertical(),
                entry(Route::Settings),
            ]
            .padding(16),
        )
        .width(SIDEBAR_WIDTH)
        .height(Fill)
        .into()
    }

    fn topbar(&self) -> Element<'_, Message> {
        // Phase 7/8 fill these; until then only honest empty states, no invented data.
        panel(
            row![
                text("Keine Instanzen").color(MUTED),
                space::horizontal(),
                text("Nicht angemeldet").color(MUTED),
            ]
            .padding([0, 24]),
        )
        .width(Fill)
        .center_y(TOPBAR_HEIGHT)
        .into()
    }

    fn main_area(&self) -> Element<'_, Message> {
        let body = match self.route {
            Route::Profile => "Hier erscheint das 3D-Skin (Phase 5)",
            Route::Mods | Route::Skins | Route::Capes | Route::Settings => "Kommt bald",
        };
        container(
            column![text(self.route.label()).size(28), text(body).color(MUTED)]
                .spacing(8)
                .align_x(iced::Center),
        )
        .center(Fill)
        .into()
    }

    fn news(&self) -> Element<'_, Message> {
        panel(
            column![text("News").size(16), text("Noch keine News").color(MUTED)]
                .spacing(12)
                .padding(20),
        )
        .width(NEWS_WIDTH)
        .height(Fill)
        .into()
    }
}

fn panel<'a>(content: impl Into<Element<'a, Message>>) -> container::Container<'a, Message> {
    container(content).style(|_| container::Style {
        background: Some(PANEL.into()),
        border: iced::Border {
            color: BORDER,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    })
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
