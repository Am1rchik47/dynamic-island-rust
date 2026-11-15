//! The parts of Atoll that do not need Windows: the settings, the feature
//! registry, the translations and the data the island shows.
//!
//! Keeping this crate free of platform code means the module switches can be
//! reasoned about (and tested) without a window on screen.

pub mod features;
pub mod i18n;
pub mod models;
pub mod paths;
pub mod settings;

pub use features::{FeatureEntry, FeatureFile, FeatureId, FeatureSet};
pub use i18n::Loc;
pub use models::*;
pub use settings::{Reminder, Settings, ShelfItem};

/// The version of the app.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The name of the app.
pub const APP_NAME: &str = "Atoll";
