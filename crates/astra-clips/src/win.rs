//! Small Win32 helpers: the game's window, the foreground process, key state, local time.

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, STILL_ACTIVE};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::BOOL;

/// The visible top-level window of `pid` (Minecraft has exactly one), as a raw handle.
pub fn game_window(pid: u32) -> Option<*mut std::ffi::c_void> {
    struct Search {
        pid: u32,
        found: Option<HWND>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: lparam is the &mut Search passed below, alive for the whole enumeration.
        let s = unsafe { &mut *(lparam.0 as *mut Search) };
        let mut owner = 0u32;
        let mut rect = Default::default();
        // SAFETY: plain queries on a window handle given to us by EnumWindows.
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut owner));
            if owner == s.pid
                && IsWindowVisible(hwnd).as_bool()
                && GetWindowRect(hwnd, &mut rect).is_ok()
                && rect.right - rect.left >= 64
                && rect.bottom - rect.top >= 64
            {
                s.found = Some(hwnd);
                return BOOL(0);
            }
        }
        BOOL(1)
    }
    let mut s = Search { pid, found: None };
    // SAFETY: the callback only touches `s` through the pointer we pass.
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(&raw mut s as isize));
    }
    s.found.map(|h| h.0)
}

/// The game picture inside a captured window frame: (x, y, width, height) of the client area
/// relative to the window's visible bounds (what Windows Graphics Capture delivers), so title
/// bar and borders of a windowed game are not in the clip.
pub fn client_crop(hwnd: *mut std::ffi::c_void) -> Option<(u32, u32, u32, u32)> {
    use windows::Win32::Foundation::{POINT, RECT};
    use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
    let hwnd = HWND(hwnd);
    let (mut frame, mut client, mut origin) = (RECT::default(), RECT::default(), POINT::default());
    // SAFETY: plain queries with properly sized out-parameters.
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut frame).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
        .ok()?;
        GetClientRect(hwnd, &mut client).ok()?;
        ClientToScreen(hwnd, &mut origin).ok().ok()?;
    }
    let x = (origin.x - frame.left).max(0) as u32;
    let y = (origin.y - frame.top).max(0) as u32;
    Some((
        x,
        y,
        client.right.max(0) as u32,
        client.bottom.max(0) as u32,
    ))
}

pub fn process_alive(pid: u32) -> bool {
    // SAFETY: handle closed below; query-only access.
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut code = 0u32;
        let ok = GetExitCodeProcess(h, &mut code).is_ok();
        let _ = CloseHandle(h);
        ok && code == STILL_ACTIVE.0 as u32
    }
}

/// Process owning the window in front (the hotkey only counts while the game is in front).
pub fn foreground_pid() -> Option<u32> {
    let mut pid = 0u32;
    // SAFETY: plain queries.
    unsafe {
        let w = GetForegroundWindow();
        if w.0.is_null() {
            return None;
        }
        GetWindowThreadProcessId(w, Some(&mut pid));
    }
    (pid != 0).then_some(pid)
}

pub fn key_down(vk: u16) -> bool {
    // SAFETY: reads the asynchronous key state; no side effects.
    (unsafe { GetAsyncKeyState(i32::from(vk)) } as u16 & 0x8000) != 0
}

/// Local date and time: year, month, day, hour, minute, second.
pub fn local_time() -> [u16; 6] {
    // SAFETY: returns a struct by value.
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond]
}

/// The system "done" sound – feedback for instances without the in-game notice.
pub fn beep() {
    // SAFETY: no pointers involved.
    unsafe {
        let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(
            windows::Win32::UI::WindowsAndMessaging::MB_OK,
        );
    }
}
