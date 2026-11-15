//! The Tauri half of the island: the window, the position and the bridge.
//!
//! Everything that needs Windows lives here. The picture itself is made by the
//! Dioxus frontend in `../ui`, which is compiled to wasm and loaded by the
//! webview.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use tauri::{LogicalSize, Manager, PhysicalPosition, WebviewWindow};

/// The size of the closed island.
const COMPACT: (f64, f64) = (470.0, 82.0);
/// The size of the open panel, the same the drawn island uses.
const EXPANDED: (f64, f64) = (454.0, 564.0);
/// The gap between the top of the screen and the island.
const TOP_GAP: f64 = 12.0;

/// What the frontend asks for when it wants to show who it is.
#[derive(Serialize)]
struct IslandInfo {
    version: String,
    backend: String,
    ui: String,
    host: String,
    arch: String,
}

/// The versions of the two halves and the machine they run on.
#[tauri::command]
fn island_info() -> IslandInfo {
    IslandInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        backend: "Tauri 2".to_string(),
        ui: "Dioxus 0.7".to_string(),
        host: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "this PC".to_string()),
        arch: std::env::consts::ARCH.to_string(),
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
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            island_info,
            island_expand,
            island_collapse
        ])
        .setup(|app| {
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
