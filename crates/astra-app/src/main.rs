// Release builds are a GUI app (no console window); debug builds keep the console for output.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod route;
mod theme;

use astra_core::config::WindowConfig;
use astra_core::{Config, Paths};
use iced::{Size, window};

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
        ..Default::default()
    };

    iced::application(
        move || app::App::new(config.clone(), paths.clone()),
        app::App::update,
        app::App::view,
    )
    .title("Astra Client")
    .window(window)
    .exit_on_close_request(false)
    .font(theme::FONT_BYTES)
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
