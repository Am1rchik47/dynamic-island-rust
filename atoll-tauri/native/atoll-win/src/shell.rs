//! The native shell of the island: the tray icon and the global shortcuts.
//!
//! Tauri owns the visible window, so it cannot be the target of `WM_HOTKEY`
//! or of the tray callback without hooking its window procedure. Instead the
//! shell lives on a thread of its own with a hidden window of its own and a
//! plain message loop. What happens there is turned into [`ShellEvent`]s and
//! handed to one callback; the callback decides what the island does about it.
//!
//! The thread can be told, from anywhere, to show or hide the tray icon and to
//! take or give back the shortcuts, so the two switches of the settings page
//! work without a restart.

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DispatchMessageW, GetMessageW, PostMessageW, PostQuitMessage,
    RegisterWindowMessageW, TranslateMessage, MSG,
};

use crate::error::{Error, Result};
use crate::hotkey::{self, Hotkey};
use crate::tray::TrayIcon;
use crate::window::{IslandWindow, WindowInit, WM_TRAY};

/// `WM_HOTKEY`.
const MSG_HOTKEY: u32 = 0x0312;
/// `WM_LBUTTONUP`: the tray icon was clicked.
const MSG_LBUTTONUP: u32 = 0x0202;
/// `WM_CONTEXTMENU`: the tray icon was clicked with the right button.
const MSG_CONTEXTMENU: u32 = 0x007B;
/// `NIN_SELECT` and `NIN_KEYSELECT`: the icon was chosen, with a mouse or the
/// keyboard.
const MSG_SELECT: u32 = 0x0400;
const MSG_KEYSELECT: u32 = 0x0401;

/// Somebody asked the shell to change what it shows. `wparam` carries the
/// switches, see [`SWITCH_HOTKEYS`] and [`SWITCH_TRAY`].
const WM_SHELL_CONFIG: u32 = 0x8020;
/// Somebody asked the shell to stop.
const WM_SHELL_STOP: u32 = 0x8021;

const SWITCH_HOTKEYS: usize = 1;
const SWITCH_TRAY: usize = 2;

/// The two clicks of a tray icon can arrive twice for one press; a toggle
/// that follows another this fast is ignored.
const CLICK_GAP: Duration = Duration::from_millis(250);

/// The ids of the entries of the tray menu.
const MENU_TOGGLE: u16 = 1;
const MENU_SETTINGS: u16 = 2;
const MENU_EXIT: u16 = 3;

/// Something the user did that the island has to answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellEvent {
    /// Show or hide the island.
    Toggle,
    /// Open the island with the command bar ready.
    Command,
    /// Switch between the dark and the light theme.
    Theme,
    /// Take a picture of the screen.
    Screenshot,
    /// Open the settings page.
    Settings,
    /// Close the island for good.
    Exit,
}

/// The texts of the tray: the tooltip and the entries of the menu.
#[derive(Debug, Clone)]
pub struct ShellLabels {
    pub tip: String,
    pub hide: String,
    pub show: String,
    pub settings: String,
    pub exit: String,
}

/// A handle to the shell thread.
///
/// It only holds the window the thread listens on, and posting a message to a
/// window is allowed from every thread, so the handle can be shared freely.
pub struct Shell {
    hwnd: isize,
}

impl Shell {
    /// Start the thread.
    ///
    /// `visible` tells whether the island is on screen right now, so the menu
    /// can say "hide" or "show". `on_event` is called on the shell thread, so
    /// it must not block for long.
    pub fn start(
        labels: ShellLabels,
        hotkeys: bool,
        tray: bool,
        visible: impl Fn() -> bool + Send + 'static,
        on_event: impl Fn(ShellEvent) + Send + 'static,
    ) -> Result<Shell> {
        let (ready, answer) = mpsc::channel::<std::result::Result<isize, String>>();
        std::thread::Builder::new()
            .name("atoll-shell".into())
            .spawn(move || run(labels, hotkeys, tray, visible, on_event, ready))
            .map_err(|e| Error::new(format!("the shell thread did not start: {e}")))?;
        match answer.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(hwnd)) => Ok(Shell { hwnd }),
            Ok(Err(e)) => Err(Error::new(e)),
            Err(_) => Err(Error::new("the shell thread did not answer")),
        }
    }

    /// Show or hide the tray icon and take or give back the shortcuts.
    pub fn configure(&self, hotkeys: bool, tray: bool) {
        let mut bits = 0;
        if hotkeys {
            bits |= SWITCH_HOTKEYS;
        }
        if tray {
            bits |= SWITCH_TRAY;
        }
        self.post(WM_SHELL_CONFIG, bits);
    }

    /// Stop the thread. The icon and the shortcuts go away with it.
    pub fn stop(&self) {
        self.post(WM_SHELL_STOP, 0);
    }

    fn post(&self, message: u32, wparam: usize) {
        unsafe {
            let hwnd = HWND(self.hwnd as *mut c_void);
            let _ = PostMessageW(hwnd, message, WPARAM(wparam), LPARAM(0));
        }
    }
}

thread_local! {
    /// The tray icon. It is only touched by the shell thread, which is why it
    /// is not part of the window procedure's state: the icon is not `Send`.
    static TRAY: RefCell<Option<TrayIcon>> = RefCell::new(None);
    /// The shortcuts that Windows has given to the shell.
    static HELD: RefCell<Vec<Hotkey>> = RefCell::new(Vec::new());
}

/// The body of the shell thread.
fn run(
    labels: ShellLabels,
    hotkeys: bool,
    tray: bool,
    visible: impl Fn() -> bool + Send + 'static,
    on_event: impl Fn(ShellEvent) + Send + 'static,
    ready: mpsc::Sender<std::result::Result<isize, String>>,
) {
    // The shell comes back after Explorer restarts and the tray is empty.
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    let mut last_toggle: Option<Instant> = None;

    let init = WindowInit {
        on_message: Box::new(move |hwnd, msg, wparam, lparam| -> LRESULT {
            match msg {
                MSG_HOTKEY => {
                    if let Some(key) = hotkey::from_id(wparam.0 as i32) {
                        on_event(match key {
                            Hotkey::Toggle => ShellEvent::Toggle,
                            Hotkey::Screenshot => ShellEvent::Screenshot,
                            Hotkey::Theme => ShellEvent::Theme,
                            Hotkey::Command => ShellEvent::Command,
                        });
                    }
                    LRESULT(0)
                }
                WM_TRAY => {
                    match (lparam.0 & 0xFFFF) as u32 {
                        MSG_LBUTTONUP | MSG_SELECT | MSG_KEYSELECT => {
                            let now = Instant::now();
                            let again = last_toggle
                                .map(|at| now.duration_since(at) < CLICK_GAP)
                                .unwrap_or(false);
                            if !again {
                                last_toggle = Some(now);
                                on_event(ShellEvent::Toggle);
                            }
                        }
                        MSG_CONTEXTMENU => {
                            let toggle = if visible() {
                                &labels.hide
                            } else {
                                &labels.show
                            };
                            let items: [(u16, &str); 3] = [
                                (MENU_TOGGLE, toggle.as_str()),
                                (MENU_SETTINGS, labels.settings.as_str()),
                                (MENU_EXIT, labels.exit.as_str()),
                            ];
                            match TrayIcon::show_menu(hwnd, &items) {
                                Some(MENU_TOGGLE) => on_event(ShellEvent::Toggle),
                                Some(MENU_SETTINGS) => on_event(ShellEvent::Settings),
                                Some(MENU_EXIT) => on_event(ShellEvent::Exit),
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                    LRESULT(0)
                }
                WM_SHELL_CONFIG => {
                    apply(
                        hwnd,
                        &labels.tip,
                        wparam.0 & SWITCH_HOTKEYS != 0,
                        wparam.0 & SWITCH_TRAY != 0,
                    );
                    LRESULT(0)
                }
                WM_SHELL_STOP => {
                    apply(hwnd, &labels.tip, false, false);
                    unsafe { PostQuitMessage(0) };
                    LRESULT(0)
                }
                other if taskbar_created != 0 && other == taskbar_created => {
                    // Explorer started again: put the icon back if it was there.
                    let had_icon = TRAY.with(|tray| tray.borrow_mut().take().is_some());
                    if had_icon {
                        apply(hwnd, &labels.tip, false, true);
                    }
                    LRESULT(0)
                }
                _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
            }
        }),
    };

    let window = match IslandWindow::new(init) {
        Ok(window) => window,
        Err(e) => {
            let _ = ready.send(Err(e.to_string()));
            return;
        }
    };
    let hwnd = window.hwnd();

    // The first state of the switches. The tip is not at hand here, so the
    // same message the others use carries the request to the handler.
    unsafe {
        let mut bits = 0;
        if hotkeys {
            bits |= SWITCH_HOTKEYS;
        }
        if tray {
            bits |= SWITCH_TRAY;
        }
        let _ = PostMessageW(hwnd, WM_SHELL_CONFIG, WPARAM(bits), LPARAM(0));
    }
    let _ = ready.send(Ok(hwnd.0 as isize));

    // `GetMessageW` returns 0 for `WM_QUIT` and -1 when it fails.
    unsafe {
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }

    // The window goes first, the thread-local icon after it; both clean up in
    // their own `Drop`.
    drop(window);
    TRAY.with(|tray| tray.borrow_mut().take());
    HELD.with(|held| held.borrow_mut().clear());
}

/// Make the tray icon and the shortcuts match the switches.
fn apply(hwnd: HWND, tip: &str, hotkeys: bool, tray: bool) {
    // The tray icon.
    TRAY.with(|slot| {
        let mut slot = slot.borrow_mut();
        match (tray, slot.is_some()) {
            (true, false) => match TrayIcon::new(hwnd, tip) {
                Ok(icon) => *slot = Some(icon),
                Err(e) => eprintln!("[atoll] the tray icon could not be made: {e}"),
            },
            (false, true) => *slot = None,
            _ => {}
        }
    });

    // The shortcuts. A shortcut another program owns is skipped, and the rest
    // still work.
    HELD.with(|held| {
        let mut held = held.borrow_mut();
        if hotkeys {
            for key in Hotkey::ALL {
                if held.contains(&key) {
                    continue;
                }
                match hotkey::register(hwnd, key) {
                    Ok(()) => held.push(key),
                    Err(e) => eprintln!(
                        "[atoll] the shortcut {} is not available: {e}",
                        hotkey::describe(key)
                    ),
                }
            }
        } else {
            for key in held.drain(..) {
                hotkey::unregister(hwnd, key);
            }
        }
    });
}
