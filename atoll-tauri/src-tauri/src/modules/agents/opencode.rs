//! Putting the island into OpenCode.
//!
//! The island ships a small plugin for OpenCode. The plugin lives in the
//! user's OpenCode folder and is registered in `opencode.json`. Nothing else
//! in that file is touched, and removing the plugin removes only our entry.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use atoll_core::paths;

/// The plugin source, built into the app.
const PLUGIN_SOURCE: &str = include_str!("../../../assets/opencode-plugin.ts");

/// The name of the plugin folder.
const PLUGIN_DIR: &str = "atoll";

/// The marker that tells us our entry is in the file.
const MARKER: &str = "atoll-island-plugin";

/// Where the plugin is installed.
pub fn plugin_dir() -> PathBuf {
    paths::opencode_dir().join("plugins").join(PLUGIN_DIR)
}

/// The file with the plugin.
pub fn plugin_file() -> PathBuf {
    plugin_dir().join("index.ts")
}

/// Whether the plugin is installed.
pub fn is_installed() -> bool {
    plugin_file().exists() && config_has_plugin()
}

/// Install the plugin and register it in `opencode.json`.
pub fn install() -> Result<PathBuf, String> {
    let dir = plugin_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let file = plugin_file();
    std::fs::write(&file, PLUGIN_SOURCE).map_err(|e| format!("cannot write the plugin: {e}"))?;

    let config = paths::opencode_config_file();
    let mut root = read_config(&config);
    if !root.is_object() {
        root = json!({});
    }
    if root.get("$schema").is_none() {
        root.as_object_mut()
            .unwrap()
            .insert("$schema".into(), json!("https://opencode.ai/config.json"));
    }

    // The plugin is loaded by its path, so it works from any project.
    let entry = plugin_dir().to_string_lossy().replace('\\', "/");
    let plugins = root
        .as_object_mut()
        .unwrap()
        .entry("plugins")
        .or_insert_with(|| json!([]));
    if !plugins.is_array() {
        *plugins = json!([]);
    }
    let list = plugins.as_array_mut().unwrap();
    let already = list
        .iter()
        .any(|item| item.as_str().map(|s| s.contains(PLUGIN_DIR)).unwrap_or(false));
    if !already {
        list.push(json!(entry));
    }
    write_config(&config, &root)?;
    Ok(file)
}

/// Remove the plugin and our entry in `opencode.json`.
pub fn uninstall() -> Result<(), String> {
    let file = plugin_file();
    if file.exists() {
        std::fs::remove_file(&file).map_err(|e| format!("cannot remove the plugin: {e}"))?;
    }
    let dir = plugin_dir();
    if dir.exists() {
        let _ = std::fs::remove_dir(&dir);
    }

    let config = paths::opencode_config_file();
    if !config.exists() {
        return Ok(());
    }
    let mut root = read_config(&config);
    if let Some(plugins) = root.get_mut("plugins").and_then(|p| p.as_array_mut()) {
        plugins.retain(|item| {
            !item.as_str()
                .map(|s| s.contains(PLUGIN_DIR) || s.contains(MARKER))
                .unwrap_or(false)
        });
    }
    write_config(&config, &root)
}

/// Whether `opencode.json` already lists our plugin.
fn config_has_plugin() -> bool {
    let config = paths::opencode_config_file();
    let Ok(text) = std::fs::read_to_string(&config) else {
        return false;
    };
    let Ok(root) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    root.get("plugins")
        .and_then(|p| p.as_array())
        .map(|list| {
            list.iter()
                .any(|item| item.as_str().map(|s| s.contains(PLUGIN_DIR)).unwrap_or(false))
        })
        .unwrap_or(false)
}

/// Read the config file, tolerating the comments that jsonc allows.
fn read_config(path: &Path) -> Value {
    let Ok(text) = std::fs::read_to_string(path) else {
        return json!({});
    };
    serde_json::from_str::<Value>(&text).unwrap_or_else(|_| json!({}))
}

/// Write the config file, keeping a copy of the old one.
fn write_config(path: &Path, root: &Value) -> Result<(), String> {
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

/// A short text about what is installed, for the settings page.
pub fn status() -> (bool, String) {
    if is_installed() {
        (true, plugin_file().display().to_string())
    } else {
        (false, paths::opencode_config_file().display().to_string())
    }
}
