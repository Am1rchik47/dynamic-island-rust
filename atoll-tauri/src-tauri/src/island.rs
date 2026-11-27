//! The engine of the island: everything the pages show, without any drawing.
//!
//! The old island drew itself with `tiny-skia` and kept its state in the same
//! `App` that owned the window. Now the picture is made by the webview, so the
//! state lives here, in a thread of its own, and the frontend asks for a
//! [`Snapshot`] and sends [`Action`]s back. Nothing in this file knows that a
//! webview exists.

use std::time::Instant;

use atoll_core::features::{self, FeatureId, FeatureSet};
use atoll_core::i18n::Loc;
use atoll_core::models::{
    format_duration, AgentDecision, LocalTime, MediaSnapshot, Page, SystemStats, TimerKind, Weather,
};
use atoll_core::paths;
use atoll_core::settings::Reminder;
use atoll_core::Settings;
use serde::Serialize;

use crate::modules::{self, Modules};

/// The keys the frontend shows, and nothing else, so the labels it needs come
/// with the snapshot instead of a second round trip.
const LABELS: &[&str] = &[
    // pages
    "page.home",
    "page.music",
    "page.weather",
    "page.timers",
    "page.clipboard",
    "page.notes",
    "page.calendar",
    "page.system",
    "page.settings",
    "page.agents",
    // common
    "common.save",
    "common.error",
    "common.on",
    "common.off",
    "common.copy",
    "common.saved",
    // pages' own words
    "media.nothing",
    "weather.no_city",
    "weather.humidity",
    "weather.pressure",
    "weather.wind",
    "weather.uv",
    "timer.timer",
    "timer.pomodoro",
    "timer.stopwatch",
    "timer.start",
    "timer.pause",
    "timer.reset",
    "clipboard.empty",
    "notes.empty",
    "system.cpu",
    "system.ram",
    "system.battery",
    "settings.look",
    "settings.modules",
    "settings.theme",
    "settings.theme.dark",
    "settings.theme.light",
    "settings.glass",
    "settings.character",
    "settings.reactive",
    "settings.language",
    "settings.fps",
    "settings.hide_fullscreen",
    "settings.city",
    "character.eyes",
    "character.claude",
    "character.opencode",
    "feature.blocked_by",
    "features.reload_hint",
    // agents
    "agent.permission.title",
    "agent.permission.allow",
    "agent.permission.always",
    "agent.permission.deny",
    "agent.connected",
    "agent.not_connected",
    "agent.connect",
    "agent.disconnect",
    "agent.opencode.hint",
    "agent.claude.hint",
    // command bar
    "command.title",
    "command.nothing",
    "command.open_page",
    "command.theme",
    "command.theme_hint",
    "command.glass",
    "command.glass_hint",
    "command.character",
    "command.character_hint",
    "command.screenshot",
    "command.screenshot_hint",
    "command.clear_clipboard",
    "command.clear_clipboard_hint",
];

/// What the frontend asks the island to do.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Go to a page.
    SetPage { page: String },
    /// Start, pause or reset the timer.
    TimerToggle,
    TimerReset,
    /// Switch between the timer kinds: `timer`, `pomodoro`, `stopwatch`.
    TimerKind { name: String },
    /// Set the length of the timer, in minutes.
    SetMinutes { minutes: u32 },
    /// Add a note.
    AddNote { text: String },
    /// Throw a note away.
    DeleteNote { index: usize },
    /// Add a reminder.
    AddReminder { text: String },
    /// Throw a reminder away.
    DeleteReminder { index: usize },
    /// Copy an item of the clipboard history back.
    CopyClipboard { index: usize },
    /// Forget the clipboard history.
    ClearClipboard,
    /// Control the music.
    MediaPlayPause,
    MediaNext,
    MediaPrevious,
    /// The look and the behaviour.
    ToggleTheme,
    ToggleGlass,
    CycleCharacter,
    CycleLanguage,
    CycleFps,
    ToggleReactive,
    ToggleHideFullscreen,
    /// The city of the weather page.
    SetCity { city: String },
    /// Switch a module on or off.
    ToggleFeature { id: String },
    /// Answer a permission request of an agent.
    AgentAnswer { decision: String },
    /// Install or remove the integration of an agent.
    ToggleOpenCode,
    ToggleClaude,
    /// Take a picture of the screen.
    Screenshot,
    /// Ask the page to open the panel, with the command bar ready. The shell
    /// sends it when a shortcut or the tray menu wants the island open.
    OpenCommand,
}

/// The island and its modules.
pub struct Island {
    pub settings: Settings,
    pub features: FeatureSet,
    pub loc: Loc,
    pub modules: Modules,
    /// The music player, when the media module is switched on.
    media: Option<atoll_win::smtc::MediaService>,
    page: Page,
    weather: Weather,
    lyrics: Option<String>,
    lyrics_key: String,
    stats: SystemStats,
    media_state: MediaSnapshot,
    /// A short text that is shown for a moment.
    message: Option<(String, Instant)>,
    /// The reminders as they were the last time they were written to the disk.
    saved_reminders: Vec<Reminder>,
    /// How many times something asked for the panel to open. The page opens
    /// itself when the number changes.
    open_request: u32,
    /// The reader of the Windows notifications, once Windows allowed it.
    notifier: Option<atoll_win::notifications::Listener>,
    /// Set when the reader could not be had, so it is not asked for again
    /// every two seconds. Switching the module off and on clears it.
    notifier_failed: bool,
    last_notifications: Instant,
    /// The newest notification, shown for a while.
    toast: Option<(atoll_win::notifications::Toast, Instant)>,
    last_tick: Instant,
    last_media: Instant,
    last_lyrics: Instant,
    last_weather: Instant,
    last_clipboard: Instant,
    last_system: Instant,
}

impl Island {
    /// Read the settings, the switches and the modules, and start.
    pub fn new() -> Island {
        let mut settings = Settings::load();
        let features = load_features(&mut settings);

        let lang = if settings.language.is_empty() {
            atoll_win::system::user_language()
        } else {
            settings.language.clone()
        };
        let loc = Loc::new(&lang);
        let modules = Modules::build(&features);

        let now = Instant::now();
        let mut island = Island {
            settings,
            features,
            loc,
            modules,
            media: None,
            page: Page::Home,
            weather: Weather::default(),
            lyrics: None,
            lyrics_key: String::new(),
            stats: SystemStats::default(),
            media_state: MediaSnapshot::default(),
            message: None,
            saved_reminders: Vec::new(),
            open_request: 0,
            notifier: None,
            notifier_failed: false,
            last_notifications: now - std::time::Duration::from_secs(10),
            toast: None,
            last_tick: now,
            last_media: now - std::time::Duration::from_secs(10),
            last_lyrics: now - std::time::Duration::from_secs(600),
            last_weather: now - std::time::Duration::from_secs(600),
            last_clipboard: now - std::time::Duration::from_secs(10),
            last_system: now - std::time::Duration::from_secs(10),
        };
        island.start_media();
        island.load_reminders();
        // The switch file is written on the first start, so the user can see
        // every module and change it without hunting for the file.
        if !paths::features_file().exists() {
            island.save_features();
        }
        island
    }

    /// Move the clock forward.
    ///
    /// The frontend asks for a snapshot a few times a second, so nothing that
    /// costs real time may run on every call: each slow part has its own
    /// rhythm, and the timers move by the time that actually passed.
    pub fn tick(&mut self) {
        let now = Instant::now();
        let elapsed = now
            .duration_since(self.last_tick)
            .as_secs_f64()
            .clamp(0.0, 1.0);
        self.last_tick = now;

        // The music. Reading the session goes through Windows Media, which
        // costs more than everything else in the tick put together.
        if now.duration_since(self.last_media) > std::time::Duration::from_millis(250) {
            self.last_media = now;
            if let Some(media) = self.media.as_mut() {
                media.poll();
                let snapshot = media.current();
                let changed = snapshot.title != self.media_state.title
                    || snapshot.playing != self.media_state.playing
                    || snapshot.artist != self.media_state.artist;
                self.media_state = snapshot;
                if changed {
                    media.refresh_properties();
                }
            }
        }

        // The lyrics.
        if self.features.is_enabled(FeatureId::Lyrics)
            && now.duration_since(self.last_lyrics) > std::time::Duration::from_secs(20)
        {
            self.last_lyrics = now;
            self.ask_for_lyrics();
        }

        // The weather.
        if self.features.is_enabled(FeatureId::Weather)
            && now.duration_since(self.last_weather) > std::time::Duration::from_secs(600)
        {
            self.last_weather = now;
            self.ask_for_weather();
        }

        // The answers of the network worker.
        self.take_network_answers();

        // The timers follow the real clock.
        if let Some(timers) = self.modules.timers.as_mut() {
            timers.tick(elapsed);
            if timers.finished {
                timers.finished = false;
                let text = self.loc.t("timer.finish");
                self.say(text);
            }
        }

        // The clipboard. Opening it is a lock shared by the whole desktop, so
        // it is not worth asking more than twice a second.
        if now.duration_since(self.last_clipboard) > std::time::Duration::from_millis(400) {
            self.last_clipboard = now;
            if let Some(clipboard) = self.modules.clipboard.as_mut() {
                clipboard.poll();
            }
        }

        // The calendar.
        if let Some(calendar) = self.modules.calendar.as_mut() {
            for title in calendar.poll() {
                self.say(title);
            }
        }
        self.save_reminders();

        // The system numbers.
        if now.duration_since(self.last_system) > std::time::Duration::from_millis(1000) {
            self.last_system = now;
            if let Some(system) = self.modules.system.as_mut() {
                system.poll();
                self.stats = system.stats.clone();
            }
        }

        // The agents.
        if let Some(agents) = self.modules.agents.as_mut() {
            agents.poll();
            if let Some(notice) = agents.take_notice() {
                if !notice.message.is_empty() {
                    self.say(notice.message);
                }
            }
        }

        // The Windows notifications.
        self.poll_notifications(now);

        // A message that is shown for a moment.
        if let Some((_, when)) = self.message.as_ref() {
            if when.elapsed() > std::time::Duration::from_secs(4) {
                self.message = None;
            }
        }
    }

    /// Do what the frontend asked for.
    pub fn act(&mut self, action: Action) {
        match action {
            Action::SetPage { page } => {
                if let Some(page) = page_from(&page) {
                    self.page = page;
                }
            }
            Action::TimerToggle => {
                if let Some(timers) = self.modules.timers.as_mut() {
                    timers.toggle();
                }
            }
            Action::TimerReset => {
                if let Some(timers) = self.modules.timers.as_mut() {
                    timers.reset();
                }
            }
            Action::TimerKind { name } => {
                let kind = match name.as_str() {
                    "pomodoro" => TimerKind::Pomodoro,
                    "stopwatch" => TimerKind::Stopwatch,
                    _ => TimerKind::Timer,
                };
                if let Some(timers) = self.modules.timers.as_mut() {
                    timers.set_kind(kind);
                }
            }
            Action::SetMinutes { minutes } => {
                if let Some(timers) = self.modules.timers.as_mut() {
                    timers.set_minutes(minutes as f64);
                }
            }
            Action::AddNote { text } => {
                if let Some(notes) = self.modules.notes.as_mut() {
                    notes.add(&text);
                }
            }
            Action::DeleteNote { index } => {
                if let Some(notes) = self.modules.notes.as_mut() {
                    notes.remove(index);
                }
            }
            Action::AddReminder { text } => {
                let added = self
                    .modules
                    .calendar
                    .as_mut()
                    .map(|calendar| calendar.add(&text))
                    .unwrap_or(false);
                if !added {
                    let text = self.loc.t("common.error");
                    self.say(text);
                }
            }
            Action::DeleteReminder { index } => {
                if let Some(calendar) = self.modules.calendar.as_mut() {
                    calendar.remove(index);
                }
            }
            Action::CopyClipboard { index } => {
                if let Some(clipboard) = self.modules.clipboard.as_ref() {
                    clipboard.copy(index);
                    let text = self.loc.t("common.copy");
                    self.say(text);
                }
            }
            Action::ClearClipboard => {
                if let Some(clipboard) = self.modules.clipboard.as_mut() {
                    clipboard.clear();
                }
            }
            Action::MediaPlayPause => {
                if let Some(media) = self.media.as_mut() {
                    media.toggle_play_pause();
                }
            }
            Action::MediaNext => {
                if let Some(media) = self.media.as_mut() {
                    media.next();
                }
            }
            Action::MediaPrevious => {
                if let Some(media) = self.media.as_mut() {
                    media.previous();
                }
            }
            Action::ToggleTheme => {
                self.settings.dark_theme = !self.settings.dark_theme;
                let _ = self.settings.save();
            }
            Action::ToggleGlass => {
                self.settings.glass = !self.settings.glass;
                let _ = self.settings.save();
            }
            Action::CycleCharacter => {
                const CHARACTERS: [&str; 3] = ["eyes", "claude", "opencode"];
                let index = CHARACTERS
                    .iter()
                    .position(|c| *c == self.settings.character)
                    .unwrap_or(0);
                self.settings.character = CHARACTERS[(index + 1) % CHARACTERS.len()].to_string();
                let _ = self.settings.save();
            }
            Action::CycleLanguage => {
                let languages = atoll_core::i18n::LANGUAGES;
                let index = languages
                    .iter()
                    .position(|(code, _)| *code == self.loc.lang())
                    .unwrap_or(0);
                let (code, _) = languages[(index + 1) % languages.len()];
                self.settings.language = code.to_string();
                self.loc = Loc::new(code);
                let _ = self.settings.save();
            }
            Action::CycleFps => {
                const RATES: [u32; 4] = [0, 30, 60, 120];
                let index = RATES
                    .iter()
                    .position(|rate| *rate == self.settings.fps)
                    .unwrap_or(2);
                self.settings.fps = RATES[(index + 1) % RATES.len()];
                let _ = self.settings.save();
            }
            Action::ToggleReactive => {
                self.settings.reactive = !self.settings.reactive;
                let _ = self.settings.save();
            }
            Action::ToggleHideFullscreen => {
                self.settings.hide_in_fullscreen = !self.settings.hide_in_fullscreen;
                let _ = self.settings.save();
            }
            Action::SetCity { city } => {
                self.settings.city = city.trim().to_string();
                let _ = self.settings.save();
                // The weather is asked for again with the new city.
                self.last_weather = Instant::now() - std::time::Duration::from_secs(600);
                self.ask_for_weather();
            }
            Action::ToggleFeature { id } => {
                if let Ok(id) = id.parse::<FeatureId>() {
                    let on = !self.features.is_enabled(id);
                    self.set_feature(id, on);
                }
            }
            Action::AgentAnswer { decision } => {
                let decision = match decision.as_str() {
                    "always" => AgentDecision::Always,
                    "deny" => AgentDecision::Deny,
                    _ => AgentDecision::Allow,
                };
                if let Some(agents) = self.modules.agents.as_mut() {
                    agents.decide_first(decision);
                }
            }
            Action::ToggleOpenCode => {
                let installed = modules::agents::opencode::is_installed();
                let result = if installed {
                    modules::agents::opencode::uninstall()
                } else {
                    modules::agents::opencode::install().map(|_| ())
                };
                match result {
                    Ok(()) => {
                        let key = if installed {
                            "agent.opencode.remove"
                        } else {
                            "agent.opencode.install"
                        };
                        let text = self.loc.t(key);
                        self.say(text);
                    }
                    Err(e) => self.say(e),
                }
            }
            Action::ToggleClaude => {
                let installed = modules::agents::claude::is_installed();
                let result = if installed {
                    modules::agents::claude::uninstall()
                } else {
                    modules::agents::claude::install()
                };
                match result {
                    Ok(()) => {
                        let key = if installed {
                            "agent.disconnect"
                        } else {
                            "agent.connect"
                        };
                        let text = self.loc.t(key);
                        self.say(text);
                    }
                    Err(e) => self.say(e),
                }
            }
            Action::OpenCommand => {
                self.open_request = self.open_request.wrapping_add(1);
            }
            Action::Screenshot => match atoll_win::screenshot::save_to_pictures() {
                Ok(path) => {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let saved = self.loc.t("common.saved");
                    self.say(format!("{saved} · {name}"));
                }
                Err(e) => self.say(e.to_string()),
            },
        }
    }

    /// Everything the frontend needs to draw the island right now.
    pub fn snapshot(&self) -> Snapshot {
        let time = LocalTime::now();
        let pages: Vec<PageView> = Page::ALL
            .into_iter()
            .filter(|page| self.page_visible(*page))
            .map(|page| PageView {
                id: page_id(page).to_string(),
                title: self.loc.t(page.title_key()),
            })
            .collect();

        let mut labels = std::collections::BTreeMap::new();
        for key in LABELS {
            labels.insert((*key).to_string(), self.loc.t(key));
        }
        for id in FeatureId::ALL {
            let key = format!("feature.{}", id.as_str());
            labels.insert(key.clone(), self.loc.t(&key));
        }

        Snapshot {
            version: atoll_core::VERSION.to_string(),
            clock: time.clock(),
            date: format!("{:02}.{:02}.{}", time.day, time.month, time.year),
            page: page_id(self.page).to_string(),
            pages,
            message: self.message.as_ref().map(|(text, _)| text.clone()),
            open_request: self.open_request,
            toast: self.toast.as_ref().map(|(toast, _)| ToastView {
                app: clip(&toast.app, 30),
                title: clip(&toast.title, 60),
                body: clip(&toast.body, 120),
            }),
            media: self.media_view(),
            weather: self.weather_view(),
            timer: self.timer_view(),
            notes: self
                .modules
                .notes
                .as_ref()
                .map(|notes| notes.items.iter().map(|n| n.text.clone()).collect())
                .unwrap_or_default(),
            clipboard: self
                .modules
                .clipboard
                .as_ref()
                .map(|clipboard| {
                    clipboard
                        .items
                        .iter()
                        .map(|item| ClipView {
                            text: clip(&item.text.replace('\n', " "), 120),
                            ago: ago(item.at),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            reminders: self.reminders_view(),
            stats: StatsView {
                cpu: self.stats.cpu,
                ram_share: if self.stats.ram_total > 0 {
                    (self.stats.ram_used as f32 / self.stats.ram_total as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                },
                ram_text: format!(
                    "{:.1} / {:.1} GB",
                    self.stats.ram_used as f32 / 1_073_741_824.0,
                    self.stats.ram_total as f32 / 1_073_741_824.0
                ),
                battery: self.stats.battery,
                charging: self.stats.charging,
            },
            settings: self.settings_view(),
            features: self.features_view(),
            agents: self.agents_view(),
            commands: self.commands_view(),
            labels,
        }
    }

    // ---- the views ----------------------------------------------------

    fn media_view(&self) -> MediaView {
        let media = &self.media_state;
        MediaView {
            title: clip(&media.title, 60),
            artist: clip(&media.artist, 60),
            source: clip(&media.source, 40),
            playing: media.playing,
            position: format_duration(media.position),
            duration: format_duration(media.duration),
            progress: if media.duration > 0.0 {
                (media.position / media.duration).clamp(0.0, 1.0) as f32
            } else {
                0.0
            },
            empty: media.is_empty(),
            lyrics: self.lyrics.as_ref().and_then(|text| {
                text.lines()
                    .find(|line| !line.trim().is_empty())
                    .map(|line| clip(line, 120))
            }),
        }
    }

    fn weather_view(&self) -> WeatherView {
        let weather = &self.weather;
        WeatherView {
            empty: weather.is_empty(),
            city: weather.city.clone(),
            temperature: format!("{}°", weather.temperature.round() as i32),
            feels_like: format!("{}°", weather.feels_like.round() as i32),
            humidity: format!("{}%", weather.humidity),
            pressure: format!("{} hPa", weather.pressure),
            wind: format!("{} km/h", weather.wind.round() as i32),
            uv: format!("{:.1}", weather.uv),
            hourly: weather
                .hourly
                .iter()
                .take(10)
                .map(|hour| HourView {
                    label: hour.time.get(11..16).unwrap_or("--:--").to_string(),
                    temperature: format!("{}°", hour.temperature.round() as i32),
                })
                .collect(),
        }
    }

    fn timer_view(&self) -> TimerView {
        let Some(timers) = self.modules.timers.as_ref() else {
            return TimerView::default();
        };
        let state = &timers.state;
        TimerView {
            present: true,
            kind: match state.kind {
                TimerKind::Timer => "timer",
                TimerKind::Pomodoro => "pomodoro",
                TimerKind::Stopwatch => "stopwatch",
            }
            .to_string(),
            text: format_duration(state.remaining),
            progress: state.progress() as f32,
            running: state.running,
            can_pick_minutes: state.kind == TimerKind::Timer,
        }
    }

    fn reminders_view(&self) -> Vec<ReminderView> {
        self.modules
            .calendar
            .as_ref()
            .map(|calendar| {
                calendar
                    .upcoming()
                    .into_iter()
                    .map(|(title, minutes)| ReminderView {
                        title: clip(&title, 60),
                        when: if minutes < 60 {
                            format!("{minutes} min")
                        } else {
                            format!("{} h", minutes / 60)
                        },
                        minutes,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn settings_view(&self) -> SettingsView {
        let language = atoll_core::i18n::LANGUAGES
            .iter()
            .find(|(code, _)| *code == self.loc.lang())
            .map(|(_, name)| name.to_string())
            .unwrap_or_else(|| self.loc.lang().to_string());
        SettingsView {
            dark: self.settings.dark_theme,
            theme_name: self.loc.t(if self.settings.dark_theme {
                "settings.theme.dark"
            } else {
                "settings.theme.light"
            }),
            glass: self.glass_on(),
            glass_tint: self.settings.glass_tint.clamp(0, 100) as u8,
            character: self.settings.character.clone(),
            character_name: self
                .loc
                .t(&format!("character.{}", self.settings.character)),
            reactive: self.settings.reactive,
            hide_in_fullscreen: self.settings.hide_in_fullscreen,
            language,
            fps: if self.settings.fps == 0 {
                "∞".to_string()
            } else {
                self.settings.fps.to_string()
            },
            city: self.settings.city.clone(),
        }
    }

    fn features_view(&self) -> Vec<FeatureView> {
        FeatureId::ALL
            .into_iter()
            .map(|id| {
                let blocked = self.features.blocked_by(id).map(|other| {
                    let name = self.loc.t(&format!("feature.{}", other.as_str()));
                    self.loc.tf("feature.blocked_by", &[&name])
                });
                FeatureView {
                    id: id.as_str().to_string(),
                    title: self.loc.t(&format!("feature.{}", id.as_str())),
                    on: self.features.is_enabled(id),
                    blocked,
                }
            })
            .collect()
    }

    fn agents_view(&self) -> AgentsView {
        let (running, pending) = match self.modules.agents.as_ref() {
            Some(agents) => (
                agents.is_running(),
                agents.first_pending().map(|request| PendingView {
                    tool: clip(&request.tool, 40),
                    details: clip(&request.details.replace('\n', " "), 90),
                    project: request.project.clone(),
                }),
            ),
            None => (false, None),
        };
        let opencode = self
            .features
            .is_enabled(FeatureId::OpenCode)
            .then(|| {
                let (installed, where_) = modules::agents::opencode::status();
                PluginView {
                    installed,
                    location: where_,
                }
            });
        let claude = self
            .features
            .is_enabled(FeatureId::ClaudeCode)
            .then(|| PluginView {
                installed: modules::agents::claude::is_installed(),
                location: modules::agents::claude::script_path()
                    .to_string_lossy()
                    .to_string(),
            });
        AgentsView {
            bridge: self.modules.agents.is_some(),
            running,
            port: modules::agents::BRIDGE_PORT,
            pending,
            opencode,
            claude,
        }
    }

    fn commands_view(&self) -> Vec<CommandView> {
        let mut commands = Vec::new();
        for page in Page::ALL.into_iter().filter(|page| self.page_visible(*page)) {
            commands.push(CommandView {
                title: self.loc.t(page.title_key()),
                hint: self.loc.t("command.open_page"),
                action: serde_json::json!({ "kind": "set_page", "page": page_id(page) }),
            });
        }
        let extra = [
            ("command.theme", "command.theme_hint", "toggle_theme"),
            ("command.glass", "command.glass_hint", "toggle_glass"),
            ("command.character", "command.character_hint", "cycle_character"),
            ("command.screenshot", "command.screenshot_hint", "screenshot"),
            (
                "command.clear_clipboard",
                "command.clear_clipboard_hint",
                "clear_clipboard",
            ),
        ];
        for (title, hint, kind) in extra {
            commands.push(CommandView {
                title: self.loc.t(title),
                hint: self.loc.t(hint),
                action: serde_json::json!({ "kind": kind }),
            });
        }
        commands
    }

    // ---- what the island can do ---------------------------------------

    fn page_visible(&self, page: Page) -> bool {
        match page.feature() {
            Some(feature) => self.features.is_enabled(feature),
            None => true,
        }
    }

    /// Whether the frosted glass is on: the module is switched on and so is
    /// the setting.
    fn glass_on(&self) -> bool {
        self.features.is_enabled(FeatureId::Glass) && self.settings.glass
    }

    /// What the shell around the window has to match: the glass, the tray icon
    /// and the shortcuts.
    pub fn shell_view(&self) -> ShellView {
        ShellView {
            glass: self.glass_on(),
            dark: self.settings.dark_theme,
            hotkeys: self.features.is_enabled(FeatureId::Hotkeys),
            tray: self.features.is_enabled(FeatureId::Tray),
        }
    }

    /// Read the Windows notifications, every two seconds, when the module and
    /// the setting are on.
    fn poll_notifications(&mut self, now: Instant) {
        let wanted =
            self.features.is_enabled(FeatureId::Notifications) && self.settings.mirror_notifications;
        if !wanted {
            self.notifier = None;
            self.toast = None;
            return;
        }
        if now.duration_since(self.last_notifications) > std::time::Duration::from_secs(2) {
            self.last_notifications = now;
            if self.notifier.is_none() && !self.notifier_failed {
                match atoll_win::notifications::Listener::new() {
                    Ok(listener) => self.notifier = Some(listener),
                    Err(_) => {
                        self.notifier_failed = true;
                        let text = self.loc.t("notify.denied");
                        self.say(text);
                    }
                }
            }
            if let Some(listener) = self.notifier.as_mut() {
                // The newest one stays on screen.
                if let Some(toast) = listener.poll().pop() {
                    self.toast = Some((toast, now));
                }
            }
        }
        if let Some((_, since)) = self.toast.as_ref() {
            if since.elapsed() > std::time::Duration::from_secs(8) {
                self.toast = None;
            }
        }
    }

    /// Show a short message on the island.
    fn say(&mut self, text: impl Into<String>) {
        self.message = Some((text.into(), Instant::now()));
    }

    /// Connect to the media controls when the music module is on.
    fn start_media(&mut self) {
        if !self.features.is_enabled(FeatureId::Media) {
            self.media = None;
            return;
        }
        if self.media.is_some() {
            return;
        }
        let mut service = atoll_win::smtc::MediaService::new();
        match service.init() {
            Ok(()) => self.media = Some(service),
            Err(e) => eprintln!("[atoll] the media controls are not available: {e}"),
        }
    }

    /// Switch a module on or off and remember it.
    fn set_feature(&mut self, id: FeatureId, on: bool) {
        self.features.set(id, on);
        self.modules.apply(&self.features);
        self.save_features();
        self.settings.remember_disabled(&self.features);
        let _ = self.settings.save();
        if id == FeatureId::Media {
            self.start_media();
        }
        if id == FeatureId::Notifications {
            self.notifier = None;
            self.notifier_failed = false;
            self.toast = None;
        }
        // A page whose module is gone is not shown any more.
        if let Some(feature) = self.page.feature() {
            if !self.features.is_enabled(feature) {
                self.page = Page::Home;
            }
        }
    }

    /// Write the feature switches to `features.toml`.
    fn save_features(&self) {
        let path = paths::features_file();
        if let Some(parent) = path.parent() {
            paths::ensure_dir(parent);
        }
        let file = features::snapshot(&self.features);
        let _ = std::fs::write(&path, file.to_toml());
    }

    /// Put the reminders of the settings file into the calendar.
    fn load_reminders(&mut self) {
        let Some(calendar) = self.modules.calendar.as_mut() else {
            return;
        };
        if !calendar.reminders.is_empty() {
            self.saved_reminders = calendar.reminders.clone();
            return;
        }
        calendar.reminders = self.settings.reminders.clone();
        calendar.reminders.sort_by_key(|r| r.at);
        self.saved_reminders = calendar.reminders.clone();
    }

    /// Write the reminders back to the settings file when they changed.
    fn save_reminders(&mut self) {
        let Some(calendar) = self.modules.calendar.as_ref() else {
            return;
        };
        if calendar.reminders == self.saved_reminders {
            return;
        }
        self.saved_reminders = calendar.reminders.clone();
        self.settings.reminders = calendar.reminders.clone();
        let _ = self.settings.save();
    }

    /// Ask the worker for the lyrics of the current song.
    fn ask_for_lyrics(&mut self) {
        let title = self.media_state.title.clone();
        let artist = self.media_state.artist.clone();
        if title.is_empty() {
            return;
        }
        let key = modules::net::lyrics_key(&title, &artist);
        if key == self.lyrics_key {
            return;
        }
        self.lyrics_key = key;
        if let Some(net) = self.modules.net.as_ref() {
            net.request(modules::net::Job::Lyrics { title, artist });
        }
    }

    /// Ask the worker for the weather.
    fn ask_for_weather(&mut self) {
        let city = self.settings.city.trim().to_string();
        if city.is_empty() {
            return;
        }
        if let Some(net) = self.modules.net.as_ref() {
            net.request(modules::net::Job::Weather(city));
        }
    }

    /// Take the answers of the worker.
    fn take_network_answers(&mut self) {
        let Some(net) = self.modules.net.as_ref() else {
            return;
        };
        while let Some(outcome) = net.poll() {
            match outcome {
                modules::net::Outcome::Weather(weather) => self.weather = weather,
                modules::net::Outcome::Lyrics { key, line } => {
                    if key == self.lyrics_key {
                        self.lyrics = line;
                    }
                }
            }
        }
    }
}

/// Read the feature switches: `features.toml` first, then the settings file.
fn load_features(settings: &mut Settings) -> FeatureSet {
    let mut set = FeatureSet::default();
    let path = paths::features_file();
    if let Ok(text) = std::fs::read_to_string(&path) {
        match features::FeatureFile::parse(&text) {
            Ok(file) => {
                let (from_file, warnings) = features::build_set(&file);
                for warning in warnings {
                    eprintln!("[atoll] {warning}");
                }
                set = from_file;
            }
            Err(e) => eprintln!("[atoll] features.toml is broken ({e}), using the defaults"),
        }
    }
    settings.apply_to(&mut set);
    set
}

/// The stable name of a page in the frontend.
fn page_id(page: Page) -> &'static str {
    match page {
        Page::Home => "home",
        Page::Music => "music",
        Page::Weather => "weather",
        Page::Timers => "timers",
        Page::Clipboard => "clipboard",
        Page::Notes => "notes",
        Page::Calendar => "calendar",
        Page::System => "system",
        Page::Settings => "settings",
        Page::Agents => "agents",
    }
}

/// The page with this name, if there is one.
fn page_from(name: &str) -> Option<Page> {
    Page::ALL
        .into_iter()
        .find(|page| page_id(*page) == name)
}

/// Cut a text to a number of characters.
fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// How long ago something happened, in words.
fn ago(at: i64) -> String {
    let seconds = (atoll_core::models::unix_now() - at).max(0);
    match seconds {
        0..=59 => "now".to_string(),
        60..=3599 => format!("{} min", seconds / 60),
        3600..=86_399 => format!("{} h", seconds / 3600),
        _ => format!("{} d", seconds / 86_400),
    }
}

// ---------------------------------------------------------------------------
// What goes over the bridge. Everything here is plain data with short names,
// because the frontend has a matching set of structures.
// ---------------------------------------------------------------------------

/// Everything the frontend draws.
#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub version: String,
    pub clock: String,
    pub date: String,
    pub page: String,
    pub pages: Vec<PageView>,
    pub message: Option<String>,
    /// Counts the requests to open the panel; the page opens when it changes.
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

/// One dot of the panel.
#[derive(Debug, Clone, Serialize)]
pub struct PageView {
    pub id: String,
    pub title: String,
}

/// The music page and the pill.
#[derive(Debug, Clone, Serialize)]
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

/// The weather page.
#[derive(Debug, Clone, Serialize)]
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

/// One hour of the forecast.
#[derive(Debug, Clone, Serialize)]
pub struct HourView {
    pub label: String,
    pub temperature: String,
}

/// The timer page.
#[derive(Debug, Clone, Default, Serialize)]
pub struct TimerView {
    pub present: bool,
    pub kind: String,
    pub text: String,
    pub progress: f32,
    pub running: bool,
    pub can_pick_minutes: bool,
}

/// An item of the clipboard history.
#[derive(Debug, Clone, Serialize)]
pub struct ClipView {
    pub text: String,
    pub ago: String,
}

/// A reminder that is still ahead.
#[derive(Debug, Clone, Serialize)]
pub struct ReminderView {
    pub title: String,
    pub when: String,
    pub minutes: i64,
}

/// The system page.
#[derive(Debug, Clone, Serialize)]
pub struct StatsView {
    pub cpu: f32,
    pub ram_share: f32,
    pub ram_text: String,
    pub battery: Option<f32>,
    pub charging: bool,
}

/// The look of the island.
#[derive(Debug, Clone, Serialize)]
pub struct SettingsView {
    pub dark: bool,
    pub theme_name: String,
    /// The glass is on: the switch of the module and the setting agree.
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

/// One switch of the settings page.
#[derive(Debug, Clone, Serialize)]
pub struct FeatureView {
    pub id: String,
    pub title: String,
    pub on: bool,
    pub blocked: Option<String>,
}

/// The agents page.
#[derive(Debug, Clone, Serialize)]
pub struct AgentsView {
    pub bridge: bool,
    pub running: bool,
    pub port: u16,
    pub pending: Option<PendingView>,
    pub opencode: Option<PluginView>,
    pub claude: Option<PluginView>,
}

/// A request that waits for an answer.
#[derive(Debug, Clone, Serialize)]
pub struct PendingView {
    pub tool: String,
    pub details: String,
    pub project: String,
}

/// Whether an integration is installed.
#[derive(Debug, Clone, Serialize)]
pub struct PluginView {
    pub installed: bool,
    pub location: String,
}

/// One thing the command bar offers.
#[derive(Debug, Clone, Serialize)]
pub struct CommandView {
    pub title: String,
    pub hint: String,
    /// The action, ready to be sent back as it is.
    pub action: serde_json::Value,
}

/// A Windows notification, as the page draws it.
#[derive(Debug, Clone, Serialize)]
pub struct ToastView {
    pub app: String,
    pub title: String,
    pub body: String,
}

/// What the shell around the window has to match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellView {
    /// The frosted glass behind the island.
    pub glass: bool,
    /// The dark theme; the blur is tinted to fit it.
    pub dark: bool,
    /// The global shortcuts.
    pub hotkeys: bool,
    /// The tray icon.
    pub tray: bool,
}

/// The texts of the tray, in the language of the island.
pub fn shell_labels(language: &str) -> atoll_win::shell::ShellLabels {
    let loc = Loc::new(language);
    atoll_win::shell::ShellLabels {
        tip: loc.t("app.name"),
        hide: loc.t("menu.hide"),
        show: loc.t("menu.show"),
        settings: loc.t("menu.settings"),
        exit: loc.t("menu.exit"),
    }
}

/// The state of the shell before the engine has started, and the language of
/// the labels. It reads the same files the engine reads a moment later.
pub fn initial_shell() -> (ShellView, atoll_win::shell::ShellLabels) {
    let mut settings = Settings::load();
    let features = load_features(&mut settings);
    let language = if settings.language.is_empty() {
        atoll_win::system::user_language()
    } else {
        settings.language.clone()
    };
    let view = ShellView {
        glass: features.is_enabled(FeatureId::Glass) && settings.glass,
        dark: settings.dark_theme,
        hotkeys: features.is_enabled(FeatureId::Hotkeys),
        tray: features.is_enabled(FeatureId::Tray),
    };
    (view, shell_labels(&language))
}
