//! Global keyboard shortcuts.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT, VK_I, VK_R, VK_S, VK_SPACE, VK_T,
};

use crate::error::{win_err, Result};

/// The shortcuts the island listens to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hotkey {
    /// Show or hide the island.
    Toggle,
    /// Take a picture of part of the screen.
    Screenshot,
    /// Start or stop the screen recording.
    Record,
    /// Switch between the dark and the light theme.
    Theme,
    /// Open the command bar.
    Command,
}

/// The id each shortcut is registered under.
fn id(hotkey: Hotkey) -> i32 {
    match hotkey {
        Hotkey::Toggle => 1,
        Hotkey::Screenshot => 2,
        Hotkey::Record => 3,
        Hotkey::Theme => 4,
        Hotkey::Command => 5,
    }
}

/// The keys of a shortcut.
fn keys(hotkey: Hotkey) -> (HOT_KEY_MODIFIERS, u32) {
    let ctrl_alt = HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0 | MOD_NOREPEAT.0);
    match hotkey {
        Hotkey::Toggle => (ctrl_alt, VK_I.0 as u32),
        Hotkey::Screenshot => (ctrl_alt, VK_S.0 as u32),
        Hotkey::Record => (ctrl_alt, VK_R.0 as u32),
        Hotkey::Theme => (ctrl_alt, VK_T.0 as u32),
        Hotkey::Command => (HOT_KEY_MODIFIERS(MOD_ALT.0 | MOD_NOREPEAT.0), VK_SPACE.0 as u32),
    }
}

/// The shortcut that was pressed.
pub fn from_id(raw: i32) -> Option<Hotkey> {
    match raw {
        1 => Some(Hotkey::Toggle),
        2 => Some(Hotkey::Screenshot),
        3 => Some(Hotkey::Record),
        4 => Some(Hotkey::Theme),
        5 => Some(Hotkey::Command),
        _ => None,
    }
}

/// Take a shortcut away from Windows.
pub fn unregister(hwnd: HWND, hotkey: Hotkey) {
    unsafe {
        let _ = UnregisterHotKey(hwnd, id(hotkey));
    }
}

/// Ask Windows for a shortcut.
pub fn register(hwnd: HWND, hotkey: Hotkey) -> Result<()> {
    unsafe {
        let (mods, vk) = keys(hotkey);
        if RegisterHotKey(hwnd, id(hotkey), mods, vk).is_err() {
            return Err(win_err("RegisterHotKey"));
        }
    }
    Ok(())
}

/// The shortcut as it is written in the settings page.
pub fn describe(hotkey: Hotkey) -> &'static str {
    match hotkey {
        Hotkey::Toggle => "Ctrl+Alt+I",
        Hotkey::Screenshot => "Ctrl+Alt+S",
        Hotkey::Record => "Ctrl+Alt+R",
        Hotkey::Theme => "Ctrl+Alt+T",
        Hotkey::Command => "Alt+Space",
    }
}

/// Unused, but keeps the shift key in the import list for future shortcuts.
pub fn _shift() -> u32 {
    MOD_SHIFT.0
}
