//! The clipboard history. The items are kept in memory only; nothing is written
//! to disk and the history is gone when the app closes.

use atoll_core::features::FeatureSet;
use atoll_core::models::ClipboardEntry;

/// How many items are kept.
pub const MAX_ITEMS: usize = 30;

/// The clipboard history.
pub struct ClipboardHistory {
    pub items: Vec<ClipboardEntry>,
    /// The text that was on the clipboard when the app started, so it is not
    /// put into the history.
    last: String,
}

impl ClipboardHistory {
    /// An empty history.
    pub fn new() -> ClipboardHistory {
        ClipboardHistory {
            items: Vec::new(),
            last: atoll_win::system::clipboard_text().unwrap_or_default(),
        }
    }

    /// Look at the clipboard and remember what is new.
    pub fn poll(&mut self) {
        let Some(text) = atoll_win::system::clipboard_text() else {
            return;
        };
        let text = text.trim();
        if text.is_empty() || text == self.last {
            return;
        }
        self.last = text.to_string();
        // Do not keep the same text twice in a row.
        if self
            .items
            .first()
            .map(|item| item.text == self.last)
            .unwrap_or(false)
        {
            return;
        }
        self.items.insert(
            0,
            ClipboardEntry {
                text: text.chars().take(2000).collect(),
                at: atoll_core::models::unix_now(),
            },
        );
        self.items.truncate(MAX_ITEMS);
    }

    /// Put an item back on the clipboard.
    pub fn copy(&self, index: usize) {
        if let Some(item) = self.items.get(index) {
            let _ = atoll_win::system::set_clipboard_text(&item.text);
        }
    }

    /// Forget everything.
    pub fn clear(&mut self) {
        self.items.clear();
    }
}

/// Create the module when the clipboard history is switched on.
pub fn build(features: &FeatureSet) -> Option<ClipboardHistory> {
    features
        .is_enabled(atoll_core::features::FeatureId::Clipboard)
        .then(ClipboardHistory::new)
}
