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
    /// Throw a note away.
    DeleteNote(usize),
    /// Throw a reminder away.
    DeleteReminder(usize),
    /// Pause or continue the music.
    MediaPlayPause,
    /// The next song.
    MediaNext,
    /// The song before this one.
    MediaPrevious,
    /// Take a picture of the screen.
    Screenshot,
    /// Install or remove the OpenCode plugin.
    ToggleOpenCode,
    /// Install or remove the Claude Code hooks.
    ToggleClaude,
    /// Switch a module on or off.
    ToggleFeature(FeatureId),
    /// Switch between the dark and the light theme.
    ToggleTheme,
    /// Switch the frosted glass on or off.
    ToggleGlass,
    /// Choose the next character of the pill.
    CycleCharacter,
    /// Choose the next language.
    CycleLanguage,
    /// Write the name of the city.
    EditCity,
    /// Keep the city that was written.
    SaveCity,
    /// Choose the next frame rate.
    CycleFps,
    /// Switch the lively character on or off.
    ToggleReactive,
    /// Switch hiding in fullscreen games on or off.
    ToggleHideFullscreen,
    /// Open the command bar.
    OpenCommandBar,
    /// Close the command bar.
    CloseCommandBar,
    /// Run the command that is picked.
    RunCommand,
    /// Run the command with this number.
    RunCommandAt(usize),
    /// Pick the command above.
    CommandUp,
    /// Pick the command below.
    CommandDown,
    /// Do nothing, but eat the click.
    None,
}

/// The key codes the island listens to.
///
/// They are the same numbers Windows uses, so the platform crate does not
/// have to translate them.
pub const KEY_BACK: u32 = 0x08;
pub const KEY_RETURN: u32 = 0x0D;
pub const KEY_ESCAPE: u32 = 0x1B;
pub const KEY_UP: u32 = 0x26;
pub const KEY_DOWN: u32 = 0x28;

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
    /// The command bar, when it is open.
    pub command_bar: Option<CommandBar>,
}

/// What the user is writing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    /// A note for the notes page.
    Note,
    /// A reminder for the calendar page.
    Reminder,
    /// The name of the city for the weather.
    City,
}

/// The text the user is writing.
#[derive(Debug, Clone)]
pub struct Input {
    pub kind: InputKind,
    pub text: String,
}

/// The command bar: a field where the user types what they want to do.
#[derive(Debug, Clone, Default)]
pub struct CommandBar {
    /// What the user has typed so far.
    pub query: String,
    /// The number of the command that is picked.
    pub selected: usize,
}

/// One thing the user can pick in the command bar.
#[derive(Debug, Clone)]
pub struct Command {
    /// The name of the command.
    pub title: String,
    /// A short explanation under the name.
    pub hint: String,
    /// What the command does.
    pub action: Action,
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
            command_bar: None,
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
    /// The reminders as they were the last time they were written to the disk.
    saved_reminders: Vec<atoll_core::settings::Reminder>,
    /// When the clock was moved forward the last time; the timers follow it.
    last_tick: Instant,
    /// The slow parts of the tick, each with its own rhythm.
    last_media: Instant,
    last_clipboard: Instant,
    last_system: Instant,
    /// Whether the mouse is tracked for the "it left the window" message.
    pub tracking_mouse: bool,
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
            saved_reminders: Vec::new(),
            last_tick: Instant::now(),
            last_media: Instant::now() - std::time::Duration::from_secs(10),
            last_clipboard: Instant::now() - std::time::Duration::from_secs(10),
            last_system: Instant::now() - std::time::Duration::from_secs(10),
            tracking_mouse: false,
        };
        app.start_media();
        app.load_reminders();
        // The switch file is written on the first start, so the user can see
        // every module and change it without hunting for the file.
        if !paths::features_file().exists() {
            app.save_features();
        }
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
    ///
    /// Without this the reminders would be gone the next time the island
    /// starts.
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
    ///
    /// The timer asks for this many times a second, so nothing that costs real
    /// time may run on every call: the music session, the clipboard and the
    /// system numbers are read on their own slower rhythm, and the timers are
    /// moved by the time that actually passed, not by one tick.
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
                let changed = snapshot.title != self.state.media.title
                    || snapshot.playing != self.state.media.playing
                    || snapshot.artist != self.state.media.artist;
                self.state.media = snapshot;
                if changed {
                    self.refresh_properties();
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
                self.say(self.loc.t("timer.finish"));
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
                self.state.stats = system.stats.clone();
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
        if let Some(net) = self.modules.net.as_ref() {
            net.request(modules::net::Job::Weather(city));
        }    }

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
                self.state.command_bar = None;
                self.state.input = Some(Input {
                    kind: InputKind::Note,
                    text: String::new(),
                });
            }
            Action::AddReminder => {
                self.state.command_bar = None;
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
                        InputKind::City => {
                            // The city is kept by its own action.
                            self.state.input = Some(input);
                            self.do_action(Action::SaveCity);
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
            Action::DeleteNote(index) => {
                if let Some(notes) = self.modules.notes.as_mut() {
                    notes.remove(index);
                }
            }
            Action::DeleteReminder(index) => {
                if let Some(calendar) = self.modules.calendar.as_mut() {
                    calendar.remove(index);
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
            Action::Screenshot => {
                let path = self.take_screenshot();
                match path {
                    Ok(path) => {
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        self.say(format!("{} · {}", self.loc.t("common.saved"), name));
                    }
                    Err(e) => self.say(e),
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
            Action::EditCity => {
                self.state.command_bar = None;
                self.state.input = Some(Input {
                    kind: InputKind::City,
                    text: self.settings.city.clone(),
                });
            }
            Action::SaveCity => {
                let input = self.state.input.take();
                if let Some(input) = input {
                    self.settings.city = input.text.trim().to_string();
                    let _ = self.settings.save();
                    // The weather is asked for again with the new city.
                    self.last_weather = Instant::now() - std::time::Duration::from_secs(600);
                    self.ask_for_weather();
                }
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
            Action::OpenCommandBar => {
                // The bar and the text field would both eat the typing, so
                // opening one puts the other away.
                self.state.input = None;
                self.state.expanded = true;
                let selected = self.state.command_bar.as_ref().map(|b| b.selected);
                let mut bar = self.state.command_bar.take().unwrap_or_default();
                bar.selected = selected.unwrap_or(0);
                self.state.command_bar = Some(bar);
            }
            Action::CloseCommandBar => {
                self.state.command_bar = None;
            }
            Action::RunCommand => {
                self.run_command();
            }
            Action::RunCommandAt(index) => {
                self.run_command_at(index);
            }
            Action::CommandUp => {
                let count = self.matching_commands().len();
                if count > 0 {
                    let bar = self.state.command_bar.as_mut().unwrap();
                    bar.selected = (bar.selected + count - 1) % count;
                }
            }
            Action::CommandDown => {
                let count = self.matching_commands().len();
                if count > 0 {
                    let bar = self.state.command_bar.as_mut().unwrap();
                    bar.selected = (bar.selected + 1) % count;
                }
            }
        }
    }

    /// Every command the island knows, in the order they are shown.
    pub fn all_commands(&self) -> Vec<Command> {
        let mut commands = Vec::new();
        for page in self.visible_pages() {
            commands.push(Command {
                title: self.loc.t(page.title_key()),
                hint: self.loc.t("command.open_page"),
                action: Action::SetPage(page),
            });
        }
        commands.push(Command {
            title: self.loc.t("command.theme"),
            hint: self.loc.t("command.theme_hint"),
            action: Action::ToggleTheme,
        });
        commands.push(Command {
            title: self.loc.t("command.glass"),
            hint: self.loc.t("command.glass_hint"),
            action: Action::ToggleGlass,
        });
        commands.push(Command {
            title: self.loc.t("command.character"),
            hint: self.loc.t("command.character_hint"),
            action: Action::CycleCharacter,
        });
        commands.push(Command {
            title: self.loc.t("command.screenshot"),
            hint: self.loc.t("command.screenshot_hint"),
            action: Action::Screenshot,
        });
        commands.push(Command {
            title: self.loc.t("command.clear_clipboard"),
            hint: self.loc.t("command.clear_clipboard_hint"),
            action: Action::ClearClipboard,
        });
        commands
    }

    /// The commands that match what the user typed.
    pub fn matching_commands(&self) -> Vec<Command> {
        let Some(bar) = self.state.command_bar.as_ref() else {
            return Vec::new();
        };
        let query = bar.query.trim().to_lowercase();
        let all = self.all_commands();
        if query.is_empty() {
            return all;
        }
        all.into_iter()
            .filter(|command| {
                command.title.to_lowercase().contains(&query)
                    || command.hint.to_lowercase().contains(&query)
            })
            .collect()
    }

    /// Run the command that is picked in the command bar.
    pub fn run_command(&mut self) {
        let commands = self.matching_commands();
        let Some(bar) = self.state.command_bar.as_ref() else {
            return;
        };
        if commands.is_empty() {
            return;
        }
        let index = bar.selected.min(commands.len() - 1);
        let Some(command) = commands.get(index).cloned() else {
            return;
        };
        self.state.command_bar = None;
        self.do_action(command.action);
    }

    /// Run the command with the given number.
    pub fn run_command_at(&mut self, index: usize) {
        let commands = self.matching_commands();
        let Some(command) = commands.get(index).cloned() else {
            return;
        };
        self.state.command_bar = None;
        self.do_action(command.action);
    }

    /// A character was typed.
    ///
    /// Returns `true` when the island took the character.
    pub fn on_char(&mut self, ch: char) -> bool {
        if let Some(bar) = self.state.command_bar.as_mut() {
            bar.query.push(ch);
            bar.selected = 0;
            return true;
        }
        if let Some(input) = self.state.input.as_mut() {
            input.text.push(ch);
            return true;
        }
        false
    }

    /// A key was pressed. Returns `true` when the island used the key.
    pub fn on_key(&mut self, key: u32) -> bool {
        // The command bar takes every key while it is open.
        if self.state.command_bar.is_some() {
            match key {
                KEY_RETURN => self.do_action(Action::RunCommand),
                KEY_ESCAPE => self.do_action(Action::CloseCommandBar),
                KEY_BACK => {
                    if let Some(bar) = self.state.command_bar.as_mut() {
                        bar.query.pop();
                        bar.selected = 0;
                    }
                }
                KEY_UP => self.do_action(Action::CommandUp),
                KEY_DOWN => self.do_action(Action::CommandDown),
                _ => return false,
            }
            return true;
        }

        let Some(input) = self.state.input.as_mut() else {
            return false;
        };
        match key {
            KEY_RETURN => {
                let action = match input.kind {
                    InputKind::City => Action::SaveCity,
                    _ => Action::SaveNote,
                };
                self.do_action(action);
            }
            KEY_ESCAPE => self.do_action(Action::CancelNote),
            KEY_BACK => {
                input.text.pop();
            }
            _ => return false,
        }
        true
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

    /// Take a picture of the screen and put it into the pictures folder.
    fn take_screenshot(&mut self) -> Result<std::path::PathBuf, String> {
        atoll_win::screenshot::save_to_pictures()
            .map_err(|e| e.to_string())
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
