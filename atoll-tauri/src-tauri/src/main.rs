//! The Tauri half of the island: the window, the position and the bridge.
//!
//! Everything that needs Windows lives here or in `native/`; the picture itself
//! is made by the Dioxus frontend in `../ui`, which is compiled to wasm and
//! loaded by the webview.
//!
//! The state of the island lives on a thread of its own, not in the Tauri
//! state: the media session is a COM object, and COM objects belong to the
//! thread that made them. The commands below talk to that thread over a
//! channel, which costs one send and one receive per snapshot.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod island;
mod modules;

use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;

use atoll_win::shell::{Shell, ShellEvent};
use island::{Action, Island, ShellView, Snapshot};
use tauri::window::{Color, Effect, EffectsBuilder};
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, RunEvent, WebviewWindow};

/// The size of the closed island.
const COMPACT: (f64, f64) = (470.0, 82.0);
/// The size of the open panel.
const EXPANDED: (f64, f64) = (454.0, 564.0);
/// The gap between the top of the screen and the island.
const TOP_GAP: f64 = 12.0;
/// How often the island thread moves the clock on its own, in milliseconds.
const TICK_MS: u64 = 50;
/// How long a command waits for the island thread, in seconds.
const ANSWER_TIMEOUT: u64 = 3;

/// A message to the island thread.
enum Request {
    /// Give me everything you have.
    Ask(Sender<Snapshot>),
    /// Do this, then give me everything you have.
    Act(Action, Sender<Snapshot>),
}

/// The handle of the island thread.
struct Engine {
    requests: Sender<Request>,
}

impl Engine {
    /// Start the island on its own thread.
    ///
    /// The thread gets the app so it can tell the window about the things that
    /// belong to the shell: the glass, the tray icon and the shortcuts.
    fn start(app: AppHandle) -> Engine {
        let (requests, inbox) = channel::<Request>();
        std::thread::Builder::new()
            .name("atoll-island".into())
            .spawn(move || run(inbox, app))
            .expect("the island thread starts");
        Engine { requests }
    }

    /// Ask the island what it looks like.
    fn snapshot(&self) -> Result<Snapshot, String> {
        let (reply, answer) = channel();
        self.requests
            .send(Request::Ask(reply))
            .map_err(|_| "the island thread is gone".to_string())?;
        answer
            .recv_timeout(Duration::from_secs(ANSWER_TIMEOUT))
            .map_err(|_| "the island did not answer".to_string())
    }

    /// Do something and hand back the result.
    fn act(&self, action: Action) -> Result<Snapshot, String> {
        let (reply, answer) = channel();
        self.requests
            .send(Request::Act(action, reply))
            .map_err(|_| "the island thread is gone".to_string())?;
        answer
            .recv_timeout(Duration::from_secs(ANSWER_TIMEOUT))
            .map_err(|_| "the island did not answer".to_string())
    }
}

/// The loop of the island thread.
fn run(inbox: Receiver<Request>, app: AppHandle) {
    let mut island = Island::new();
    let mut shown = island.shell_view();
    loop {
        match inbox.recv_timeout(Duration::from_millis(TICK_MS)) {
            Ok(Request::Ask(reply)) => {
                island.tick();
                let _ = reply.send(island.snapshot());
            }
            Ok(Request::Act(action, reply)) => {
                island.act(action);
                island.tick();
                // The settings may have changed what the shell has to show.
                let view = island.shell_view();
                if view != shown {
                    shown = view;
                    apply_shell(&app, view);
                }
                let _ = reply.send(island.snapshot());
            }
            Err(RecvTimeoutError::Timeout) => island.tick(),
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

/// Everything the frontend draws.
#[tauri::command]
fn island_state(engine: tauri::State<Engine>) -> Result<Snapshot, String> {
    engine.snapshot()
}

/// Do what the frontend asked for.
#[tauri::command]
fn island_act(engine: tauri::State<Engine>, action: Action) -> Result<Snapshot, String> {
    engine.act(action)
}

/// The frosted glass, as far as the window needs to remember it.
struct Glass {
    /// The glass is on.
    on: bool,
    /// The dark theme, which decides the tint of the blur.
    dark: bool,
    /// The rounded shape of the island inside the window, in CSS pixels, as
    /// the page reported it: `(x, y, width, height, radius)`.
    shape: Option<(f64, f64, f64, f64, f64)>,
}

/// The state of the glass, shared by the commands and the engine thread.
struct GlassState(Mutex<Glass>);

/// How opaque the colour under the page is. The page puts its own tint over
/// the blur, so this one only keeps the blur from going white or black.
const GLASS_ALPHA: u8 = 60;

/// Make the window match the glass: the blur behind it and its rounded shape.
///
/// It runs on the main thread, where the window handle is at hand without a
/// round trip.
fn apply_glass(window: &WebviewWindow, glass: &Glass) {
    let Ok(hwnd) = window.hwnd() else { return };
    let hwnd = hwnd.0 as isize;
    if glass.on {
        let (r, g, b) = if glass.dark { (12, 12, 16) } else { (250, 250, 252) };
        let effects = EffectsBuilder::new()
            .effect(Effect::Acrylic)
            .color(Color(r, g, b, GLASS_ALPHA))
            .build();
        let _ = window.set_effects(effects);
        clip_to_island(window, hwnd, glass.shape);
    } else {
        let _ = window.set_effects(None::<tauri::utils::config::WindowEffectsConfig>);
        atoll_win::glass::clear_clip(hwnd);
    }
}

/// Cut the window, blur included, down to the shape of the island.
fn clip_to_island(window: &WebviewWindow, hwnd: isize, shape: Option<(f64, f64, f64, f64, f64)>) {
    let Some((x, y, width, height, radius)) = shape else {
        return;
    };
    let scale = window.scale_factor().unwrap_or(1.0);
    let pixels = |css: f64| (css * scale).round() as i32;
    if let Err(e) = atoll_win::glass::clip_rounded(
        hwnd,
        pixels(x),
        pixels(y),
        pixels(width),
        pixels(height),
        pixels(radius),
    ) {
        eprintln!("[atoll] the glass could not be shaped: {e}");
    }
}

/// Make the glass, the tray icon and the shortcuts match what the settings say.
fn apply_shell(app: &AppHandle, view: ShellView) {
    if let Some(shell) = app.try_state::<Shell>() {
        shell.configure(view.hotkeys, view.tray);
    }
    // The window is touched on the main thread: the main thread may be waiting
    // for this very thread to answer a command, so waiting for it here could
    // block both until the command times out.
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(window) = handle.get_webview_window("island") else {
            return;
        };
        let state = handle.state::<GlassState>();
        let Ok(mut glass) = state.0.lock() else { return };
        glass.on = view.glass;
        glass.dark = view.dark;
        apply_glass(&window, &glass);
    });
}

/// The page tells the window where the island is, so the glass can follow.
#[tauri::command]
fn island_shape(
    window: WebviewWindow,
    glass: tauri::State<GlassState>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    radius: f64,
) -> Result<(), String> {
    let mut glass = glass.0.lock().map_err(|e| e.to_string())?;
    glass.shape = Some((x, y, width, height, radius));
    // Only the shape moved; the blur itself stays as it is.
    if glass.on {
        let hwnd = window.hwnd().map_err(|e| e.to_string())?;
        clip_to_island(&window, hwnd.0 as isize, glass.shape);
    }
    Ok(())
}

/// Do what a shortcut, the tray icon or its menu asked for.
///
/// It runs on the thread of the shell, which is not the main thread and not the
/// island's thread, so it may wait for both.
fn on_shell_event(app: &AppHandle, event: ShellEvent) {
    let Some(window) = app.get_webview_window("island") else {
        return;
    };
    let engine = app.state::<Engine>();
    match event {
        ShellEvent::Toggle => {
            if window.is_visible().unwrap_or(false) {
                let _ = window.hide();
            } else {
                let _ = window.show();
            }
        }
        ShellEvent::Command => {
            let _ = window.show();
            // The page sees the request in its next snapshot and opens itself.
            let _ = engine.act(Action::OpenCommand);
        }
        ShellEvent::Settings => {
            let _ = window.show();
            let _ = engine.act(Action::SetPage {
                page: "settings".into(),
            });
            let _ = engine.act(Action::OpenCommand);
        }
        ShellEvent::Theme => {
            let _ = engine.act(Action::ToggleTheme);
        }
        ShellEvent::Screenshot => {
            // The island would be in its own picture.
            let was_visible = window.is_visible().unwrap_or(false);
            if was_visible {
                let _ = window.hide();
                std::thread::sleep(Duration::from_millis(150));
            }
            let _ = engine.act(Action::Screenshot);
            if was_visible {
                let _ = window.show();
            }
        }
        ShellEvent::Exit => app.exit(0),
    }
}

/// Give the island the size it needs and put it in the middle of the top of
/// the screen.
///
/// The window is physically sized, so the position is worked out in physical
/// pixels as well: the monitor may be scaled differently from the island.
fn place(window: &WebviewWindow, expanded: bool) -> tauri::Result<()> {
    let (width, height) = if expanded { EXPANDED } else { COMPACT };
    window.set_size(LogicalSize::new(width, height))?;

    let scale = window.scale_factor()?;
    let monitor = match window.current_monitor()? {
        Some(monitor) => Some(monitor),
        None => window.primary_monitor()?,
    };
    if let Some(monitor) = monitor {
        let origin = monitor.position();
        let size = monitor.size();
        let physical_width = (width * scale).round() as i32;
        let x = origin.x + (size.width as i32 - physical_width) / 2;
        let y = origin.y + (TOP_GAP * scale).round() as i32;
        window.set_position(PhysicalPosition::new(x, y))?;
    }
    Ok(())
}

/// Open the panel.
#[tauri::command]
fn island_expand(window: WebviewWindow) -> Result<(), String> {
    place(&window, true).map_err(|e| e.to_string())?;
    // The command bar is a text field, so the keyboard has to come along.
    window.set_focus().map_err(|e| e.to_string())
}

/// Put the panel away.
#[tauri::command]
fn island_collapse(window: WebviewWindow) -> Result<(), String> {
    place(&window, false).map_err(|e| e.to_string())
}

fn main() {
    // The core does not know about Windows, so it is told where the time zone
    // of the machine is. Without this the clock would show UTC.
    atoll_core::models::set_utc_offset_seconds(atoll_win::system::utc_offset_seconds());

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            island_state,
            island_act,
            island_expand,
            island_collapse,
            island_shape
        ])
        .setup(|app| {
            let (view, labels) = island::initial_shell();
            app.manage(GlassState(Mutex::new(Glass {
                on: view.glass,
                dark: view.dark,
                shape: None,
            })));
            app.manage(Engine::start(app.handle().clone()));
            let window = app
                .get_webview_window("island")
                .expect("the island window is declared in tauri.conf.json");
            place(&window, false)?;

            // The tray icon and the shortcuts live on a thread of their own.
            let handle = app.handle().clone();
            let probe = window.clone();
            match Shell::start(
                labels,
                view.hotkeys,
                view.tray,
                move || probe.is_visible().unwrap_or(true),
                move |event| on_shell_event(&handle, event),
            ) {
                Ok(shell) => {
                    app.manage(shell);
                }
                Err(e) => eprintln!("[atoll] no tray icon and no shortcuts: {e}"),
            }

            if view.glass {
                let state = app.state::<GlassState>();
                if let Ok(glass) = state.0.lock() {
                    apply_glass(&window, &glass);
                }
            }
            window.show()?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the island could not start")
        .run(|app, event| {
            // Take the icon out of the tray before the process goes, or it stays
            // there until the mouse passes over it.
            if let RunEvent::Exit = event {
                if let Some(shell) = app.try_state::<Shell>() {
                    shell.stop();
                    std::thread::sleep(Duration::from_millis(80));
                }
            }
        });
}
