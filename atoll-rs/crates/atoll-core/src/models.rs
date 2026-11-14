//! The data the island shows. Everything here is plain data so it can be moved
//! between threads without trouble.

use serde::{Deserialize, Serialize};

/// What is playing right now.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MediaSnapshot {
    pub title: String,
    pub artist: String,
    pub source: String,
    pub playing: bool,
    /// Seconds.
    pub position: f64,
    /// Seconds; zero when the player did not say.
    pub duration: f64,
    /// The album art as PNG bytes.
    pub art: Option<Vec<u8>>,
}

impl MediaSnapshot {
    /// Whether there is anything worth showing.
    pub fn is_empty(&self) -> bool {
        self.title.is_empty() && self.artist.is_empty()
    }
}

/// The current weather.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Weather {
    pub city: String,
    /// Degrees Celsius.
    pub temperature: f64,
    /// Degrees Celsius, feels like.
    pub feels_like: f64,
    pub humidity: u32,
    /// Hectopascals.
    pub pressure: u32,
    /// Kilometres per hour.
    pub wind: f64,
    pub wind_direction: u32,
    pub uv: f64,
    pub code: u32,
    /// `YYYY-MM-DDTHH:MM` in local time.
    pub hourly: Vec<HourlyWeather>,
}

impl Weather {
    /// Whether there is anything worth showing.
    pub fn is_empty(&self) -> bool {
        self.city.is_empty() && self.temperature == 0.0
    }
}

/// One hour of the forecast.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HourlyWeather {
    pub time: String,
    pub temperature: f64,
    pub code: u32,
}

/// Which timer is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimerKind {
    /// Counts down to a point in time.
    Timer,
    /// Work / break cycles.
    Pomodoro,
    /// Counts up.
    Stopwatch,
}

/// The state of the timer page.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimerState {
    pub kind: TimerKind,
    /// Seconds left; for a stopwatch, seconds passed.
    pub remaining: f64,
    /// The length the timer was started with, in seconds.
    pub length: f64,
    pub running: bool,
    /// Pomodoro phase: work or break.
    pub pomodoro_work: bool,
}

impl Default for TimerState {
    fn default() -> Self {
        TimerState {
            kind: TimerKind::Timer,
            remaining: 0.0,
            length: 0.0,
            running: false,
            pomodoro_work: true,
        }
    }
}

impl TimerState {
    /// The share of the timer that has passed, from 0 to 1.
    pub fn progress(&self) -> f64 {
        if self.length <= 0.0 {
            return 0.0;
        }
        let done = match self.kind {
            TimerKind::Stopwatch => 0.0,
            _ => (self.length - self.remaining).max(0.0),
        };
        (done / self.length).clamp(0.0, 1.0)
    }
}

/// One item of the clipboard history.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardEntry {
    pub text: String,
    /// When it was copied, in seconds since the epoch.
    pub at: i64,
}

/// A note.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub text: String,
    pub at: i64,
}

/// What an AI agent asks the island to show.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentRequest {
    /// The tool or action that wants to run.
    pub tool: String,
    /// The command, path or URL it wants to touch.
    pub details: String,
    /// The project the agent works in.
    pub project: String,
    /// The agent's own id, so the island can answer the right one.
    pub id: String,
}

/// The answer the user gave to an [`AgentRequest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentDecision {
    /// Allow this one request.
    Allow,
    /// Allow this one and every similar one.
    Always,
    /// Refuse.
    Deny,
}

impl AgentDecision {
    /// The word the agent understands.
    pub fn as_str(self) -> &'static str {
        match self {
            AgentDecision::Allow => "once",
            AgentDecision::Always => "always",
            AgentDecision::Deny => "reject",
        }
    }
}

/// A short message from an agent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentNotice {
    /// `permission`, `idle`, `error`, …
    pub kind: String,
    pub title: String,
    pub message: String,
    pub project: String,
}

/// The live system numbers.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SystemStats {
    /// Percent.
    pub cpu: f32,
    /// Used bytes.
    pub ram_used: u64,
    /// Total bytes.
    pub ram_total: u64,
    /// Percent.
    pub battery: Option<f32>,
    pub charging: bool,
}

/// The page the expanded island shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Page {
    Home,
    Music,
    Weather,
    Timers,
    Clipboard,
    Notes,
    Calendar,
    System,
    Settings,
    Agents,
}

impl Page {
    /// Every page, in the order the dots are drawn.
    pub const ALL: [Page; 10] = [
        Page::Home,
        Page::Music,
        Page::Weather,
        Page::Timers,
        Page::Clipboard,
        Page::Notes,
        Page::Calendar,
        Page::System,
        Page::Settings,
        Page::Agents,
    ];

    /// The i18n key of the page title.
    pub fn title_key(self) -> &'static str {
        match self {
            Page::Home => "page.home",
            Page::Music => "page.music",
            Page::Weather => "page.weather",
            Page::Timers => "page.timers",
            Page::Clipboard => "page.clipboard",
            Page::Notes => "page.notes",
            Page::Calendar => "page.calendar",
            Page::System => "page.system",
            Page::Settings => "page.settings",
            Page::Agents => "page.agents",
        }
    }

    /// The feature a page needs; a page whose feature is off is hidden.
    pub fn feature(self) -> Option<crate::features::FeatureId> {
        use crate::features::FeatureId as F;
        match self {
            Page::Home => None,
            Page::Music => Some(F::Media),
            Page::Weather => Some(F::Weather),
            Page::Timers => Some(F::Timers),
            Page::Clipboard => Some(F::Clipboard),
            Page::Notes => Some(F::Notes),
            Page::Calendar => Some(F::Calendar),
            Page::System => Some(F::System),
            Page::Settings => None,
            Page::Agents => Some(F::AiBridge),
        }
    }
}

/// A moment in the local time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub day: u32,
    pub month: u32,
    pub year: i32,
}

impl LocalTime {
    /// The current local time.
    pub fn now() -> LocalTime {
        use std::time::{SystemTime, UNIX_EPOCH};
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        LocalTime::from_unix(secs + local_utc_offset_seconds())
    }

    /// Break a Unix timestamp into a local date and time.
    pub fn from_unix(unix: i64) -> LocalTime {
        let days = unix.div_euclid(86_400);
        let rem = unix.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        LocalTime {
            hour: (rem / 3600) as u32,
            minute: ((rem % 3600) / 60) as u32,
            second: (rem % 60) as u32,
            day: day,
            month: month,
            year: year as i32,
        }
    }

    /// The clock as `HH:MM`.
    pub fn clock(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
}

/// The offset of the local time zone from UTC, in seconds.
///
/// The core does not know about Windows, so the platform crate tells it where
/// the machine's time zone is. Until that happens the offset is zero and the
/// clock shows UTC.
pub fn local_utc_offset_seconds() -> i64 {
    // An explicit value in the environment wins; it is handy for tests and for
    // people who travel.
    if let Ok(value) = std::env::var("ATOLL_UTC_OFFSET") {
        if let Ok(seconds) = value.parse() {
            return seconds;
        }
    }
    UTC_OFFSET.load(std::sync::atomic::Ordering::Relaxed)
}

/// The offset the platform crate reported.
static UTC_OFFSET: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// Tell the core where the machine's time zone is.
///
/// The offset is the difference between the local time and UTC, in seconds.
pub fn set_utc_offset_seconds(seconds: i64) {
    UTC_OFFSET.store(seconds, std::sync::atomic::Ordering::Relaxed);
}

/// Days since the epoch to a civil date (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Seconds since the epoch, right now.
pub fn unix_now() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Format seconds as `M:SS` or `H:MM:SS`.
pub fn format_duration(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates_are_right() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
    }

    #[test]
    fn durations_are_readable() {
        assert_eq!(format_duration(0.0), "0:00");
        assert_eq!(format_duration(65.0), "1:05");
        assert_eq!(format_duration(3_725.0), "1:02:05");
    }
}
