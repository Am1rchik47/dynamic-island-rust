//! Windows notifications, read so the island can show them.
//!
//! The notification listener of Windows hands out the toasts that are in the
//! action center. It needs the user's permission (Settings, Privacy,
//! Notifications), and the documentation of the API describes it for packaged
//! apps with the listener capability in the manifest. Whether a plain
//! executable gets an answer is something only a real Windows machine can say,
//! so every call here fails quietly: when the listener is not available, the
//! island simply has nothing to show.

use std::collections::HashSet;

use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{NotificationKinds, UserNotification};

use crate::smtc::wait;

/// One notification, reduced to the three things the island shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    /// The program the notification came from.
    pub app: String,
    /// The first line.
    pub title: String,
    /// The lines below it, joined.
    pub body: String,
}

/// Why the listener could not be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    /// The user said no, or has not said yes yet.
    NoAccess,
    /// Windows did not give the listener to this program at all.
    NoListener,
}

/// A reader of the action center.
pub struct Listener {
    listener: UserNotificationListener,
    /// The ids that were handed out already.
    seen: HashSet<u32>,
    /// The first read only learns what is there; it does not announce it.
    primed: bool,
}

impl Listener {
    /// Connect to the listener and ask for permission.
    pub fn new() -> Result<Listener, Unavailable> {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_MULTITHREADED,
            );
            let listener =
                UserNotificationListener::Current().map_err(|_| Unavailable::NoListener)?;
            let mut status = listener
                .GetAccessStatus()
                .unwrap_or(UserNotificationListenerAccessStatus::Unspecified);
            if status != UserNotificationListenerAccessStatus::Allowed {
                // Not decided yet, or never asked: ask. Windows shows its
                // prompt once; a "no" stays a "no" until the user changes it.
                let op = listener
                    .RequestAccessAsync()
                    .map_err(|_| Unavailable::NoListener)?;
                status = wait(op).map_err(|_| Unavailable::NoListener)?;
            }
            if status != UserNotificationListenerAccessStatus::Allowed {
                return Err(Unavailable::NoAccess);
            }
            Ok(Listener {
                listener,
                seen: HashSet::new(),
                primed: false,
            })
        }
    }

    /// The notifications that came since the last call, oldest first.
    pub fn poll(&mut self) -> Vec<Toast> {
        let mut fresh = Vec::new();
        unsafe {
            let Ok(op) = self
                .listener
                .GetNotificationsAsync(NotificationKinds::Toast)
            else {
                return fresh;
            };
            let Ok(list) = wait(op) else {
                return fresh;
            };
            let mut ids = HashSet::new();
            for index in 0..list.Size().unwrap_or(0) {
                let Ok(item) = list.GetAt(index) else {
                    continue;
                };
                let Ok(id) = item.Id() else { continue };
                ids.insert(id);
                if self.primed && !self.seen.contains(&id) {
                    if let Some(toast) = read(&item) {
                        fresh.push(toast);
                    }
                }
            }
            // Forget the ids that left the action center, so the set does not
            // grow for as long as the island runs.
            self.seen = ids;
            self.primed = true;
        }
        // The action center lists the newest first; the island wants the
        // newest last, so it is the one that stays on screen.
        fresh.reverse();
        fresh
    }
}

/// Take the text out of a notification.
fn read(item: &UserNotification) -> Option<Toast> {
    let app = item
        .AppInfo()
        .ok()
        .and_then(|info| info.DisplayInfo().ok())
        .and_then(|display| display.DisplayName().ok())
        .map(|name| name.to_string())
        .unwrap_or_default();

    let visual = item.Notification().ok()?.Visual().ok()?;
    let bindings = visual.Bindings().ok()?;
    let mut lines: Vec<String> = Vec::new();
    for index in 0..bindings.Size().unwrap_or(0) {
        let Ok(binding) = bindings.GetAt(index) else {
            continue;
        };
        let Ok(elements) = binding.GetTextElements() else {
            continue;
        };
        for at in 0..elements.Size().unwrap_or(0) {
            if let Ok(text) = elements.GetAt(at).and_then(|e| e.Text()) {
                let text = text.to_string();
                if !text.trim().is_empty() {
                    lines.push(text);
                }
            }
        }
    }
    if lines.is_empty() {
        return None;
    }
    let title = lines.remove(0);
    Some(Toast {
        app,
        title,
        body: lines.join(" "),
    })
}
