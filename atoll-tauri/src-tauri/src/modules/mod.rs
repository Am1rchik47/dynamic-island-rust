//! The modules of the island. Every module can be switched off, and a module
//! that is switched off is not even created.

pub mod agents;
pub mod calendar;
pub mod clipboard;
pub mod net;
pub mod notes;
pub mod system;
pub mod timers;

use atoll_core::features::FeatureId;

/// The modules that are running.
pub struct Modules {
    pub agents: Option<agents::AgentHub>,
    pub timers: Option<timers::Timers>,
    pub notes: Option<notes::Notes>,
    pub clipboard: Option<clipboard::ClipboardHistory>,
    pub calendar: Option<calendar::Calendar>,
    pub system: Option<system::SystemMonitor>,
    pub net: Option<net::Net>,
}

impl Modules {
    /// Create the modules the user wants.
    pub fn build(features: &atoll_core::FeatureSet) -> Modules {
        Modules {
            agents: agents::build(features),
            timers: timers::build(features),
            notes: notes::build(features),
            clipboard: clipboard::build(features),
            calendar: calendar::build(features),
            system: system::build(features),
            net: net::build(features),
        }
    }

    /// Switch modules on or off after the user changed the settings.
    pub fn apply(&mut self, features: &atoll_core::FeatureSet) {
        if self.agents.is_none() && features.is_enabled(FeatureId::AiBridge) {
            self.agents = agents::build(features);
        }
        if self.agents.is_some() && !features.is_enabled(FeatureId::AiBridge) {
            self.agents = None;
        }
        if self.timers.is_none() && features.is_enabled(FeatureId::Timers) {
            self.timers = timers::build(features);
        }
        if self.timers.is_some() && !features.is_enabled(FeatureId::Timers) {
            self.timers = None;
        }
        if self.notes.is_none() && features.is_enabled(FeatureId::Notes) {
            self.notes = notes::build(features);
        }
        if self.notes.is_some() && !features.is_enabled(FeatureId::Notes) {
            self.notes = None;
        }
        if self.clipboard.is_none() && features.is_enabled(FeatureId::Clipboard) {
            self.clipboard = clipboard::build(features);
        }
        if self.clipboard.is_some() && !features.is_enabled(FeatureId::Clipboard) {
            self.clipboard = None;
        }
        if self.calendar.is_none() && features.is_enabled(FeatureId::Calendar) {
            self.calendar = calendar::build(features);
        }
        if self.calendar.is_some() && !features.is_enabled(FeatureId::Calendar) {
            self.calendar = None;
        }
        if self.system.is_none() && features.is_enabled(FeatureId::System) {
            self.system = system::build(features);
        }
        if self.system.is_some() && !features.is_enabled(FeatureId::System) {
            self.system = None;
        }
        if self.net.is_none() && features.is_enabled(FeatureId::Weather) {
            self.net = net::build(features);
        }
    }
}
