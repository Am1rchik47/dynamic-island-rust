//! The settings of the island: the same knobs the original app had, stored as
//! JSON in `%APPDATA%\Atoll\settings.json`.

use serde::{Deserialize, Serialize};

use crate::features::{FeatureId, FeatureSet};
use crate::paths;

/// A reminder shown on the island when its time comes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reminder {
    pub title: String,
    /// Minutes from now, resolved when the reminder is created.
    #[serde(default)]
    pub at: i64,
    #[serde(default)]
    pub notified: bool,
}

/// A file parked on the shelf.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShelfItem {
    pub path: String,
    #[serde(default)]
    pub added: i64,
}

/// Everything the user can change.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // ---- weather -------------------------------------------------------
    pub city: String,

    // ---- position ------------------------------------------------------
    /// Island centre on the primary screen, in logical pixels.
    pub center_x: Option<f64>,
    pub top: Option<f64>,
    pub hidden: bool,

    // ---- look ----------------------------------------------------------
    pub dark_theme: bool,
    pub island_color: String,
    pub glass: bool,
    pub glass_tint: i32,
    pub bottom_fade: bool,
    pub aura: String,
    pub character: String,
    pub reactive: bool,
    pub hand_drawn: bool,
    pub liquid_waves: bool,
    pub bouncy: bool,
    pub fast_animations: bool,
    pub tab_icons: String,
    /// Frame rate the island is redrawn at. 0 means "as fast as needed".
    pub fps: u32,

    // ---- live activities ------------------------------------------------
    pub game_stats: bool,
    pub karaoke: bool,
    pub mirror_notifications: bool,
    pub mirror_all_apps: bool,
    pub calendar_ics: String,
    pub shelf: Vec<ShelfItem>,
    pub reminders: Vec<Reminder>,
    pub pomodoro_focus: bool,

    // ---- behaviour ------------------------------------------------------
    pub hide_in_fullscreen: bool,
    pub docked: bool,
    pub expand_on_hover: bool,

    // ---- home tab -------------------------------------------------------
    pub home_actions: bool,
    pub home_music: bool,
    pub home_weather: bool,
    pub home_apps: bool,
    pub actions: Vec<String>,
    pub dock_apps: Vec<String>,

    // ---- behaviour extras -----------------------------------------------
    pub language: String,
    pub auto_update_check: bool,
    pub command: String,
    pub translate_to: String,
    pub clean_desktop: bool,
    pub record_system_audio: bool,
    pub record_microphone: bool,

    // ---- AI integrations --------------------------------------------------
    pub chat_provider: String,
    /// The Claude Code bridge is connected.
    pub claude_code: bool,
    /// The OpenCode bridge is connected.
    pub opencode: bool,
    /// The OpenCode plugin was installed into the user's config.
    pub opencode_plugin_installed: bool,
    /// Where the OpenCode plugin was installed.
    pub opencode_plugin_path: String,

    // ---- feature switches -------------------------------------------------
    /// Modules the user switched off. The full set lives in `features.toml`;
    /// this list keeps the choice when the file is missing.
    pub disabled_features: Vec<String>,

    #[serde(default)]
    pub version: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            city: String::new(),
            center_x: None,
            top: None,
            hidden: false,

            dark_theme: true,
            island_color: "#101014".to_string(),
            glass: true,
            glass_tint: 72,
            bottom_fade: true,
            aura: "aurora".to_string(),
            character: "eyes".to_string(),
            reactive: true,
            hand_drawn: false,
            liquid_waves: false,
            bouncy: true,
            fast_animations: false,
            tab_icons: "hover".to_string(),
            fps: 60,

            game_stats: false,
            karaoke: true,
            mirror_notifications: true,
            mirror_all_apps: false,
            calendar_ics: String::new(),
            shelf: Vec::new(),
            reminders: Vec::new(),
            pomodoro_focus: true,

            hide_in_fullscreen: true,
            docked: false,
            expand_on_hover: true,

            home_actions: true,
            home_music: true,
            home_weather: true,
            home_apps: true,
            actions: vec![
                "region".into(),
                "full".into(),
                "ocr".into(),
                "qr".into(),
                "picker".into(),
                "cleantext".into(),
                "record".into(),
                "command".into(),
            ],
            dock_apps: Vec::new(),

            language: String::new(),
            auto_update_check: true,
            command: String::new(),
            translate_to: String::new(),
            clean_desktop: false,
            record_system_audio: true,
            record_microphone: true,

            chat_provider: "gemini".to_string(),
            claude_code: false,
            opencode: false,
            opencode_plugin_installed: false,
            opencode_plugin_path: String::new(),

            disabled_features: Vec::new(),

            version: 1,
        }
    }
}

impl Settings {
    /// Read the settings file. A broken file is ignored: the app starts with
    /// the defaults instead of refusing to start.
    pub fn load() -> Settings {
        let path = paths::settings_file();
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Settings::default();
        };
        match serde_json::from_str::<Settings>(&text) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("[atoll] settings.json is broken ({e}), starting fresh");
                Settings::default()
            }
        }
    }

    /// Write the settings file. The file is written to a temporary name first
    /// and then swapped, so a crash cannot leave half a file behind.
    pub fn save(&self) -> std::io::Result<()> {
        let path = paths::settings_file();
        paths::ensure_dir(path.parent().unwrap());
        let tmp = path.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }

    /// Apply the modules the user switched off to a feature set.
    pub fn apply_to(&self, set: &mut FeatureSet) {
        for name in &self.disabled_features {
            if let Ok(id) = name.parse::<FeatureId>() {
                set.set(id, false);
            }
        }
    }

    /// Remember the modules that are switched off.
    pub fn remember_disabled(&mut self, set: &FeatureSet) {
        self.disabled_features = set
            .inactive()
            .filter(|f| !f.as_str().is_empty())
            .map(|f| f.as_str().to_string())
            .collect();
    }
}
