//! Quick notes. They are kept in a small file in the config folder.

use atoll_core::features::FeatureSet;
use atoll_core::models::Note;

/// The notes of the island.
pub struct Notes {
    pub items: Vec<Note>,
}

#[allow(dead_code)]
impl Notes {
    /// Read the notes from disk.
    pub fn load() -> Notes {
        let path = atoll_core::paths::notes_file();
        let items = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<Vec<Note>>(&text).ok())
            .unwrap_or_default();
        Notes { items }
    }

    /// Write the notes to disk.
    pub fn save(&self) {
        let path = atoll_core::paths::notes_file();
        if let Some(parent) = path.parent() {
            atoll_core::paths::ensure_dir(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(&self.items) {
            let _ = std::fs::write(&path, text);
        }
    }

    /// Add a note.
    pub fn add(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        self.items.insert(
            0,
            Note {
                text: text.to_string(),
                at: atoll_core::models::unix_now(),
            },
        );
        self.items.truncate(200);
        self.save();
    }

    /// Remove a note.
    pub fn remove(&mut self, index: usize) {
        if index < self.items.len() {
            self.items.remove(index);
            self.save();
        }
    }
}

/// Create the module when the notes are switched on.
pub fn build(features: &FeatureSet) -> Option<Notes> {
    features
        .is_enabled(atoll_core::features::FeatureId::Notes)
        .then(Notes::load)
}
