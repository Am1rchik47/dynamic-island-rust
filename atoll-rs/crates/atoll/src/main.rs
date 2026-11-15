//! Atoll, a Dynamic Island-style island for Windows.
//!
//! The app keeps a small island at the top of the screen. It shows the time,
//! the weather, what is playing and what the AI agents are asking for; open
//! it and there are pages for everything else.
//!
//! Every part of the island is a module that can be switched off on its own:
//! at build time with a cargo feature, at run time in `features.toml`.

mod app;
mod draw;
mod modules;
mod ui;

use std::sync::{Arc, Mutex};

use atoll_core::models::Page;
use atoll_win::hotkey::Hotkey;
use atoll_win::tray::TrayEvent;
use atoll_win::window::{
    IslandWindow, WindowHandle, WM_CLIPBOARD_MSG, WM_HOTKEY_MSG, WM_TRAY, WM_TRAY_MENU,
};

use app::App;

/// The timer that asks the app to draw the next frame.
const TIMER_ID: usize = 1;
/// How often the app wakes up, in milliseconds.
const TICK_MS: u32 = 33;
/// The mouse left the window. The Windows crate does not have this one.
const WM_MOUSELEAVE: u32 = 0x02A3;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return;
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("Atoll {}", atoll_core::VERSION);
        return;
    }
    if args.iter().any(|a| a == "--features") {
        list_features();
        return;
    }

    // The core does not know about Windows, so it is told where the time zone
    // of the machine is. Without this the clock would show UTC.
    atoll_core::models::set_utc_offset_seconds(atoll_win::system::utc_offset_seconds());

    let app = Arc::new(Mutex::new(App::new()));
    // The window is made first, the message handler needs its handle.
    let handle: Arc<Mutex<Option<WindowHandle>>> = Arc::new(Mutex::new(None));

    let window = {
        let app = app.clone();
        let handle = handle.clone();
        IslandWindow::new(atoll_win::window::WindowInit {
            on_message: Box::new(move |hwnd, msg, wparam, lparam| {
                handle_message(&app, &handle, hwnd, msg, wparam, lparam)
            }),
        })
        .expect("the island window starts")
    };
    *handle.lock().unwrap_or_else(|e| e.into_inner()) = Some(window.handle());

    // The shortcuts.
    #[cfg(feature = "hotkeys")]
    for hotkey in [
        Hotkey::Toggle,
        Hotkey::Screenshot,
        Hotkey::Theme,
        Hotkey::Command,
    ] {
        if let Err(e) = atoll_win::hotkey::register(window.hwnd(), hotkey) {
            eprintln!(
                "[atoll] the shortcut {} could not be taken: {e}",
                atoll_win::hotkey::describe(hotkey)
            );
        }
    }

    // The icon in the notification area.
    #[cfg(feature = "tray")]
    let _tray = atoll_win::tray::TrayIcon::new(window.hwnd(), "Atoll").ok();

    // Show the island and put it back on top once. The z-order is kept by the
    // window style; raising it on every frame would cost a repaint each time.
    let hwnd = window.hwnd();
    window.handle().set_visible(true);
    window.handle().keep_topmost();

    // The first frame.
    {
        let mut guard = app.lock().unwrap_or_else(|e| e.into_inner());
        draw(&mut guard, &handle, hwnd);
    }
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::SetTimer(hwnd, TIMER_ID, TICK_MS, None);
    }

    // The message loop.
    //
    // GetMessageW hands back 0 for WM_QUIT and -1 when it failed. Testing the
    // result as a boolean keeps looping on the error, which is a way to spin
    // a whole core for ever; only a positive result means there is a message.
    unsafe {
        let mut message: windows::Win32::UI::WindowsAndMessaging::MSG = std::mem::zeroed();
        loop {
            let read =
                windows::Win32::UI::WindowsAndMessaging::GetMessageW(&mut message, None, 0, 0);
            if read.0 <= 0 {
                break;
            }
            let _ = windows::Win32::UI::WindowsAndMessaging::TranslateMessage(&message);
            let _ = windows::Win32::UI::WindowsAndMessaging::DispatchMessageW(&message);
        }
    }

    // The shortcuts belong to Windows again before the process goes away.
    #[cfg(feature = "hotkeys")]
    for hotkey in [
        Hotkey::Toggle,
        Hotkey::Screenshot,
        Hotkey::Theme,
        Hotkey::Command,
    ] {
        atoll_win::hotkey::unregister(hwnd, hotkey);
    }
}

/// Answer a message.
fn handle_message(
    app: &Arc<Mutex<App>>,
    handle: &Arc<Mutex<Option<WindowHandle>>>,
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::Foundation::LRESULT;
    use windows::Win32::UI::WindowsAndMessaging::*;

    unsafe {
        match msg {
            WM_TIMER if wparam.0 == TIMER_ID => {
                let mut guard = app.lock().unwrap_or_else(|e| e.into_inner());
                guard.tick();
                // The island is a clock: between the moments the user touches
                // it, one frame a second is enough. While the mouse is over it
                // the character moves, so every tick is drawn.
                if guard.state.hover || timer_draw_due() {
                    draw(&mut guard, handle, hwnd);
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let mut guard = app.lock().unwrap_or_else(|e| e.into_inner());
                windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(hwnd);
                guard.state.cursor = Some((lparam.0 as u16 as f32, (lparam.0 >> 16) as u16 as f32));
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let mut guard = app.lock().unwrap_or_else(|e| e.into_inner());
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                let x = lparam.0 as u16 as f32;
                let y = (lparam.0 >> 16) as u16 as f32;
                guard.on_click(x, y);
                draw(&mut guard, handle, hwnd);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let mut guard = app.lock().unwrap_or_else(|e| e.into_inner());
                let x = lparam.0 as u16 as f32;
                let y = (lparam.0 >> 16) as u16 as f32;
                guard.on_mouse_move(x, y);
                // Windows only sends the "the mouse left" message when the app
                // asks for it, and one request is enough for as long as the
                // pointer stays inside.
                if !guard.tracking_mouse {
                    guard.tracking_mouse = true;
                    use windows::Win32::UI::Input::KeyboardAndMouse::{
                        TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
                    };
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut track);
                }
                draw(&mut guard, handle, hwnd);
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                let mut guard = app.lock().unwrap_or_else(|e| e.into_inner());
                guard.tracking_mouse = false;
                guard.on_mouse_leave();
                draw(&mut guard, handle, hwnd);
                LRESULT(0)
            }
            WM_CHAR => {
                let mut guard = app.lock().unwrap_or_else(|e| e.into_inner());
                let ch = char::from_u32(wparam.0 as u32).unwrap_or('\0');
                if ch >= ' ' && !ch.is_control() && guard.on_char(ch) {
                    draw(&mut guard, handle, hwnd);
                }
                LRESULT(0)
            }
            WM_KEYDOWN => {
                let mut guard = app.lock().unwrap_or_else(|e| e.into_inner());
                // The command bar and the text field are both driven from here,
                // so the bar answers the arrow keys and Enter as well.
                if guard.on_key(wparam.0 as u16 as u32) {
                    draw(&mut guard, handle, hwnd);
                }
                LRESULT(0)
            }
            WM_HOTKEY | WM_HOTKEY_MSG => {
                if let Some(hotkey) = atoll_win::hotkey::from_id(wparam.0 as i32) {
                    let mut guard = app.lock().unwrap_or_else(|e| e.into_inner());
                    match hotkey {
                        Hotkey::Toggle => guard.do_action(app::Action::ToggleExpand),
                        Hotkey::Screenshot => guard.do_action(app::Action::Screenshot),
                        Hotkey::Theme => {
                            guard.settings.dark_theme = !guard.settings.dark_theme;
                            let _ = guard.settings.save();
                        }
                        Hotkey::Command => guard.do_action(app::Action::OpenCommandBar),
                    }
                    draw(&mut guard, handle, hwnd);
                }
                LRESULT(0)
            }
            WM_TRAY | WM_TRAY_MENU => {
                let event = if msg == WM_TRAY_MENU {
                    TrayEvent::Menu
                } else {
                    // The icon tells Windows that it uses version 4 of the
                    // callback: the event is in the low word of the message
                    // and the id of the icon in the high word.
                    let code = (lparam.0 as u32) & 0xFFFF;
                    match code {
                        WM_LBUTTONDBLCLK | WM_LBUTTONUP => TrayEvent::Click,
                        WM_RBUTTONUP | WM_CONTEXTMENU => TrayEvent::Menu,
                        _ => return LRESULT(0),
                    }
                };
                on_tray(app, handle, hwnd, event);
                LRESULT(0)
            }
            WM_CLIPBOARD_MSG => LRESULT(0),
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/// The icon in the notification area was clicked.
fn on_tray(
    app: &Arc<Mutex<App>>,
    handle: &Arc<Mutex<Option<WindowHandle>>>,
    hwnd: windows::Win32::Foundation::HWND,
    event: TrayEvent,
) {
    match event {
        TrayEvent::Click => {
            let mut guard = app.lock().unwrap_or_else(|e| e.into_inner());
            guard.do_action(app::Action::ToggleExpand);
            draw(&mut guard, handle, hwnd);
        }
        TrayEvent::Menu => {
            // The menu is a separate loop, so the lock must not be held while
            // it is open: the timer would wait for the very lock that is
            // taken.
            let (show, hide, settings, exit, visible) = {
                let guard = app.lock().unwrap_or_else(|e| e.into_inner());
                (
                    guard.loc.t("menu.show"),
                    guard.loc.t("menu.hide"),
                    guard.loc.t("menu.settings"),
                    guard.loc.t("menu.exit"),
                    guard.state.expanded,
                )
            };
            let items: [(u16, &str); 3] = [
                (1, if visible { hide.as_str() } else { show.as_str() }),
                (2, settings.as_str()),
                (3, exit.as_str()),
            ];
            if let Some(choice) = atoll_win::tray::TrayIcon::show_menu(hwnd, &items) {
                let mut guard = app.lock().unwrap_or_else(|e| e.into_inner());
                match choice {
                    1 => guard.do_action(app::Action::ToggleExpand),
                    2 => {
                        guard.do_action(app::Action::SetPage(Page::Settings));
                    }
                    3 => unsafe {
                        windows::Win32::UI::WindowsAndMessaging::PostQuitMessage(0);
                    },
                    _ => {}
                }
                draw(&mut guard, handle, hwnd);
            }
        }
    }
}

/// Draw the island and put it on the screen.
///
/// A frame that is the same as the one before is not pushed to Windows: the
/// tick runs many times a second and the island is still most of the time, so
/// pushing every frame would keep a core busy for nothing.
fn draw(
    app: &mut App,
    handle: &Arc<Mutex<Option<WindowHandle>>>,
    hwnd: windows::Win32::Foundation::HWND,
) {
    let (width, height) = island_size(app);
    let mut canvas = draw::Canvas::new(width as u32, height as u32);
    ui::draw(app, &mut canvas, width as u32, height as u32);
    let pixels = canvas.to_bgra();

    let (x, y) = island_position(app, width, height, hwnd);

    let mut last = LAST_FRAME.lock().unwrap_or_else(|e| e.into_inner());
    if last.0 == pixels && last.1 == x && last.2 == y {
        return;
    }
    // The buffer is reused, so an unchanged size does not allocate a new one
    // for every frame.
    last.0.clear();
    last.0.extend_from_slice(&pixels);
    last.1 = x;
    last.2 = y;

    let guard = handle.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(handle) = guard.as_ref() {
        let _ = handle.present(&pixels, width as u32, height as u32, x, y);
    }
}

/// The frame that is on the screen right now.
static LAST_FRAME: std::sync::Mutex<(Vec<u8>, i32, i32)> =
    std::sync::Mutex::new((Vec::new(), 0, 0));

/// Whether the timer is allowed to draw now.
///
/// The timer wakes up about thirty times a second, but nothing on the island
/// changes that often unless the mouse is over it: the clock, the timers and
/// the weather all move at a second or slower.
fn timer_draw_due() -> bool {
    static LAST_DRAW: std::sync::Mutex<Option<std::time::Instant>> =
        std::sync::Mutex::new(None);
    let mut last = LAST_DRAW.lock().unwrap_or_else(|e| e.into_inner());
    let now = std::time::Instant::now();
    match *last {
        Some(when) if now.duration_since(when) < std::time::Duration::from_millis(950) => false,
        _ => {
            *last = Some(now);
            true
        }
    }
}

/// How big the window is.
fn island_size(app: &App) -> (i32, i32) {
    if app.state.expanded {
        (
            (ui::PANEL_WIDTH + ui::MARGIN * 2.0) as i32,
            (ui::PANEL_HEIGHT + ui::MARGIN * 2.0) as i32,
        )
    } else {
        (470, (ui::COMPACT_HEIGHT + ui::MARGIN * 2.0) as i32)
    }
}

/// Where the island sits on the screen.
fn island_position(
    app: &App,
    width: i32,
    _height: i32,
    hwnd: windows::Win32::Foundation::HWND,
) -> (i32, i32) {
    let work = atoll_win::system::work_area(hwnd);
    let (left, top, right, _) = work.unwrap_or((0, 0, 1920, 1080));
    let center = app
        .settings
        .center_x
        .map(|x| x as i32)
        .unwrap_or_else(|| (left + right) / 2);
    let x = center - width / 2;
    let y = app
        .settings
        .top
        .map(|t| t as i32)
        .unwrap_or(top + ui::MARGIN as i32);
    (x, y)
}

/// Print the list of modules and whether they are in this build.
fn list_features() {
    println!("Atoll {} – modules", atoll_core::VERSION);
    println!();
    for id in atoll_core::features::FeatureId::ALL {
        println!(
            "  {:<14} {:<8} {}",
            id.as_str(),
            if ui::compiled_in(id) { "built in" } else { "absent" },
            id.cargo_feature()
        );
    }
}

/// The help text.
fn print_help() {
    println!(
        "Atoll {} – a Dynamic Island-style island for Windows\n\n\
         Usage:\n  \
         atoll                 start the island\n  \
         atoll --features      show the modules and whether they are in this build\n  \
         atoll --version       show the version\n  \
         atoll --help          this text\n\n\
         The modules are switched on and off in %APPDATA%\\Atoll\\features.toml.\n",
        atoll_core::VERSION
    );
}
