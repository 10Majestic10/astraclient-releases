// Release builds are a GUI app (no console window); debug builds keep the console for output.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod capes;
mod clips;
mod icon;
mod instances;
mod model;
mod mods;
mod platform;
mod route;
mod shortcuts;
mod skin;
mod skins;
mod theme;
mod view;
mod widget;

use astra_core::config::WindowConfig;
use astra_core::{Config, Paths};
use iced::{Size, window};
use model::Model;

fn main() -> iced::Result {
    use_dx12();

    let paths = Paths::from_env().expect("LOCALAPPDATA is always set on Windows");
    let _log_guard = astra_core::logging::init(&paths.logs_dir())
        .inspect_err(|e| eprintln!("file logging disabled: {e}"))
        .ok();
    tracing::info!("Astra Client {} starting", env!("CARGO_PKG_VERSION"));

    // Read before the window exists: its size comes from here. Tiny file, so this is fine pre-UI.
    let config = Config::load(&paths.config_file());
    let window = window::Settings {
        size: Size::new(config.window.width, config.window.height),
        min_size: Some(Size::new(WindowConfig::MIN_WIDTH, WindowConfig::MIN_HEIGHT)),
        position: window::Position::Centered,
        // The white Astra star (same artwork as the .exe icon).
        icon: window::icon::from_rgba(
            include_bytes!("../../../assets/app/astra-64.rgba").to_vec(),
            64,
            64,
        )
        .ok(),
        ..Default::default()
    };

    // Design preview of not-yet-built states with labelled sample data:
    // ASTRA_PREVIEW=<signed|loading|error|real>[@<page>], e.g. "signed@profile".
    let preview = std::env::var("ASTRA_PREVIEW").unwrap_or_default();
    let (state, page) = preview.split_once('@').unwrap_or((&preview, ""));
    // Sample data never touches the real account.
    let preview_model = Model::preview(state);
    let live = preview_model.is_none();
    let model = preview_model.unwrap_or_default();
    let route = route::Route::from_label(page).unwrap_or_default();

    iced::application(
        move || app::App::new(config.clone(), paths.clone(), model.clone(), route, live),
        app::App::update,
        app::App::view,
    )
    .title("Astra Client")
    .window(window)
    .exit_on_close_request(false)
    .font(theme::FONT_BYTES)
    .font(theme::PIXEL_FONT_BYTES)
    .default_font(theme::FONT)
    .theme(app::App::theme)
    .subscription(app::App::subscription)
    .run()
}

/// DX12 uses about half the RAM of wgpu's automatic choice (spikes/iced-shader/NOTES.md).
/// An explicit `WGPU_BACKEND` from the environment still wins, e.g. for debugging.
fn use_dx12() {
    if std::env::var_os("WGPU_BACKEND").is_none() {
        // SAFETY: called first thing in main, before any other thread exists.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("WGPU_BACKEND", "dx12");
        }
    }
}
