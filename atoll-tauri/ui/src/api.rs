//! The bridge to the Tauri side, and the shapes of what goes over it.
//!
//! The frontend knows nothing about Windows: it asks for a snapshot and sends
//! actions back. `index.html` puts the Tauri `invoke` on the window, because
//! Tauri exposes it there when `withGlobalTauri` is on and that saves an npm
//! build step.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = atollInvoke, catch)]
    fn atoll_invoke(command: &str, args: JsValue) -> Result<js_sys::Promise, JsValue>;
}

/// What the island can be asked to do.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    SetPage { page: String },
    TimerToggle,
    TimerReset,
    TimerKind { name: String },
    SetMinutes { minutes: u32 },
    AddNote { text: String },
    DeleteNote { index: usize },
    AddReminder { text: String },
    DeleteReminder { index: usize },
    CopyClipboard { index: usize },
    ClearClipboard,
    MediaPlayPause,
    MediaNext,
    MediaPrevious,
    ToggleTheme,
    ToggleGlass,
    CycleCharacter,
    CycleLanguage,
    CycleFps,
    ToggleReactive,
    ToggleHideFullscreen,
    SetCity { city: String },
    ToggleFeature { id: String },
    AgentAnswer { decision: String },
    ToggleOpenCode,
    ToggleClaude,
}

/// Everything the island shows.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct Snapshot {
    pub version: String,
    pub clock: String,
    pub date: String,
    pub page: String,
    pub pages: Vec<PageView>,
    pub message: Option<String>,
    /// Counts the requests to open the panel; it opens when the number changes.
    pub open_request: u32,
    /// The Windows notification that is on show, if any.
    pub toast: Option<ToastView>,
    pub media: MediaView,
    pub weather: WeatherView,
    pub timer: TimerView,
    pub notes: Vec<String>,
    pub clipboard: Vec<ClipView>,
    pub reminders: Vec<ReminderView>,
    pub stats: StatsView,
    pub settings: SettingsView,
    pub features: Vec<FeatureView>,
    pub agents: AgentsView,
    pub commands: Vec<CommandView>,
    pub labels: std::collections::BTreeMap<String, String>,
}

impl Snapshot {
    /// The text of a label, or the key itself when the island did not send it.
    pub fn label(&self, key: &str) -> String {
        self.labels
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct ToastView {
    pub app: String,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct PageView {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct MediaView {
    pub title: String,
    pub artist: String,
    pub source: String,
    pub playing: bool,
    pub position: String,
    pub duration: String,
    pub progress: f32,
    pub empty: bool,
    pub lyrics: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct WeatherView {
    pub empty: bool,
    pub city: String,
    pub temperature: String,
    pub feels_like: String,
    pub humidity: String,
    pub pressure: String,
    pub wind: String,
    pub uv: String,
    pub hourly: Vec<HourView>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct HourView {
    pub label: String,
    pub temperature: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct TimerView {
    pub present: bool,
    pub kind: String,
    pub text: String,
    pub progress: f32,
    pub running: bool,
    pub can_pick_minutes: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct ClipView {
    pub text: String,
    pub ago: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct ReminderView {
    pub title: String,
    pub when: String,
    pub minutes: i64,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct StatsView {
    pub cpu: f32,
    pub ram_share: f32,
    pub ram_text: String,
    pub battery: Option<f32>,
    pub charging: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct SettingsView {
    pub dark: bool,
    pub theme_name: String,
    pub glass: bool,
    /// How much of the colour of the island stays over the blur, in percent.
    pub glass_tint: u8,
    pub character: String,
    pub character_name: String,
    pub reactive: bool,
    pub hide_in_fullscreen: bool,
    pub language: String,
    pub fps: String,
    pub city: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct FeatureView {
    pub id: String,
    pub title: String,
    pub on: bool,
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct AgentsView {
    pub bridge: bool,
    pub running: bool,
    pub port: u16,
    pub pending: Option<PendingView>,
    pub opencode: Option<PluginView>,
    pub claude: Option<PluginView>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct PendingView {
    pub tool: String,
    pub details: String,
    pub project: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct PluginView {
    pub installed: bool,
    pub location: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct CommandView {
    pub title: String,
    pub hint: String,
    /// The action, ready to be sent back as it is.
    pub action: Value,
}

/// The island as it is right now.
pub async fn state() -> Result<Snapshot, String> {
    let value = invoke("island_state", JsValue::UNDEFINED).await?;
    serde_wasm_bindgen::from_value(value).map_err(|e| e.to_string())
}

/// Do something and take the island as it is afterwards.
pub async fn act(action: Value) -> Result<Snapshot, String> {
    let args = serde_json::json!({ "action": action });
    let args = serde_wasm_bindgen::to_value(&args).map_err(|e| e.to_string())?;
    let value = invoke("island_act", args).await?;
    serde_wasm_bindgen::from_value(value).map_err(|e| e.to_string())
}

/// Resize the window for the closed or the open island.
pub async fn resize(expanded: bool) {
    let command = if expanded {
        "island_expand"
    } else {
        "island_collapse"
    };
    let _ = invoke(command, JsValue::UNDEFINED).await;
}

/// Call a Tauri command and wait for its promise.
async fn invoke(command: &str, args: JsValue) -> Result<JsValue, String> {
    let promise = atoll_invoke(command, args).map_err(describe)?;
    JsFuture::from(promise).await.map_err(describe)
}

/// Turn whatever the bridge threw into a text.
fn describe(value: JsValue) -> String {
    value
        .as_string()
        .unwrap_or_else(|| format!("{value:?}"))
}
