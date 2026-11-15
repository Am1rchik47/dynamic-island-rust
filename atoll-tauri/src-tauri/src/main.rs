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
use std::time::Duration;

use island::{Action, Island, Snapshot};
use tauri::{LogicalSize, Manager, PhysicalPosition, WebviewWindow};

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
    fn start() -> Engine {
        let (requests, inbox) = channel::<Request>();
        std::thread::Builder::new()
            .name("atoll-island".into())
            .spawn(move || run(inbox))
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
fn run(inbox: Receiver<Request>) {
    let mut island = Island::new();
    loop {
        match inbox.recv_timeout(Duration::from_millis(TICK_MS)) {
            Ok(Request::Ask(reply)) => {
                island.tick();
                let _ = reply.send(island.snapshot());
            }
            Ok(Request::Act(action, reply)) => {
                island.act(action);
                island.tick();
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
            island_collapse
        ])
        .setup(|app| {
            app.manage(Engine::start());
            let window = app
                .get_webview_window("island")
                .expect("the island window is declared in tauri.conf.json");
            place(&window, false)?;
            window.show()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the island could not start");
}
