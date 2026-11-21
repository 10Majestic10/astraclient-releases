use std::io;
use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{Builder, Rotation};

/// Logs to `logs\astra.<date>.log` (daily, last 7 kept) on a background thread.
/// Keep the returned guard alive for the whole program, otherwise buffered lines are lost.
pub fn init(logs_dir: &Path) -> io::Result<WorkerGuard> {
    let appender = Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix("astra")
        .filename_suffix("log")
        .max_log_files(7)
        .build(logs_dir)
        .map_err(io::Error::other)?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO)
        .try_init()
        .map_err(io::Error::other)?;

    // Panics go to the log file too; without this a crash leaves no trace for the user to send us.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("panic: {info}");
        default_hook(info);
    }));
    Ok(guard)
}
