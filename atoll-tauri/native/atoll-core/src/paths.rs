//! Where the app keeps its files. Everything lives in the user's profile, no
//! admin rights needed.

use std::path::PathBuf;

/// Folder name used under `%APPDATA%` and `%LOCALAPPDATA%`.
pub const APP_DIR: &str = "Atoll";

/// `%APPDATA%\Atoll` – settings, notes, features.toml.
pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(APP_DIR)
}

/// `%LOCALAPPDATA%\Atoll` – logs, the bridge token, cached album art.
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(APP_DIR)
}

/// The settings file.
pub fn settings_file() -> PathBuf {
    config_dir().join("settings.json")
}

/// The run-time feature switches.
pub fn features_file() -> PathBuf {
    config_dir().join("features.toml")
}

/// Quick notes.
pub fn notes_file() -> PathBuf {
    config_dir().join("notes.json")
}

/// The error log.
pub fn log_file() -> PathBuf {
    data_dir().join("log.txt")
}

/// The secret that proves a bridge call comes from a local tool and not from a
/// web page.
pub fn bridge_token_file() -> PathBuf {
    data_dir().join("bridge.token")
}

/// OpenCode's folder for the current user.
///
/// OpenCode keeps its configuration next to the other configuration files.
/// Which folder that is depends on the system, so the one that already exists
/// wins; when nothing exists yet the standard place is used.
pub fn opencode_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME") {
        let path = PathBuf::from(dir).join("opencode");
        if path.exists() {
            return path;
        }
    }
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let dot = home.join(".config").join("opencode");
    if dot.exists() {
        return dot;
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let path = PathBuf::from(appdata).join("opencode");
        if path.exists() {
            return path;
        }
    }
    dot
}

/// OpenCode's global configuration file.
pub fn opencode_config_file() -> PathBuf {
    opencode_dir().join("opencode.json")
}

/// Claude Code's settings file, where the island puts its hooks.
pub fn claude_settings_file() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".claude").join("settings.json")
}

/// Create a directory and everything above it, ignoring errors.
pub fn ensure_dir(path: &std::path::Path) {
    let _ = std::fs::create_dir_all(path);
}
