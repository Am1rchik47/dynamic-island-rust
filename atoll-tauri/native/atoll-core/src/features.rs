//! The feature registry: every optional part of the island is a module with a
//! stable id that can be switched off at build time (cargo features) and at
//! run time (the `features.toml` file).
//!
//! Two independent gates exist and both must be open for a module to run:
//!
//! * **compile time** – the cargo feature `media`, `weather`, … decides whether
//!   the code is even in the binary. A disabled module costs zero bytes and
//!   zero start-up time.
//! * **run time** – [`FeatureSet`] holds the user's choices, loaded from
//!   `features.toml` and stored in the settings file. Switching a module off
//!   here stops its threads, its timers and its UI entries without a rebuild.
//!
//! Dependencies between modules are declared in [`FeatureId::requires`]. When a
//! module is switched off, everything that depends on it is switched off too,
//! and the reason is kept so the settings page can explain itself.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

/// A switchable module of the island.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeatureId {
    /// Now playing information from the Windows media session.
    Media,
    /// Synced lyrics from lrclib.net.
    Lyrics,
    /// Weather forecast from open-meteo.com.
    Weather,
    /// Timer, pomodoro and stopwatch.
    Timers,
    /// Quick notes.
    Notes,
    /// Clipboard history.
    Clipboard,
    /// Calendar and reminders.
    Calendar,
    /// CPU / RAM / battery information.
    System,
    /// The little character that lives in the pill.
    Characters,
    /// Frosted glass behind the island.
    Glass,
    /// Global keyboard shortcuts.
    Hotkeys,
    /// The icon in the notification area.
    Tray,
    /// Mirroring Windows notifications.
    Notifications,
    /// The command bar (`Ctrl+Alt+Space`).
    CommandBar,
    /// Text helpers (case, layout fix, transliteration).
    TextTools,
    /// The Claude Code bridge.
    ClaudeCode,
    /// The OpenCode bridge.
    OpenCode,
    /// The local HTTP bridge shared by the AI integrations.
    AiBridge,
}

impl FeatureId {
    /// Every known module, in the order the settings page lists them.
    ///
    /// The shared bridge comes last: it is not a module of its own, it is the
    /// piece both AI modules talk through.
    pub const ALL: [FeatureId; 18] = [
        FeatureId::Media,
        FeatureId::Lyrics,
        FeatureId::Weather,
        FeatureId::Timers,
        FeatureId::Notes,
        FeatureId::Clipboard,
        FeatureId::Calendar,
        FeatureId::System,
        FeatureId::Characters,
        FeatureId::Glass,
        FeatureId::Hotkeys,
        FeatureId::Tray,
        FeatureId::Notifications,
        FeatureId::CommandBar,
        FeatureId::TextTools,
        FeatureId::ClaudeCode,
        FeatureId::OpenCode,
        FeatureId::AiBridge,
    ];

    /// The cargo feature that compiles this module into the binary.
    pub const fn cargo_feature(self) -> &'static str {
        match self {
            FeatureId::Media => "media",
            FeatureId::Lyrics => "lyrics",
            FeatureId::Weather => "weather",
            FeatureId::Timers => "timers",
            FeatureId::Notes => "notes",
            FeatureId::Clipboard => "clipboard",
            FeatureId::Calendar => "calendar",
            FeatureId::System => "system",
            FeatureId::Characters => "characters",
            FeatureId::Glass => "glass",
            FeatureId::Hotkeys => "hotkeys",
            FeatureId::Tray => "tray",
            FeatureId::Notifications => "notifications",
            FeatureId::CommandBar => "command-bar",
            FeatureId::TextTools => "text-tools",
            FeatureId::ClaudeCode => "claude-code",
            FeatureId::OpenCode => "opencode",
            // The shared bridge is always compiled; it only serves the AI modules.
            FeatureId::AiBridge => "ai-bridge",
        }
    }

    /// Stable lower-case name used in `features.toml` and in the settings file.
    pub const fn as_str(self) -> &'static str {
        match self {
            FeatureId::Media => "media",
            FeatureId::Lyrics => "lyrics",
            FeatureId::Weather => "weather",
            FeatureId::Timers => "timers",
            FeatureId::Notes => "notes",
            FeatureId::Clipboard => "clipboard",
            FeatureId::Calendar => "calendar",
            FeatureId::System => "system",
            FeatureId::Characters => "characters",
            FeatureId::Glass => "glass",
            FeatureId::Hotkeys => "hotkeys",
            FeatureId::Tray => "tray",
            FeatureId::Notifications => "notifications",
            FeatureId::CommandBar => "command-bar",
            FeatureId::TextTools => "text-tools",
            FeatureId::ClaudeCode => "claude-code",
            FeatureId::OpenCode => "opencode",
            FeatureId::AiBridge => "ai-bridge",
        }
    }

    /// Modules that cannot work without this one.
    pub const fn requires(self) -> &'static [FeatureId] {
        match self {
            // Lyrics are looked up for the track the media module reports.
            FeatureId::Lyrics => &[FeatureId::Media],
            // The AI bridges talk over the shared local HTTP endpoint.
            FeatureId::ClaudeCode => &[FeatureId::AiBridge],
            FeatureId::OpenCode => &[FeatureId::AiBridge],
            _ => &[],
        }
    }

    /// Whether the module is switched on unless the user says otherwise.
    pub const fn default_enabled(self) -> bool {
        !matches!(self, FeatureId::Lyrics | FeatureId::Notifications)
    }

    /// Whether the module shows up in the settings page.
    pub const fn visible(self) -> bool {
        true
    }
}

impl fmt::Display for FeatureId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for FeatureId {
    type Err = UnknownFeature;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let key = s.trim().to_ascii_lowercase().replace('_', "-");
        FeatureId::ALL
            .iter()
            .copied()
            .find(|f| f.as_str() == key)
            .ok_or_else(|| UnknownFeature(s.to_string()))
    }
}

/// Returned when a name in `features.toml` does not match any module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownFeature(pub String);

impl fmt::Display for UnknownFeature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown feature '{}'", self.0)
    }
}

impl std::error::Error for UnknownFeature {}

/// The run-time switches of every module.
#[derive(Debug, Clone)]
pub struct FeatureSet {
    enabled: BTreeMap<FeatureId, bool>,
    /// Modules that were switched off because something they need was off.
    suppressed: BTreeMap<FeatureId, FeatureId>,
}

impl Default for FeatureSet {
    fn default() -> Self {
        let mut enabled = BTreeMap::new();
        for f in FeatureId::ALL {
            enabled.insert(f, f.default_enabled());
        }
        FeatureSet {
            enabled,
            suppressed: BTreeMap::new(),
        }
    }
}

impl FeatureSet {
    /// A set where every module is on.
    pub fn all_enabled() -> Self {
        let mut set = FeatureSet::default();
        for f in FeatureId::ALL {
            set.enabled.insert(f, true);
        }
        set
    }

    /// The user's raw choice for a module, ignoring dependencies.
    pub fn raw(&self, id: FeatureId) -> bool {
        self.enabled.get(&id).copied().unwrap_or(false)
    }

    /// Whether a module may run: the user switched it on and nothing it needs
    /// is switched off.
    pub fn is_enabled(&self, id: FeatureId) -> bool {
        self.raw(id) && !self.suppressed.contains_key(&id)
    }

    /// Switch a module on or off. Returns the modules that changed with it.
    pub fn set(&mut self, id: FeatureId, on: bool) -> BTreeSet<FeatureId> {
        let mut touched = BTreeSet::new();
        if self.enabled.get(&id).copied() != Some(on) {
            self.enabled.insert(id, on);
            touched.insert(id);
        }
        // Re-resolve the dependencies and remember what changed.
        let suppressed = self.resolve_suppressed();
        if suppressed != self.suppressed {
            for f in FeatureId::ALL {
                let was_blocked = self.suppressed.contains_key(&f);
                let is_blocked = suppressed.contains_key(&f);
                if was_blocked != is_blocked {
                    touched.insert(f);
                }
            }
            self.suppressed = suppressed;
        }
        touched
    }

    /// The module that switched a module off, if any.
    pub fn blocked_by(&self, id: FeatureId) -> Option<FeatureId> {
        self.suppressed.get(&id).copied()
    }

    /// Every module that is switched on right now.
    pub fn active(&self) -> impl Iterator<Item = FeatureId> + '_ {
        FeatureId::ALL.into_iter().filter(move |f| self.is_enabled(*f))
    }

    /// Every module that is switched off right now.
    pub fn inactive(&self) -> impl Iterator<Item = FeatureId> + '_ {
        FeatureId::ALL.into_iter().filter(move |f| !self.is_enabled(*f))
    }

    /// Apply the dependency rules: a module whose dependency is off is off too.
    fn resolve_suppressed(&self) -> BTreeMap<FeatureId, FeatureId> {
        let mut suppressed = BTreeMap::new();
        // Repeat until the result stops changing: chains are possible.
        loop {
            let mut changed = false;
            for id in FeatureId::ALL {
                if !self.enabled.get(&id).copied().unwrap_or(false) {
                    continue;
                }
                for dep in id.requires() {
                    if !self.enabled.get(dep).copied().unwrap_or(false)
                        && !suppressed.contains_key(&id)
                    {
                        suppressed.insert(id, *dep);
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        suppressed
    }
}

/// The on-disk shape of `features.toml`.
///
/// The switches sit at the top level, one `name = value` per line, the way the
/// example file in `config/` is written:
///
/// ```toml
/// media = true
/// notifications = false
/// ```
///
/// `flatten` is what makes the flat file work: without it the keys would be
/// read as unknown fields of the struct and every switch would silently fall
/// back to its default.
#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct FeatureFile {
    /// Module name to switch.
    #[serde(default, flatten)]
    pub features: BTreeMap<String, FeatureEntry>,
}

/// One entry of `features.toml`: a plain boolean or a table with a reason.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum FeatureEntry {
    /// `media = true`
    OnOff(bool),
    /// `media = { enabled = false, reason = "too slow" }`
    Detailed {
        enabled: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
}

impl FeatureEntry {
    /// Whether the module is switched on.
    pub fn enabled(&self) -> bool {
        match self {
            FeatureEntry::OnOff(v) => *v,
            FeatureEntry::Detailed { enabled, .. } => *enabled,
        }
    }

    /// The optional explanation shown in the settings page.
    pub fn reason(&self) -> Option<&str> {
        match self {
            FeatureEntry::OnOff(_) => None,
            FeatureEntry::Detailed { reason, .. } => reason.as_deref(),
        }
    }
}

impl FeatureFile {
    /// Read a `features.toml`. A broken file is reported, not fatal: the app
    /// falls back to the defaults.
    pub fn parse(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }

    /// Write a `features.toml` with a comment header.
    pub fn to_toml(&self) -> String {
        let mut out = String::from(
            "# Atoll feature switches.\n\
             #\n\
             # Every module of the island can be switched off on its own.\n\
             # `false` stops the module: no threads, no timers, no network.\n\
             # Modules that need another one (lyrics -> media) follow automatically.\n\
             #\n\
             # Example:\n\
             #   weather = false\n\
             #   lyrics = { enabled = false, reason = \"I don't use it\" }\n\n",
        );
        for (name, entry) in &self.features {
            match entry {
                FeatureEntry::OnOff(v) => {
                    out.push_str(&format!("{} = {}\n", name, v));
                }
                FeatureEntry::Detailed { enabled, reason } => {
                    out.push_str(&format!("{} = {{ enabled = {}", name, enabled));
                    if let Some(reason) = reason {
                        out.push_str(&format!(", reason = \"{}\"", reason.replace('"', "'")));
                    }
                    out.push_str(" }\n");
                }
            }
        }
        out
    }
}

/// Turn the user's raw choices into a [`FeatureSet`].
pub fn build_set(file: &FeatureFile) -> (FeatureSet, Vec<String>) {
    let mut set = FeatureSet::default();
    let mut warnings = Vec::new();
    for (name, entry) in &file.features {
        match name.parse::<FeatureId>() {
            Ok(id) => {
                set.set(id, entry.enabled());
            }
            Err(_) => warnings.push(format!("unknown feature '{name}' ignored")),
        }
    }
    (set, warnings)
}

/// A snapshot of the switches, ready to be written to `features.toml`.
pub fn snapshot(set: &FeatureSet) -> FeatureFile {
    let mut features = BTreeMap::new();
    for id in FeatureId::ALL {
        features.insert(id.as_str().to_string(), FeatureEntry::OnOff(set.raw(id)));
    }
    FeatureFile { features }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_enable_the_obvious_modules() {
        let set = FeatureSet::default();
        assert!(set.is_enabled(FeatureId::Media));
        assert!(set.is_enabled(FeatureId::Weather));
        assert!(!set.is_enabled(FeatureId::Lyrics));
    }

    #[test]
    fn lyrics_follow_media() {
        let mut set = FeatureSet::default();
        set.set(FeatureId::Lyrics, true);
        assert!(set.is_enabled(FeatureId::Lyrics));
        set.set(FeatureId::Media, false);
        assert!(!set.is_enabled(FeatureId::Lyrics));
        assert_eq!(set.blocked_by(FeatureId::Lyrics), Some(FeatureId::Media));
    }

    #[test]
    fn unknown_names_are_reported_not_fatal() {
        let file = FeatureFile::parse("weather = false\ntelepathy = true\n").unwrap();
        let (set, warnings) = build_set(&file);
        assert!(!set.is_enabled(FeatureId::Weather));
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn the_file_round_trips() {
        let mut set = FeatureSet::default();
        set.set(FeatureId::Weather, false);
        let text = snapshot(&set).to_toml();
        let file = FeatureFile::parse(&text).unwrap();
        let (again, _) = build_set(&file);
        assert!(!again.is_enabled(FeatureId::Weather));
        assert!(again.is_enabled(FeatureId::Media));
    }

    #[test]
    fn names_round_trip() {
        for id in FeatureId::ALL {
            assert_eq!(id.as_str().parse::<FeatureId>().unwrap(), id);
        }
    }
}
