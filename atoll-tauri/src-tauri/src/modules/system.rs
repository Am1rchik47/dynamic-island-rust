//! The system page: how busy the processor is, how much memory is used and how
//! full the battery is.

use atoll_core::features::FeatureSet;
use atoll_core::models::SystemStats;

/// The system monitor.
pub struct SystemMonitor {
    pub stats: SystemStats,
    /// The times of the last reading, used to work out the load.
    previous: Option<atoll_win::stats::Times>,
}

impl Default for SystemMonitor {
    fn default() -> Self {
        SystemMonitor {
            stats: SystemStats::default(),
            previous: None,
        }
    }
}

impl SystemMonitor {
    /// Read the numbers.
    pub fn poll(&mut self) {
        self.stats.cpu = atoll_win::stats::cpu_usage(&mut self.previous);
        if let Ok(memory) = atoll_win::stats::memory() {
            self.stats.ram_used = memory.used();
            self.stats.ram_total = memory.total;
        }
        if let Some((percent, charging)) = atoll_win::system::battery() {
            self.stats.battery = Some(percent);
            self.stats.charging = charging;
        }
    }
}

/// Create the module when the system monitor is switched on.
pub fn build(features: &FeatureSet) -> Option<SystemMonitor> {
    features
        .is_enabled(atoll_core::features::FeatureId::System)
        .then(SystemMonitor::default)
}
