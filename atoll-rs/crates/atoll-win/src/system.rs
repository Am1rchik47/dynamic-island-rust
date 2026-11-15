//! Everything the island needs to know about the machine it runs on: the
//! clipboard, the battery, the screen, the cursor, the time zone and the
//! language of Windows.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HGLOBAL, POINT, RECT, SYSTEMTIME};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
use windows::Win32::System::Threading::{
    CreateProcessW, CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, PROCESS_INFORMATION,
    STARTUPINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowRect, GetWindowTextW,
};

use crate::error::Result;

/// The text on the clipboard, if there is any.
pub fn clipboard_text() -> Option<String> {
    unsafe {
        if OpenClipboard(None).is_err() {
            return None;
        }
        // The clipboard is one lock for the whole desktop, so it has to be
        // released on every way out. An early return here would leave it open
        // for ever and the history would never see another change.
        let text = GetClipboardData(CF_UNICODETEXT.0 as u32)
            .ok()
            .and_then(|handle| read_global_string(handle));
        let _ = CloseClipboard();
        text
    }
}

/// Put text on the clipboard.
pub fn set_clipboard_text(text: &str) -> Result<()> {
    unsafe {
        if OpenClipboard(None).is_err() {
            return Err(crate::error::win_err("OpenClipboard"));
        }
        let _ = EmptyClipboard();
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        wide.push(0);
        let bytes = wide.len() * std::mem::size_of::<u16>();
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes)?;
        let ptr = GlobalLock(handle);
        if ptr.is_null() {
            let _ = CloseHandle(HANDLE(handle.0));
            let _ = CloseClipboard();
            return Err(crate::error::win_err("GlobalLock"));
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr as *mut u16, wide.len());
        let _ = GlobalUnlock(handle);
        // The clipboard owns the memory now.
        if SetClipboardData(CF_UNICODETEXT.0 as u32, HANDLE(handle.0)).is_err() {
            let _ = CloseHandle(HANDLE(handle.0));
            let _ = CloseClipboard();
            return Err(crate::error::win_err("SetClipboardData"));
        }
        let _ = CloseClipboard();
        Ok(())
    }
}

/// Read a wide string out of a global memory block.
unsafe fn read_global_string(handle: HANDLE) -> Option<String> {
    let ptr = GlobalLock(HGLOBAL(handle.0));
    if ptr.is_null() {
        return None;
    }
    let mut len = 0usize;
    let base = ptr as *const u16;
    while *base.add(len) != 0 {
        len += 1;
    }
    let slice = std::slice::from_raw_parts(base, len);
    let text = String::from_utf16_lossy(slice);
    let _ = GlobalUnlock(HGLOBAL(handle.0));
    Some(text)
}

/// The battery state: charge in percent and whether the machine is plugged in.
pub fn battery() -> Option<(f32, bool)> {
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut status).is_err() {
            return None;
        }
        if status.BatteryFlag == 255 {
            return None; // no battery at all
        }
        let charging = status.BatteryFlag & 8 != 0;
        Some((status.BatteryLifePercent as f32, charging))
    }
}

/// The offset of the local time zone from UTC, in seconds.
///
/// The offset is worked out from the two clocks of Windows: the local time and
/// the UTC time. That way the summer time is counted in without any rules.
pub fn utc_offset_seconds() -> i64 {
    unsafe {
        let local = GetLocalTime();
        let utc = GetSystemTime();
        seconds_of_day(&local) - seconds_of_day(&utc)
    }
}

/// A point in time as the number of seconds since the epoch.
fn seconds_of_day(time: &SYSTEMTIME) -> i64 {
    let days = days_from_civil(time.wYear as i64, time.wMonth as u32, time.wDay as u32);
    days * 86_400 + time.wHour as i64 * 3_600 + time.wMinute as i64 * 60 + time.wSecond as i64
}

/// The number of days between the epoch and a date (Howard Hinnant's method).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month = month as i64;
    let day = day as i64;
    let day_of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The current local date and time.
pub fn local_time() -> SYSTEMTIME {
    unsafe { GetLocalTime() }
}

/// The language Windows shows its own interface in, as a two letter code.
pub fn user_language() -> String {
    unsafe {
        let lang = windows::Win32::Globalization::GetUserDefaultUILanguage();
        let mut buf = [0u16; 8];
        let n = windows::Win32::Globalization::LCIDToLocaleName(
            lang as u32,
            Some(&mut buf),
            windows::Win32::Globalization::LOCALE_ALLOW_NEUTRAL_NAMES,
        );
        if n > 0 {
            let text = String::from_utf16_lossy(&buf[..n as usize]);
            let code = text.split(['-', '_']).next().unwrap_or("en").to_lowercase();
            if !code.is_empty() {
                return code;
            }
        }
        "en".to_string()
    }
}

/// Where the mouse is.
pub fn cursor_pos() -> Option<(i32, i32)> {
    unsafe {
        let mut p = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut p).is_ok() {
            Some((p.x, p.y))
        } else {
            None
        }
    }
}

/// The work area of the monitor the island sits on: left, top, right, bottom.
pub fn work_area(hwnd: windows::Win32::Foundation::HWND) -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor.0.is_null() {
            return None;
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return None;
        }
        Some((
            info.rcWork.left,
            info.rcWork.top,
            info.rcWork.right,
            info.rcWork.bottom,
        ))
    }
}

/// The class name of a window, for example `ApplicationFrameWindow`.
pub fn class_name(hwnd: windows::Win32::Foundation::HWND) -> String {
    unsafe {
        let mut buf = [0u16; 256];
        let n = GetClassNameW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

/// The title of a window.
pub fn window_title(hwnd: windows::Win32::Foundation::HWND) -> String {
    unsafe {
        let mut buf = [0u16; 512];
        let n = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

/// Whether a game or a video covers the whole screen.
///
/// The island uses this to get out of the way. Exclusive fullscreen cannot be
/// drawn over at all, so there the island simply hides itself.
pub fn is_fullscreen_active(ours: windows::Win32::Foundation::HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == ours {
            return false;
        }
        let cls = class_name(fg);
        // The shell and the taskbar are never a game.
        if matches!(
            cls.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow"
        ) {
            return false;
        }
        let fg_monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let our_monitor = MonitorFromWindow(ours, MONITOR_DEFAULTTONEAREST);
        if fg_monitor != our_monitor {
            return false;
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if !GetMonitorInfoW(fg_monitor, &mut info).as_bool() {
            return false;
        }
        let mut r: RECT = std::mem::zeroed();
        if GetWindowRect(fg, &mut r).is_err() {
            return false;
        }
        r.left <= info.rcMonitor.left
            && r.top <= info.rcMonitor.top
            && r.right >= info.rcMonitor.right
            && r.bottom >= info.rcMonitor.bottom
    }
}

/// How long the user has not touched the mouse or the keyboard.
pub fn idle_seconds() -> f64 {
    unsafe {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut info).as_bool() {
            let now = GetTickCount();
            now.saturating_sub(info.dwTime) as f64 / 1000.0
        } else {
            0.0
        }
    }
}

#[repr(C)]
#[allow(non_snake_case)]
struct LASTINPUTINFO {
    cbSize: u32,
    dwTime: u32,
}

unsafe extern "system" {
    #[link_name = "GetLastInputInfo"]
    fn GetLastInputInfo(plii: *mut LASTINPUTINFO) -> windows::Win32::Foundation::BOOL;
    #[link_name = "GetTickCount"]
    fn GetTickCount() -> u32;
}

/// Open a link in the user's browser, but only if it is really a web link.
pub fn open_link(url: &str) -> bool {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return false;
    }
    let mut wide: Vec<u16> = url.encode_utf16().collect();
    wide.push(0);
    unsafe {
        let result = windows::Win32::UI::Shell::ShellExecuteW(
            None,
            PCWSTR::null(),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        );
        !result.0.is_null()
    }
}

/// Start a program with its arguments, without a console window.
pub fn run_detached(program: &str, args: &str) -> bool {
    let mut cmd: Vec<u16> = format!("\"{}\" {}", program, args).encode_utf16().collect();
    cmd.push(0);
    unsafe {
        let mut startup: STARTUPINFOW = std::mem::zeroed();
        startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        let mut info: PROCESS_INFORMATION = std::mem::zeroed();
        let ok = CreateProcessW(
            None,
            windows::core::PWSTR(cmd.as_mut_ptr()),
            None,
            None,
            false,
            CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT,
            None,
            None,
            &mut startup,
            &mut info,
        );
        if ok.is_ok() {
            let _ = CloseHandle(info.hProcess);
            let _ = CloseHandle(info.hThread);
            true
        } else {
            false
        }
    }
}
