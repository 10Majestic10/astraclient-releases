//! One recording session per game start: finds the game window, keeps the replay buffer
//! running and saves a clip when the hotkey is pressed while the game is in front.
//!
//! Threads (none of them is the game's – the game only renders as usual):
//! - control: waits for the window, polls the hotkey, starts exports;
//! - capture (Windows Graphics Capture): copies at most `fps` frames per second to the encoder;
//! - encoder: BGRA → NV12 → H.264 → ring buffer;
//! - audio: the game process's sound → ring buffer;
//! - export (one per clip): AAC, MP4, sidecars – the buffer keeps recording meanwhile.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows_capture::capture::{Context, GraphicsCaptureApiHandler};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};
use windows_capture::window::Window;

use crate::buffer::Ring;
use crate::convert::{bgra_to_nv12, target_size, thumbnail};
use crate::library::{ClipMeta, new_clip_path, write_sidecars};
use crate::settings::ClipSettings;
use crate::video::{Encoder, EncoderConfig};

/// Safety net on top of the clip length (very high native resolutions).
const MAX_BUFFER_BYTES: usize = 512 << 20;

/// Where the clip comes from (shown in the gallery).
#[derive(Debug, Clone, Default)]
pub struct Source {
    pub instance: String,
    pub minecraft: String,
    pub loader: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The buffer runs (window found, encoder ready).
    Ready {
        seconds: u32,
        gpu: bool,
    },
    Saving,
    Saved {
        path: PathBuf,
        seconds: u32,
    },
    /// Short, readable reason; details are in the log.
    Failed(String),
}

type Notify = Arc<dyn Fn(Event) + Send + Sync>;

struct RawFrame {
    bgra: Vec<u8>,
    width: u32,
    height: u32,
    stride: usize,
    pts: i64,
}

/// State shared by the threads of one session.
struct Shared {
    ring: Mutex<Ring>,
    /// Latest small preview (RGB) for the clip's thumbnail.
    thumb: Mutex<Option<(u32, u32, Vec<u8>)>>,
    /// Encoder output size and frame rate of the current stream.
    format: Mutex<(u32, u32, u32)>,
    stop: AtomicBool,
    /// Set by [`Recorder::save_now`]; handled like a hotkey press.
    save_request: AtomicBool,
}

pub struct Recorder {
    shared: Arc<Shared>,
    control: Option<std::thread::JoinHandle<()>>,
}

impl Recorder {
    /// Starts the session for the game process `pid`. Returns immediately; the buffer starts
    /// as soon as the game window exists.
    pub fn start(
        pid: u32,
        settings: ClipSettings,
        source: Source,
        notify: impl Fn(Event) + Send + Sync + 'static,
    ) -> Self {
        let settings = settings.sanitized();
        let shared = Arc::new(Shared {
            ring: Mutex::new(Ring::new(settings.seconds, MAX_BUFFER_BYTES)),
            thumb: Mutex::new(None),
            format: Mutex::new((0, 0, settings.fps)),
            stop: AtomicBool::new(false),
            save_request: AtomicBool::new(false),
        });
        let notify: Notify = Arc::new(notify);
        let s = shared.clone();
        let control = std::thread::Builder::new()
            .name("astra-clips".into())
            .spawn(move || {
                if let Err(e) = control(pid, &settings, &source, &s, &notify) {
                    tracing::warn!("clips: recording stopped: {e}");
                    notify(Event::Failed(
                        "Astra Clips konnte die Aufnahme nicht starten.".into(),
                    ));
                }
            })
            .ok();
        Self { shared, control }
    }

    /// Saves a clip as if the hotkey had been pressed.
    pub fn save_now(&self) {
        self.shared.save_request.store(true, Ordering::Relaxed);
    }

    /// Bytes currently held by the buffer (for tests and diagnostics).
    pub fn buffered_bytes(&self) -> usize {
        self.shared.ring.lock().map_or(0, |r| r.bytes())
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.control.take() {
            let _ = t.join();
        }
    }
}

fn control(
    pid: u32,
    settings: &ClipSettings,
    source: &Source,
    shared: &Arc<Shared>,
    notify: &Notify,
) -> Result<(), String> {
    // The window appears a few seconds after the process starts (or never, if it crashes).
    let hwnd = loop {
        if shared.stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        if let Some(h) = crate::win::game_window(pid) {
            break h;
        }
        if !crate::win::process_alive(pid) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(500));
    };

    let (frames_tx, frames_rx) = sync_channel::<RawFrame>(2);
    let (pool_tx, pool_rx) = sync_channel::<Vec<u8>>(4);
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<bool, String>>();
    let enc_shared = shared.clone();
    let enc_settings = settings.clone();
    let encoder = std::thread::Builder::new()
        .name("astra-clips-encoder".into())
        .spawn(move || encode_loop(&enc_settings, &enc_shared, frames_rx, pool_tx, ready_tx))
        .map_err(|e| e.to_string())?;

    let flags = CaptureFlags {
        frames: frames_tx,
        pool: Mutex::new(pool_rx),
        interval: 10_000_000 / i64::from(settings.fps),
        stop: shared.clone(),
        hwnd: hwnd as isize,
    };
    let capture = CaptureHandler::start_free_threaded(Settings::new(
        Window::from_raw_hwnd(hwnd),
        CursorCaptureSettings::WithoutCursor,
        DrawBorderSettings::WithoutBorder,
        SecondaryWindowSettings::Default,
        MinimumUpdateIntervalSettings::Default,
        DirtyRegionSettings::Default,
        ColorFormat::Bgra8,
        flags,
    ))
    .map_err(|e| format!("capture: {e:?}"))?;

    let audio = settings.audio.then(|| {
        let s = shared.clone();
        std::thread::Builder::new()
            .name("astra-clips-audio".into())
            .spawn(move || {
                let (tx, rx) = std::sync::mpsc::channel();
                let stop = Arc::new(AtomicBool::new(false));
                let st = stop.clone();
                let s2 = s.clone();
                let feeder = std::thread::spawn(move || {
                    for chunk in rx {
                        if let Ok(mut r) = s.ring.lock() {
                            r.push_audio(chunk);
                        }
                    }
                });
                // Stops when the recorder stops (checked by the watcher below) or the game exits.
                let watcher = std::thread::spawn(move || {
                    while !s2.stop.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    st.store(true, Ordering::Relaxed);
                });
                if let Err(e) = crate::audio::capture(pid, stop, tx) {
                    tracing::warn!("clips: no game audio: {e}");
                }
                let _ = watcher.join();
                let _ = feeder.join();
            })
    });

    let gpu = match ready_rx.recv_timeout(Duration::from_secs(15)) {
        Ok(Ok(gpu)) => gpu,
        Ok(Err(e)) => {
            shared.stop.store(true, Ordering::Relaxed);
            let _ = capture.stop();
            let _ = encoder.join();
            return Err(e);
        }
        Err(_) => false, // no frame yet (window minimised); the encoder starts with the first one
    };
    notify(Event::Ready {
        seconds: settings.seconds,
        gpu,
    });

    let vk = settings.hotkey.vk();
    let mut was_down = true; // a key held while the game starts does not count
    let mut last_save = Instant::now() - Duration::from_secs(10);
    while !shared.stop.load(Ordering::Relaxed)
        && !capture.is_finished()
        && crate::win::process_alive(pid)
    {
        std::thread::sleep(Duration::from_millis(25));
        let down = crate::win::key_down(vk) && crate::win::foreground_pid() == Some(pid);
        let requested = shared.save_request.swap(false, Ordering::Relaxed);
        if (requested || down && !was_down) && last_save.elapsed() > Duration::from_millis(1500) {
            last_save = Instant::now();
            save(settings, source, shared, notify);
        }
        was_down = down;
    }
    shared.stop.store(true, Ordering::Relaxed);
    let _ = capture.stop();
    let _ = encoder.join();
    if let Some(Ok(a)) = audio {
        let _ = a.join();
    }
    Ok(())
}

/// Takes the last N seconds out of the buffer and writes the clip on its own thread.
fn save(settings: &ClipSettings, source: &Source, shared: &Arc<Shared>, notify: &Notify) {
    let snap = shared
        .ring
        .lock()
        .ok()
        .and_then(|r| r.snapshot(settings.seconds));
    let Some(snap) = snap else {
        notify(Event::Failed(
            "Noch nichts aufgenommen – spiel ein paar Sekunden und versuch es erneut.".into(),
        ));
        return;
    };
    notify(Event::Saving);
    let (width, height, fps) = shared.format.lock().map_or((0, 0, settings.fps), |f| *f);
    let thumb = shared.thumb.lock().ok().and_then(|t| t.clone());
    let root = settings.folder();
    let audio = settings.audio;
    let source = source.clone();
    let notify = notify.clone();
    let _ = std::thread::Builder::new()
        .name("astra-clips-export".into())
        .spawn(move || {
            let now = crate::win::local_time();
            let path = new_clip_path(&root, now);
            let result = (|| -> std::io::Result<u64> {
                std::fs::create_dir_all(path.parent().unwrap_or(&root))?;
                let aac = if audio && !snap.audio.is_empty() {
                    match crate::audio::encode_aac(&crate::export::pcm_for(&snap)) {
                        Ok(f) => Some(f),
                        Err(e) => {
                            tracing::warn!("clips: audio not encoded, clip without sound: {e}");
                            None
                        }
                    }
                } else {
                    None
                };
                let info =
                    crate::export::write_mp4(&path, &snap, width, height, fps, aac.as_deref())?;
                let meta = ClipMeta {
                    duration_ms: info.duration_ms,
                    width,
                    height,
                    fps,
                    audio: aac.is_some(),
                    instance: source.instance.clone(),
                    minecraft: source.minecraft.clone(),
                    loader: source.loader.clone(),
                    saved: format!(
                        "{:02}.{:02}.{} · {:02}:{:02}",
                        now[2], now[1], now[0], now[3], now[4]
                    ),
                };
                if let Err(e) = write_sidecars(
                    &root,
                    &path,
                    &meta,
                    thumb.as_ref().map(|(w, h, d)| (*w, *h, d.as_slice())),
                ) {
                    tracing::warn!("clips: no thumbnail/metadata for {}: {e}", path.display());
                }
                Ok(info.duration_ms)
            })();
            match result {
                Ok(ms) => {
                    tracing::info!("clips: saved {} ({} ms)", path.display(), ms);
                    notify(Event::Saved {
                        path,
                        seconds: ((ms + 500) / 1000) as u32,
                    });
                }
                Err(e) => {
                    tracing::warn!("clips: export failed: {e}");
                    notify(Event::Failed(describe(&e)));
                }
            }
        });
}

fn describe(e: &std::io::Error) -> String {
    match e.raw_os_error() {
        Some(112) | Some(39) => "Nicht genug Speicherplatz für den Clip.".into(),
        Some(5) => "Keine Schreibrechte im Clip-Ordner.".into(),
        Some(3) | Some(123) => "Der Clip-Ordner ist ungültig.".into(),
        _ if e.kind() == std::io::ErrorKind::PermissionDenied => {
            "Keine Schreibrechte im Clip-Ordner.".into()
        }
        _ => "Der Clip konnte nicht gespeichert werden.".into(),
    }
}

fn encode_loop(
    settings: &ClipSettings,
    shared: &Arc<Shared>,
    frames: Receiver<RawFrame>,
    pool: SyncSender<Vec<u8>>,
    ready: std::sync::mpsc::Sender<Result<bool, String>>,
) {
    if let Err(e) = crate::video::startup() {
        let _ = ready.send(Err(format!("Media Foundation: {e}")));
        return;
    }
    let mut encoder: Option<(Encoder, u32, u32, u32, u32)> = None; // encoder, window w/h, out w/h
    let mut ready = Some(ready);
    let mut nv12 = Vec::new();
    let mut packets = Vec::new();
    let mut last_thumb = Instant::now() - Duration::from_secs(5);
    let mut prefer_gpu = true;
    let frame_dur = 10_000_000 / i64::from(settings.fps);
    loop {
        let f = match frames.recv_timeout(Duration::from_millis(200)) {
            Ok(f) => f,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if shared.stop.load(Ordering::Relaxed) {
                    return;
                }
                continue;
            }
            Err(_) => return,
        };
        // Window resized (fullscreen, F11): new encoder, and the buffer starts over – one MP4
        // cannot change resolution midway.
        if encoder
            .as_ref()
            .is_none_or(|e| (e.1, e.2) != (f.width, f.height))
        {
            let (w, h) = target_size(f.width, f.height, settings.resolution.height());
            let cfg = EncoderConfig {
                width: w,
                height: h,
                fps: settings.fps,
                bitrate: settings.bitrate(w, h),
            };
            let made = Encoder::new(&cfg, prefer_gpu).or_else(|e| {
                tracing::info!("clips: GPU encoder failed ({e}), using the CPU encoder");
                prefer_gpu = false;
                Encoder::new(&cfg, false)
            });
            match made {
                Ok(e) => {
                    if let Ok(mut r) = shared.ring.lock() {
                        r.clear();
                    }
                    if let Ok(mut fmt) = shared.format.lock() {
                        *fmt = (w, h, settings.fps);
                    }
                    if let Some(tx) = ready.take() {
                        let _ = tx.send(Ok(e.hardware));
                    }
                    encoder = Some((e, f.width, f.height, w, h));
                }
                Err(e) => {
                    if let Some(tx) = ready.take() {
                        let _ = tx.send(Err(format!("no H.264 encoder: {e}")));
                    }
                    tracing::warn!("clips: no H.264 encoder: {e}");
                    return;
                }
            }
        }
        let Some((enc, _, _, w, h)) = encoder.as_mut() else {
            continue;
        };
        bgra_to_nv12(&f.bgra, f.width, f.height, f.stride, *w, *h, &mut nv12);
        if last_thumb.elapsed() > Duration::from_secs(1) {
            last_thumb = Instant::now();
            let t = thumbnail(&f.bgra, f.width, f.height, f.stride, 384);
            if let Ok(mut slot) = shared.thumb.lock() {
                *slot = Some(t);
            }
        }
        let _ = pool.try_send(f.bgra); // reuse the allocation for the next frame
        packets.clear();
        if let Err(e) = enc.encode(&nv12, f.pts, frame_dur, &mut packets) {
            tracing::warn!("clips: encoding failed: {e}");
            if enc.hardware {
                prefer_gpu = false;
                encoder = None; // retry this stream on the CPU encoder with the next frame
                continue;
            }
            return;
        }
        if let Ok(mut r) = shared.ring.lock() {
            if let (true, Some(s), Some(p)) = (r.sps.is_empty(), &enc.sps, &enc.pps) {
                r.sps = s.clone();
                r.pps = p.clone();
            }
            for p in packets.drain(..) {
                r.push_video(p);
            }
        }
    }
}

struct CaptureFlags {
    frames: SyncSender<RawFrame>,
    pool: Mutex<Receiver<Vec<u8>>>,
    interval: i64,
    stop: Arc<Shared>,
    hwnd: isize,
}

struct CaptureHandler {
    frames: SyncSender<RawFrame>,
    pool: Receiver<Vec<u8>>,
    interval: i64,
    last: i64,
    shared: Arc<Shared>,
    hwnd: isize,
    /// Client area inside the frame, refreshed now and then (the window may be resized).
    crop: Option<(u32, u32, u32, u32)>,
    crop_checked: i64,
}

impl GraphicsCaptureApiHandler for CaptureHandler {
    type Flags = CaptureFlags;
    type Error = String;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        let f = ctx.flags;
        let pool = f.pool.into_inner().map_err(|e| e.to_string())?;
        Ok(Self {
            frames: f.frames,
            pool,
            interval: f.interval,
            last: i64::MIN / 2,
            shared: f.stop,
            hwnd: f.hwnd,
            crop: None,
            crop_checked: i64::MIN / 2,
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        if self.shared.stop.load(Ordering::Relaxed) {
            control.stop();
            return Ok(());
        }
        let pts = frame.timestamp().map_err(|e| e.to_string())?.Duration;
        // The game may render 300 frames per second; the clip needs `fps`. Frames in between
        // are skipped before any copy is made.
        if pts - self.last < self.interval * 9 / 10 {
            return Ok(());
        }
        self.last = pts;
        let (fw, fh) = (frame.width(), frame.height());
        if pts - self.crop_checked > 5_000_000 {
            self.crop_checked = pts;
            self.crop = crate::win::client_crop(self.hwnd as *mut _);
        }
        // Client area clamped to the frame; the whole frame if that fails (e.g. fullscreen).
        let (x, y, width, height) = match self.crop {
            Some((x, y, w, h)) if x + 16 <= fw && y + 16 <= fh => {
                (x, y, w.min(fw - x), h.min(fh - y))
            }
            _ => (0, 0, fw, fh),
        };
        if width < 16 || height < 16 {
            return Ok(()); // minimised
        }
        let mut buffer = frame.buffer().map_err(|e| e.to_string())?;
        let pitch = buffer.row_pitch() as usize;
        let raw = buffer.as_raw_buffer();
        let stride = width as usize * 4;
        let mut bgra = self.pool.try_recv().unwrap_or_default();
        bgra.clear();
        for row in y..y + height {
            let start = row as usize * pitch + x as usize * 4;
            let Some(line) = raw.get(start..start + stride) else {
                break;
            };
            bgra.extend_from_slice(line);
        }
        if bgra.len() < stride * height as usize {
            return Ok(());
        }
        // Encoder busy: drop this frame rather than slow anything down.
        let _ = self.frames.try_send(RawFrame {
            bgra,
            width,
            height,
            stride,
            pts,
        });
        Ok(())
    }
}

pub use crate::win::local_time;

#[cfg(test)]
mod tests {
    use super::*;

    /// Records a real window of another process (a colour-changing form that plays sounds) and
    /// saves a clip, like the hotkey would. Needs a desktop: `cargo test -p astra-clips -- --ignored`.
    #[test]
    #[ignore]
    fn records_a_real_window_with_its_sound() {
        let script = "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form; \
            $f.Text = 'Astra Clips Test'; $f.Width = 960; $f.Height = 560; $f.TopMost = $true; \
            $t = New-Object Windows.Forms.Timer; $t.Interval = 40; $i = 0; \
            $t.Add_Tick({ $script:i++; $f.BackColor = [Drawing.Color]::FromArgb(($i*7)%255, ($i*3)%255, 120); \
              if ($i % 25 -eq 0) { [Media.SystemSounds]::Asterisk.Play() } }); \
            $t.Start(); $f.ShowDialog()";
        let mut game = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", script])
            .spawn()
            .unwrap();
        // ASTRA_CLIPS_TEST_DIR keeps the clips (to look at them, e.g. on the Clips page).
        let keep = std::env::var_os("ASTRA_CLIPS_TEST_DIR").map(PathBuf::from);
        let root = keep.clone().unwrap_or_else(|| {
            std::env::temp_dir().join(format!("astra-clips-rec-{}", std::process::id()))
        });
        if keep.is_none() {
            let _ = std::fs::remove_dir_all(&root);
        }
        let settings = ClipSettings {
            enabled: true,
            seconds: 5,
            folder: Some(root.clone()),
            ..Default::default()
        };
        let events = Arc::new(Mutex::new(Vec::new()));
        let ev = events.clone();
        let rec = Recorder::start(
            game.id(),
            settings,
            Source {
                instance: "Test".into(),
                ..Default::default()
            },
            move |e| {
                eprintln!("event: {e:?}");
                ev.lock().unwrap().push(e);
            },
        );
        std::thread::sleep(Duration::from_secs(9));
        let buffered = rec.buffered_bytes();
        rec.save_now();
        let deadline = Instant::now() + Duration::from_secs(20);
        while !events
            .lock()
            .unwrap()
            .iter()
            .any(|e| matches!(e, Event::Saved { .. } | Event::Failed(_)))
            && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(100));
        }
        drop(rec);
        let _ = game.kill();
        let _ = game.wait();
        let events = events.lock().unwrap().clone();
        assert!(
            matches!(events.first(), Some(Event::Ready { .. })),
            "{events:?}"
        );
        let Some(Event::Saved { path, seconds }) = events
            .iter()
            .find(|e| matches!(e, Event::Saved { .. }))
            .cloned()
        else {
            panic!("no clip: {events:?}");
        };
        assert!(
            buffered > 10_000 && buffered < 50 << 20,
            "buffer {buffered}"
        );
        assert!((5..=7).contains(&seconds), "{seconds}");
        let (duration, video, audio) = crate::export::tests::probe(&path);
        eprintln!(
            "clip {} : {duration} ms, {video} frames, {audio} audio samples",
            path.display()
        );
        assert!(video > 100, "{video}");
        assert!(audio > 0, "the form's sounds are in the clip");
        let clips = crate::library::scan(&root);
        let clip = clips.iter().find(|c| c.path == path).unwrap();
        assert!(
            clip.thumb.is_some()
                && clip
                    .meta
                    .as_ref()
                    .is_some_and(|m| m.instance == "Test" && m.audio)
        );
        if keep.is_none() {
            let _ = std::fs::remove_dir_all(&root);
        }
    }
}
