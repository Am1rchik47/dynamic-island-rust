//! The state of the island and everything that happens to it.

use std::time::Instant;

use atoll_core::features::{self, FeatureId, FeatureSet};
use atoll_core::i18n::Loc;
use atoll_core::models::{
    AgentDecision, AgentRequest, ClipboardEntry, LocalTime, MediaSnapshot, Note, Page, SystemStats,
    TimerState, Weather,
};
use atoll_core::paths;
use atoll_core::Settings;

use crate::draw::Rect;
use crate::modules::{self, agents::AgentHub, Modules};

/// What the island can be asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Open or close the island.
    ToggleExpand,
    /// Go to a page.
    SetPage(Page),
    /// The previous page.
    PrevPage,
    /// The next page.
    NextPage,
    /// Answer a permission request.
    Allow,
    Always,
    Deny,
    /// Start, pause or reset the timer.
    TimerToggle,
    TimerReset,
    /// Switch between the timer kinds.
    TimerKind(u8),
    /// Add a note.
    AddNote,
    /// Write a reminder.
    AddReminder,
    /// Save what the user is writing.
    SaveNote,
    /// Throw away what the user is writing.
    CancelNote,
    /// Set the length of the timer, in minutes.
    SetMinutes(u32),
    /// Copy an item of the clipboard history back.
    CopyClipboard(usize),
    /// Forget the clipboard history.
    ClearClipboard,
    /// Install or remove the OpenCode plugin.
    ToggleOpenCode,
    /// Install or remove the Claude Code hooks.
    ToggleClaude,
    /// Switch a module on or off.
    ToggleFeature(FeatureId),
    /// Do nothing, but eat the click.
    None,
}

/// A place on the island that does something when it is clicked.
#[derive(Debug, Clone)]
pub struct HitArea {
    pub rect: Rect,
    pub action: Action,
    /// The page the area belongs to; `None` means it is always there.
    pub page: Option<Page>,
}

/// The live state of the island.
pub struct State {
    /// Whether the island is open.
    pub expanded: bool,
    /// The page that is shown.
    pub page: Page,
    /// The mouse is over the island.
    pub hover: bool,
    /// Where the mouse is, in the picture of the island.
    pub cursor: Option<(f32, f32)>,
    pub media: MediaSnapshot,
    pub weather: Weather,
    /// The words of the song that is playing.
    pub lyrics: Option<String>,
    /// The song the lyrics belong to.
    pub lyrics_key: String,
    pub stats: SystemStats,
    /// A short text that is shown for a moment.
    pub message: Option<(String, Instant)>,
    /// The note that is being written, when the user is writing one.
    pub input: Option<Input>,
    /// The areas that can be clicked.
    pub hits: Vec<HitArea>,
    /// The last time the mouse was over the island.
    pub last_hover: Instant,
}

/// What the user is writing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    /// A note for the notes page.
    Note,
    /// A reminder for the calendar page.
    Reminder,
}

/// The text the user is writing.
#[derive(Debug, Clone)]
pub struct Input {
    pub kind: InputKind,
    pub text: String,
}

impl Default for State {
    fn default() -> Self {
        State {
            expanded: false,
            page: Page::Home,
            hover: false,
            cursor: None,
            media: MediaSnapshot::default(),
            weather: Weather::default(),
            lyrics: None,
            lyrics_key: String::new(),
            stats: SystemStats::default(),
            message: None,
            input: None,
            hits: Vec::new(),
            last_hover: Instant::now(),
        }
    }
}

/// The island.
pub struct App {
    pub settings: Settings,
    pub features: FeatureSet,
    pub loc: Loc,
    pub modules: Modules,
    pub state: State,
    /// The music player, when the media module is switched on.
    pub media: Option<atoll_win::smtc::MediaService>,
    /// When the weather was asked for the last time.
    last_weather: Instant,
    /// When the lyrics were asked for the last time.
    last_lyrics: Instant,
    /// When the weather was asked for.
    weather_asked: bool,
}

impl App {
    /// Read the settings, the feature switches and the modules and start.
    pub fn new() -> App {
        let mut settings = Settings::load();
        let features = load_features(&mut settings);

        let lang = if settings.language.is_empty() {
            atoll_win::system::user_language()
        } else {
            settings.language.clone()
        };
        let loc = Loc::new(&lang);
        let modules = Modules::build(&features);

        let mut app = App {
            settings,
            features,
            loc,
            modules,
            state: State::default(),
            media: None,
            last_weather: Instant::now() - std::time::Duration::from_secs(600),
            last_lyrics: Instant::now() - std::time::Duration::from_secs(600),
            weather_asked: false,
        };
        app.start_media();
        app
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
            Err(e) => {
                eprintln!("[atoll] the media controls are not available: {e}");
            }
        }
    }

    /// Switch a module on or off and remember it.
    pub fn set_feature(&mut self, id: FeatureId, on: bool) {
        self.features.set(id, on);
        self.modules.apply(&self.features);
        self.save_features();
        self.settings.remember_disabled(&self.features);
        let _ = self.settings.save();
        if id == FeatureId::Media {
            self.start_media();
        }
        // A page whose module is gone is not shown any more.
        if let Some(feature) = self.state.page.feature() {
            if !self.features.is_enabled(feature) {
                self.state.page = Page::Home;
            }
        }
    }

    /// Write the feature switches to `features.toml`.
    pub fn save_features(&self) {
        let path = paths::features_file();
        paths::ensure_dir(path.parent().unwrap());
        let file = features::snapshot(&self.features);
        let _ = std::fs::write(&path, file.to_toml());
    }

    /// Show a short message on the island.
    pub fn say(&mut self, text: impl Into<String>) {
        self.state.message = Some((text.into(), Instant::now()));
    }

    /// The pages that are shown right now.
    pub fn visible_pages(&self) -> Vec<Page> {
        Page::ALL
            .into_iter()
            .filter(|page| match page.feature() {
                Some(feature) => self.features.is_enabled(feature),
                None => true,
            })
            .collect()
    }

    /// Move the clock forward.
    pub fn tick(&mut self) {
        let now = Instant::now();

        // The music.
        if let Some(media) = self.media.as_mut() {
            media.poll();
            let snapshot = media.current();
            let changed = snapshot.title != self.state.media.title
                || snapshot.playing != self.state.media.playing
                || snapshot.artist != self.state.media.artist;
            self.state.media = snapshot;
            if changed {
                self.refresh_properties();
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

        // The timers.
        if let Some(timers) = self.modules.timers.as_mut() {
            timers.tick(1.0);
            if timers.finished {
                timers.finished = false;
                self.say(self.loc.t("timer.finish"));
            }
        }

        // The clipboard.
        if let Some(clipboard) = self.modules.clipboard.as_mut() {
            clipboard.poll();
        }

        // The calendar.
        if let Some(calendar) = self.modules.calendar.as_mut() {
            for title in calendar.poll() {
                self.say(title);
            }
        }

        // The system numbers.
        if let Some(system) = self.modules.system.as_mut() {
            system.poll();
            self.state.stats = system.stats.clone();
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

        // A message that is shown for a moment.
        if let Some((_, when)) = self.state.message.as_ref() {
            if when.elapsed() > std::time::Duration::from_secs(4) {
                self.state.message = None;
            }
        }
    }

    /// Ask for the title of the song that is playing.
    fn refresh_properties(&mut self) {
        if let Some(media) = self.media.as_mut() {
            media.refresh_properties();
        }
    }

    /// Ask the worker for the lyrics of the current song.
    fn ask_for_lyrics(&mut self) {
        let title = self.state.media.title.clone();
        let artist = self.state.media.artist.clone();
        if title.is_empty() {
            return;
        }
        let key = modules::net::lyrics_key(&title, &artist);
        if key == self.state.lyrics_key {
            return;
        }
        self.state.lyrics_key = key.clone();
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
        self.weather_asked = true;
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
                modules::net::Outcome::Weather(weather) => {
                    self.state.weather = weather;
                }
                modules::net::Outcome::Lyrics { key, line } => {
                    if key == self.state.lyrics_key {
                        self.state.lyrics = line;
                    }
                }
            }
        }
    }

    /// The mouse moved somewhere over the island.
    pub fn on_mouse_move(&mut self, x: f32, y: f32) {
        self.state.cursor = Some((x, y));
        self.state.hover = true;
        self.state.last_hover = Instant::now();
    }

    /// The mouse left the island.
    pub fn on_mouse_leave(&mut self) {
        self.state.cursor = None;
        self.state.hover = false;
    }

    /// The user clicked somewhere on the island.
    pub fn on_click(&mut self, x: f32, y: f32) {
        let action = self
            .state
            .hits
            .iter()
            .rev()
            .find(|hit| {
                hit.rect.contains(x, y)
                    && hit.page.map(|p| p == self.state.page).unwrap_or(true)
            })
            .map(|hit| hit.action)
            .unwrap_or(Action::None);
        self.do_action(action);
    }

    /// Do something.
    pub fn do_action(&mut self, action: Action) {
        match action {
            Action::None => {}
            Action::ToggleExpand => {
                self.state.expanded = !self.state.expanded;
            }
            Action::SetPage(page) => {
                self.state.page = page;
                self.state.expanded = true;
            }
            Action::PrevPage => {
                let pages = self.visible_pages();
                if let Some(index) = pages.iter().position(|p| *p == self.state.page) {
                    self.state.page = pages[(index + pages.len() - 1) % pages.len()];
                }
            }
            Action::NextPage => {
                let pages = self.visible_pages();
                if let Some(index) = pages.iter().position(|p| *p == self.state.page) {
                    self.state.page = pages[(index + 1) % pages.len()];
                }
            }
            Action::Allow => self.answer(AgentDecision::Allow),
            Action::Always => self.answer(AgentDecision::Always),
            Action::Deny => self.answer(AgentDecision::Deny),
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
            Action::TimerKind(kind) => {
                if let Some(timers) = self.modules.timers.as_mut() {
                    timers.set_kind(match kind {
                        1 => atoll_core::models::TimerKind::Pomodoro,
                        2 => atoll_core::models::TimerKind::Stopwatch,
                        _ => atoll_core::models::TimerKind::Timer,
                    });
                }
            }
            Action::AddNote => {
                self.state.input = Some(Input {
                    kind: InputKind::Note,
                    text: String::new(),
                });
            }
            Action::AddReminder => {
                self.state.input = Some(Input {
                    kind: InputKind::Reminder,
                    text: String::new(),
                });
            }
            Action::SetMinutes(minutes) => {
                if let Some(timers) = self.modules.timers.as_mut() {
                    timers.set_minutes(minutes as f64);
                }
            }
            Action::SaveNote => {
                let input = self.state.input.take();
                if let Some(input) = input {
                    match input.kind {
                        InputKind::Note => {
                            if let Some(notes) = self.modules.notes.as_mut() {
                                notes.add(&input.text);
                            }
                        }
                        InputKind::Reminder => {
                            if let Some(calendar) = self.modules.calendar.as_mut() {
                                if !calendar.add(&input.text) {
                                    self.say(self.loc.t("common.error"));
                                }
                            }
                        }
                    }
                }
            }
            Action::CancelNote => {
                self.state.input = None;
            }
            Action::CopyClipboard(index) => {
                if let Some(clipboard) = self.modules.clipboard.as_ref() {
                    clipboard.copy(index);
                    self.say(self.loc.t("common.copy"));
                }
            }
            Action::ClearClipboard => {
                if let Some(clipboard) = self.modules.clipboard.as_mut() {
                    clipboard.clear();
                }
            }
            Action::ToggleOpenCode => {
                let installed = crate::modules::agents::opencode::is_installed();
                let result = if installed {
                    crate::modules::agents::opencode::uninstall()
                } else {
                    crate::modules::agents::opencode::install().map(|_| ())
                };
                match result {
                    Ok(()) => {
                        let text = if installed {
                            self.loc.t("agent.opencode.remove")
                        } else {
                            self.loc.t("agent.opencode.install")
                        };
                        self.say(text);
                    }
                    Err(e) => self.say(e),
                }
            }
            Action::ToggleClaude => {
                let installed = crate::modules::agents::claude::is_installed();
                let result = if installed {
                    crate::modules::agents::claude::uninstall()
                } else {
                    crate::modules::agents::claude::install()
                };
                match result {
                    Ok(()) => {
                        self.say(if installed {
                            self.loc.t("agent.disconnect")
                        } else {
                            self.loc.t("agent.connect")
                        });
                    }
                    Err(e) => self.say(e),
                }
            }
            Action::ToggleFeature(id) => {
                let on = !self.features.is_enabled(id);
                self.set_feature(id, on);
            }
        }
    }

    /// Answer the permission request that is on top.
    fn answer(&mut self, decision: AgentDecision) {
        let Some(agents) = self.modules.agents.as_mut() else {
            return;
        };
        if agents.pending().is_empty() {
            return;
        }
        let id = agents.pending()[0].0.clone();
        agents.decide(&id, decision);
    }

    /// The request the island is waiting for.
    pub fn pending_request(&self) -> Option<&AgentRequest> {
        self.modules.agents.as_ref().and_then(|a| a.first_pending())
    }

    /// The bridge of the agents.
    #[allow(dead_code)]
    pub fn agents(&self) -> Option<&AgentHub> {
        self.modules.agents.as_ref()
    }

    /// The clock.
    pub fn time(&self) -> LocalTime {
        LocalTime::now()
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
    // The settings file remembers the switches too, so a user who deleted
    // `features.toml` does not get everything back at once.
    settings.apply_to(&mut set);
    set
}

/// The items of the clipboard history.
pub fn clipboard_items(modules: &Modules) -> &[ClipboardEntry] {
    modules
        .clipboard
        .as_ref()
        .map(|c| c.items.as_slice())
        .unwrap_or(&[])
}

/// The notes.
pub fn notes(modules: &Modules) -> &[Note] {
    modules
        .notes
        .as_ref()
        .map(|n| n.items.as_slice())
        .unwrap_or(&[])
}

/// The timer.
pub fn timer(modules: &Modules) -> Option<&TimerState> {
    modules.timers.as_ref().map(|t| &t.state)
}
