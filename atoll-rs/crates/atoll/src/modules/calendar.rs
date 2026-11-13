//! The calendar: reminders written in plain words and an optional calendar
//! that is read from a private link.

use atoll_core::features::FeatureSet;
use atoll_core::settings::Reminder;

/// The calendar of the island.
pub struct Calendar {
    pub reminders: Vec<Reminder>,
}

#[allow(dead_code)]
impl Calendar {
    /// An empty calendar.
    pub fn new() -> Calendar {
        Calendar {
            reminders: Vec::new(),
        }
    }

    /// Add a reminder that is written in plain words.
    ///
    /// Understands `18:30`, `9:00`, `in 20 min`, `in 2 h`, `tomorrow 9:00`
    /// and `через 20 минут`.
    pub fn add(&mut self, title: &str) -> bool {
        let text = title.trim();
        if text.is_empty() {
            return false;
        }
        let now = atoll_core::models::unix_now();
        let Some(minutes) = parse_when(text, now) else {
            return false;
        };
        self.reminders.push(Reminder {
            title: text.to_string(),
            at: now + minutes * 60,
            notified: false,
        });
        self.reminders.sort_by_key(|r| r.at);
        true
    }

    /// Remove a reminder.
    pub fn remove(&mut self, index: usize) {
        if index < self.reminders.len() {
            self.reminders.remove(index);
        }
    }

    /// Mark the reminders that are due.
    pub fn poll(&mut self) -> Vec<String> {
        let now = atoll_core::models::unix_now();
        let mut fired = Vec::new();
        for reminder in self.reminders.iter_mut() {
            if !reminder.notified && reminder.at <= now {
                reminder.notified = true;
                fired.push(reminder.title.clone());
            }
        }
        fired
    }

    /// The reminders that are still ahead, with the time left in minutes.
    pub fn upcoming(&self) -> Vec<(String, i64)> {
        let now = atoll_core::models::unix_now();
        self.reminders
            .iter()
            .filter(|r| !r.notified)
            .map(|r| (r.title.clone(), (r.at - now) / 60))
            .collect()
    }
}

/// Work out how many minutes from now the reminder is.
fn parse_when(text: &str, now: i64) -> Option<i64> {
    let lower = text.to_lowercase();

    // "in 20 min", "через 20 минут", "in 2 h"
    if let Some(index) = lower.find("in ").or_else(|| lower.find("через ")) {
        let rest = &lower[index + if lower[index..].starts_with("in ") { 3 } else { 6 }..];
        let mut digits = String::new();
        let mut unit = String::new();
        for ch in rest.chars() {
            if ch.is_ascii_digit() {
                digits.push(ch);
            } else if ch.is_alphabetic() {
                unit.push(ch);
            } else if !digits.is_empty() {
                break;
            }
        }
        if let Ok(value) = digits.parse::<i64>() {
            let minutes = match unit.as_str() {
                u if u.starts_with('h') || u.starts_with('ч') || u.starts_with('г') => value * 60,
                u if u.starts_with('d') || u.starts_with('д') => value * 60 * 24,
                _ => value,
            };
            return Some(minutes.max(0));
        }
    }

    // "tomorrow 9:00", "завтра 9:00"
    let tomorrow = lower.contains("tomorrow") || lower.contains("завтра");
    let days = if tomorrow { 1 } else { 0 };

    // A time like 9:00 or 18:30
    if let Some((hours, minutes)) = lower
        .split(|c: char| !c.is_ascii_digit() && c != ':')
        .find(|part| part.contains(':') && part.len() >= 3)
        .and_then(|part| {
            let mut parts = part.split(':');
            let h: i64 = parts.next()?.parse().ok()?;
            let m: i64 = parts.next()?.parse().ok()?;
            Some((h, m))
        })
    {
        let now_time = atoll_core::models::LocalTime::from_unix(now);
        let today = now_time.hour as i64 * 60 + now_time.minute as i64;
        let target = hours * 60 + minutes;
        let mut delta = target - today + days * 24 * 60;
        if delta < 0 && days == 0 {
            // The time of the day has passed: it means tomorrow.
            delta += 24 * 60;
        }
        return Some(delta);
    }

    None
}

/// Create the module when the calendar is switched on.
pub fn build(features: &FeatureSet) -> Option<Calendar> {
    features
        .is_enabled(atoll_core::features::FeatureId::Calendar)
        .then(Calendar::new)
}
