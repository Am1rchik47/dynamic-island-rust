//! Putting the island into Claude Code.
//!
//! Claude Code runs a script for its permission requests and for the moment
//! it stops. The island adds that script to `~/.claude/settings.json` and
//! takes it away again when the user disconnects. Only our own entries are
//! ever touched.

use std::path::PathBuf;

use serde_json::{json, Value};

use atoll_core::paths;

/// The script Claude Code runs.
const HOOK_SOURCE: &str = include_str!("../../../assets/claude-hook.ps1");

/// The name of the script, also the marker in the settings file.
const MARKER: &str = "claude-hook.ps1";

/// The events the island listens to.
const EVENTS: [&str; 3] = ["PermissionRequest", "Notification", "Stop"];

/// Where the script is installed.
pub fn script_path() -> PathBuf {
    paths::data_dir().join(MARKER)
}

/// Whether the hooks are installed.
pub fn is_installed() -> bool {
    let settings = paths::claude_settings_file();
    std::fs::read_to_string(settings)
        .map(|text| text.contains(MARKER))
        .unwrap_or(false)
}

/// Install the hooks.
pub fn install() -> Result<(), String> {
    let script = script_path();
    if let Some(parent) = script.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot create the folder: {e}"))?;
    }
    std::fs::write(&script, HOOK_SOURCE).map_err(|e| format!("cannot write the hook: {e}"))?;

    let settings = paths::claude_settings_file();
    let mut root = read_config(&settings);
    if !root.is_object() {
        root = json!({});
    }
    let hooks = root.as_object_mut().unwrap().entry("hooks").or_insert_with(|| json!({}));
    if !hooks.is_object() {
        *hooks = json!({});
    }

    let command = format!(
        "powershell -NoProfile -ExecutionPolicy Bypass -File \"{}\" {{EVENT}}",
        script.display()
    );

    for event in EVENTS {
        let list = hooks
            .as_object_mut()
            .unwrap()
            .entry(event)
            .or_insert_with(|| json!([]));
        if !list.is_array() {
            *list = json!([]);
        }
        let list = list.as_array_mut().unwrap();
        remove_ours(list);
        let timeout = if event == "PermissionRequest" { 120 } else { 10 };
        list.push(json!({
            "hooks": [{
                "type": "command",
                "command": command.replace("{EVENT}", event),
                "timeout": timeout,
            }]
        }));
    }

    write_config(&settings, &root)
}

/// Remove the hooks.
pub fn uninstall() -> Result<(), String> {
    let settings = paths::claude_settings_file();
    if !settings.exists() {
        return Ok(());
    }
    let mut root = read_config(&settings);
    if let Some(hooks) = root.get_mut("hooks").and_then(|h| h.as_object_mut()) {
        for event in EVENTS {
            if let Some(list) = hooks.get_mut(event).and_then(|l| l.as_array_mut()) {
                remove_ours(list);
                if list.is_empty() {
                    hooks.remove(event);
                }
            }
        }
        if hooks.is_empty() {
            root.as_object_mut().unwrap().remove("hooks");
        }
    }
    write_config(&settings, &root)
}

/// Take our entries out of a list.
fn remove_ours(list: &mut Vec<Value>) {
    list.retain(|item| !item.to_string().contains(MARKER));
}

/// Read the settings file. Comments and trailing commas are allowed.
fn read_config(path: &std::path::Path) -> Value {
    let Ok(text) = std::fs::read_to_string(path) else {
        return json!({});
    };
    serde_json::from_str::<Value>(&text).unwrap_or_else(|_| json!({}))
}

/// Write the settings file, keeping a copy of the old one.
fn write_config(path: &std::path::Path, root: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot create the folder: {e}"))?;
    }
    if path.exists() {
        let backup = path.with_extension("json.before-atoll");
        if !backup.exists() {
            let _ = std::fs::copy(path, backup);
        }
    }
    let text = serde_json::to_string_pretty(root).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
}
