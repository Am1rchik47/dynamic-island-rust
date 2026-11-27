//! "Now playing" from every app that talks to the Windows media controls:
//! Spotify, Яндекс Музыка, AIMP, Winamp, the browsers…

use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::core::Interface;
use windows::Foundation::AsyncStatus;
use windows::Foundation::Collections::IVectorView;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};

use atoll_core::models::MediaSnapshot;

/// The media service. It keeps the last known state and hands it out.
pub struct MediaService {
    manager: Option<GlobalSystemMediaTransportControlsSessionManager>,
    state: Arc<Mutex<MediaSnapshot>>,
    /// The session the state came from, so we can read it again later.
    session: Option<GlobalSystemMediaTransportControlsSession>,
}

impl MediaService {
    /// Connect to the Windows media controls.
    pub fn new() -> MediaService {
        MediaService {
            manager: None,
            state: Arc::new(Mutex::new(MediaSnapshot::default())),
            session: None,
        }
    }

    /// The last known state.
    pub fn current(&self) -> MediaSnapshot {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Ask Windows for the media session manager.
    pub fn init(&mut self) -> Result<(), String> {
        // The media controls need an apartment; a multi-threaded one keeps the
        // UI thread free.
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_MULTITHREADED,
            );
        }
        unsafe {
            let op = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                .map_err(|e| format!("RequestAsync: {e}"))?;
            let manager = wait(op).map_err(|e| format!("RequestAsync: {e}"))?;
            self.manager = Some(manager);
            if let Ok(session) = self.manager.as_ref().unwrap().GetCurrentSession() {
                self.attach(session);
            }
        }
        Ok(())
    }

    /// Read the state of the session that is playing.
    ///
    /// Windows keeps pointing at the session that was active last; when the
    /// user starts another player we follow the one that actually plays.
    pub fn poll(&mut self) {
        let manager = match self.manager.as_ref() {
            Some(m) => m,
            None => return,
        };

        // Follow a session that is playing, even when it is not the current one.
        let mut switched = false;
        if let Ok(sessions) = manager.GetSessions() {
            if let Ok(view) = sessions.cast::<IVectorView<GlobalSystemMediaTransportControlsSession>>() {
                for index in 0..view.Size().unwrap_or(0) {
                    let Ok(session) = view.GetAt(index) else {
                        continue;
                    };
                    if !is_playing(&session) {
                        continue;
                    }
                    let same = self
                        .session
                        .as_ref()
                        .map(|s| s.SourceAppUserModelId().ok() == session.SourceAppUserModelId().ok())
                        .unwrap_or(false);
                    if !same {
                        self.attach(session);
                        switched = true;
                    }
                    break;
                }
            }
        }
        if switched {
            return;
        }

        if let Some(session) = self.session.as_ref() {
            self.read_playback(session);
            self.read_timeline(session);
        }
    }

    /// Read the title and the artist of the session.
    pub fn refresh_properties(&mut self) {
        let session = match self.session.as_ref() {
            Some(s) => s,
            None => return,
        };
        unsafe {
            let Ok(op) = session.TryGetMediaPropertiesAsync() else {
                return;
            };
            let Ok(props) = wait(op) else { return };
            let title = props.Title().map(|t| t.to_string()).unwrap_or_default();
            let artist = props.Artist().map(|a| a.to_string()).unwrap_or_default();

            if let Ok(mut state) = self.state.lock() {
                state.title = title;
                state.artist = artist;
            }
        }
    }

    /// Start a new session.
    fn attach(&mut self, session: GlobalSystemMediaTransportControlsSession) {
        let source = session
            .SourceAppUserModelId()
            .map(|s| s.to_string())
            .unwrap_or_default();
        let pretty = pretty_app_name(&source);
        if let Ok(mut state) = self.state.lock() {
            *state = MediaSnapshot {
                source: pretty,
                ..Default::default()
            };
        }
        self.session = Some(session);
        let session = self.session.as_ref().unwrap();
        self.read_playback(session);
        self.read_timeline(session);
        self.refresh_properties();
    }

    /// Read whether the session plays.
    fn read_playback(&self, session: &GlobalSystemMediaTransportControlsSession) {
        let playing = is_playing(session);
        if let Ok(mut state) = self.state.lock() {
            state.playing = playing;
        }
    }

    /// Read how far the song is and how long it is.
    fn read_timeline(&self, session: &GlobalSystemMediaTransportControlsSession) {
        let timeline = session.GetTimelineProperties().ok();
        if let Ok(mut state) = self.state.lock() {
            if let Some(t) = timeline {
                let start = t.StartTime().map(|s| s.Duration).unwrap_or(0);
                let end = t.EndTime().map(|s| s.Duration).unwrap_or(0);
                state.duration = ((end - start).max(0) as f64) / 10_000_000.0;
                let position = t.Position().map(|s| s.Duration).unwrap_or(0);
                state.position = ((position - start).max(0) as f64) / 10_000_000.0;
            }
        }
    }

    /// Play or pause.
    pub fn toggle_play_pause(&mut self) {
        if let Some(session) = self.session.as_ref() {
            let _ = session.TryTogglePlayPauseAsync();
        }
    }

    /// The next song.
    pub fn next(&mut self) {
        if let Some(session) = self.session.as_ref() {
            let _ = session.TrySkipNextAsync();
        }
    }

    /// The previous song.
    pub fn previous(&mut self) {
        if let Some(session) = self.session.as_ref() {
            let _ = session.TrySkipPreviousAsync();
        }
    }
}

/// Whether the session is playing right now.
fn is_playing(session: &GlobalSystemMediaTransportControlsSession) -> bool {
    session
        .GetPlaybackInfo()
        .ok()
        .and_then(|info| info.PlaybackStatus().ok())
        .map(|status| {
            status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing
        })
        .unwrap_or(false)
}

/// The name of the app that plays the music, made readable.
pub fn pretty_app_name(id: &str) -> String {
    if id.is_empty() {
        return String::new();
    }
    // Installed web apps look like "MSEdge._crx_abc".
    if let Some(pos) = id.to_ascii_lowercase().find("._crx_") {
        let base = &id[..pos];
        let name = if base.eq_ignore_ascii_case("msedge") {
            "Edge"
        } else {
            base
        };
        return format!("{name} · веб-приложение");
    }
    let mut name = id.to_string();
    if let Some(bang) = name.rfind('!') {
        name = name[bang + 1..].to_string();
    }
    if name.to_ascii_lowercase().ends_with(".exe") {
        name.truncate(name.len() - 4);
    }
    name = name.replace("App", "");
    let name = name.trim();
    if name.is_empty() {
        return String::new();
    }
    // Some players report a hash instead of a name.
    if name.len() >= 12 && name.chars().all(|c| c.is_ascii_hexdigit()) {
        return "Браузер".to_string();
    }
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// Wait for an asynchronous call to finish.
pub(crate) unsafe fn wait<T: windows::core::RuntimeType>(
    op: windows::Foundation::IAsyncOperation<T>,
) -> Result<T, windows::core::Error> {
    loop {
        let status = op.Status()?;
        match status {
            AsyncStatus::Completed => break,
            AsyncStatus::Canceled => {
                return Err(windows::core::Error::new(
                    windows::core::HRESULT(0x8000139F_u32 as i32),
                    "canceled",
                ))
            }
            _ => std::thread::sleep(Duration::from_millis(15)),
        }
    }
    op.GetResults()
}
