//! Small Windows integrations. Each call is best-effort: failure only means default looks.
#![allow(unsafe_code)]

use iced::Color;

/// Colours the native title bar like the sidebar (DESIGN.md §9). Keeps Snap Layouts and
/// system buttons, which a frameless window would lose. Needs Windows 11 for the caption colour;
/// on Windows 10 only the dark mode attribute applies.
#[cfg(windows)]
pub fn style_title_bar(raw_window_id: u64, caption: Color, text: Color) {
    use std::ffi::c_void;
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
        DwmSetWindowAttribute,
    };

    let hwnd = raw_window_id as usize as *mut c_void;
    let set = |attribute: i32, value: u32| {
        // SAFETY: hwnd comes from winit for our own live window; value is a plain u32 on the stack.
        let hr = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                attribute as u32,
                (&raw const value).cast(),
                size_of::<u32>() as u32,
            )
        };
        if hr != 0 {
            tracing::debug!("DwmSetWindowAttribute({attribute}) failed: {hr:#x}");
        }
    };
    set(DWMWA_USE_IMMERSIVE_DARK_MODE, 1);
    set(DWMWA_CAPTION_COLOR, colorref(caption));
    set(DWMWA_BORDER_COLOR, colorref(caption));
    set(DWMWA_TEXT_COLOR, colorref(text));
}

#[cfg(not(windows))]
pub fn style_title_bar(_: u64, _: Color, _: Color) {}

/// Windows COLORREF is 0x00BBGGRR.
fn colorref(c: Color) -> u32 {
    let [r, g, b, _] = c.into_rgba8();
    u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16
}

/// Honours "Show animations in Windows" (Settings → Accessibility → Visual effects).
#[cfg(windows)]
pub fn system_animations_enabled() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut enabled: i32 = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL into the pointer we pass.
    let ok = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0)
    };
    ok == 0 || enabled != 0
}

#[cfg(not(windows))]
pub fn system_animations_enabled() -> bool {
    true
}

/// Installed RAM in MB, for the memory slider. `None` if Windows does not say.
#[cfg(windows)]
pub fn total_memory_mb() -> Option<u32> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `status` is a valid, correctly sized struct on our stack.
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    (ok != 0).then(|| u32::try_from(status.ullTotalPhys / (1024 * 1024)).unwrap_or(u32::MAX))
}

#[cfg(not(windows))]
pub fn total_memory_mb() -> Option<u32> {
    None
}

/// Opens an http(s) URL in the default browser. The URL is one argument, never shell-parsed.
pub fn open_url(url: &str) -> std::io::Result<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(std::io::Error::other("only web links are opened"));
    }
    std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn()
        .map(drop)
}

#[cfg(test)]
mod tests {
    #[test]
    fn colorref_is_bgr() {
        let c = iced::Color::from_rgb8(0x0F, 0x0B, 0x1C);
        assert_eq!(super::colorref(c), 0x001C0B0F);
    }
}
