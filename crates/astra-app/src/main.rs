// Release builds are a GUI app (no console window); debug builds keep the console for output.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod route;

use astra_core::{Config, Paths};

fn main() -> iced::Result {
    use_dx12();

    let paths = Paths::from_env().expect("LOCALAPPDATA is always set on Windows");
    let _log_guard = astra_core::logging::init(&paths.logs_dir())
        .inspect_err(|e| eprintln!("file logging disabled: {e}"))
        .ok();
    tracing::info!("Astra Client {} starting", env!("CARGO_PKG_VERSION"));

    // Read before the window exists: its size comes from here. Tiny file, so this is fine pre-UI.
    let config = Config::load(&paths.config_file());
    let size = (config.window.width, config.window.height);

    iced::application(
        move || app::App::new(config.clone(), paths.clone()),
        app::App::update,
        app::App::view,
    )
    .title("Astra Client")
    .window_size(size)
    .centered()
    .exit_on_close_request(false)
    .subscription(app::App::subscription)
    .style(app::App::style)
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
