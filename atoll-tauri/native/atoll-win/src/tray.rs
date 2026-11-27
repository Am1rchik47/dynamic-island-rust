//! The icon in the notification area and the menu that opens on it.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_SETVERSION,
    NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, LoadIconW, PostMessageW,
    SetForegroundWindow, TrackPopupMenu, IDI_APPLICATION, MF_STRING,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
};

use crate::error::Result;

/// A click on the tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    /// The left button was pressed.
    Click,
    /// The right button was pressed; the menu is already open.
    Menu,
}

/// The island's icon in the notification area.
pub struct TrayIcon {
    data: NOTIFYICONDATAW,
    visible: bool,
}

impl TrayIcon {
    /// Put the icon into the notification area.
    pub fn new(hwnd: HWND, tip: &str) -> Result<TrayIcon> {
        unsafe {
            let instance = GetModuleHandleW(None)?;
            let mut data: NOTIFYICONDATAW = std::mem::zeroed();
            data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            data.hWnd = hwnd;
            data.uID = 1;
            data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            data.uCallbackMessage = crate::window::WM_TRAY;
            // The icon of the program itself, which the Tauri build puts in the
            // executable under this id; the stock icon when it is not there.
            data.hIcon = match LoadIconW(
                windows::Win32::Foundation::HINSTANCE::from(instance),
                IDI_APPLICATION,
            ) {
                Ok(icon) => icon,
                Err(_) => LoadIconW(None, IDI_APPLICATION)?,
            };
            let mut tip: Vec<u16> = tip.encode_utf16().collect();
            tip.push(0);
            let take = tip.len().min(data.szTip.len() - 1);
            data.szTip[..take].copy_from_slice(&tip[..take]);
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
            Ok(TrayIcon { data, visible: true })
        }
    }

    /// Whether the icon is currently shown.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Show or hide the icon without throwing it away.
    pub fn set_visible(&mut self, visible: bool) {
        if visible == self.visible {
            return;
        }
        unsafe {
            if visible {
                let _ = Shell_NotifyIconW(NIM_ADD, &self.data);
            } else {
                let _ = Shell_NotifyIconW(NIM_DELETE, &self.data);
            }
        }
        self.visible = visible;
    }

    /// Show a small menu under the mouse and return the chosen item.
    ///
    /// The items are `(id, text)` pairs; `None` means the user closed the menu.
    pub fn show_menu(owner: HWND, items: &[(u16, &str)]) -> Option<u16> {
        unsafe {
            let menu = CreatePopupMenu().ok()?;
            for (id, text) in items {
                let mut wide: Vec<u16> = text.encode_utf16().collect();
                wide.push(0);
                let _ = AppendMenuW(menu, MF_STRING, *id as usize, PCWSTR(wide.as_ptr()));
            }
            let mut point = POINT { x: 0, y: 0 };
            let _ = GetCursorPos(&mut point);
            // The menu closes as soon as the user clicks somewhere else, but
            // only when its owner is the foreground window. The window in
            // front is not necessarily ours, so the island is asked for.
            let _ = SetForegroundWindow(owner);
            let command = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
                point.x,
                point.y,
                0,
                owner,
                None,
            );
            let _ = DestroyMenu(menu);
            if command.0 == 0 {
                None
            } else {
                Some(command.0 as u16)
            }
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data);
        }
    }
}

/// Tell the window that the tray icon was clicked.
pub fn notify_click(hwnd: HWND, event: TrayEvent) {
    unsafe {
        let message = match event {
            TrayEvent::Click => crate::window::WM_TRAY,
            TrayEvent::Menu => crate::window::WM_TRAY_MENU,
        };
        let _ = PostMessageW(hwnd, message, WPARAM(0), LPARAM(0));
    }
}
