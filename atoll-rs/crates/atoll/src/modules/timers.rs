//! The timer, the pomodoro and the stopwatch.

use atoll_core::features::FeatureSet;
use atoll_core::models::{TimerKind, TimerState};

/// How long a pomodoro lasts, in minutes.
pub const POMODORO_WORK: f64 = 25.0;
/// How long the break lasts, in minutes.
pub const POMODORO_BREAK: f64 = 5.0;

/// The timers of the island.
pub struct Timers {
    pub state: TimerState,
    /// Set when the timer runs out.
    pub finished: bool,
}

impl Default for Timers {
    fn default() -> Self {
        Timers {
            state: TimerState {
                kind: TimerKind::Timer,
                remaining: 300.0,
                length: 300.0,
                running: false,
                pomodoro_work: true,
            },
            finished: false,
        }
    }
}

#[allow(dead_code)]
impl Timers {
    /// Switch to another kind of timer.
    pub fn set_kind(&mut self, kind: TimerKind) {
        self.state.kind = kind;
        self.state.running = false;
        match kind {
            TimerKind::Timer => {
                if self.state.length <= 0.0 {
                    self.state.length = 300.0;
                }
                self.state.remaining = self.state.length;
            }
            TimerKind::Pomodoro => {
                self.state.length = POMODORO_WORK;
                self.state.remaining = POMODORO_WORK;
                self.state.pomodoro_work = true;
            }
            TimerKind::Stopwatch => {
                self.state.length = 0.0;
                self.state.remaining = 0.0;
            }
        }
    }

    /// Set the length of the timer, in minutes.
    pub fn set_minutes(&mut self, minutes: f64) {
        self.state.length = (minutes * 60.0).max(1.0);
        self.state.remaining = self.state.length;
        self.state.running = false;
    }

    /// Start or pause.
    pub fn toggle(&mut self) {
        if self.state.kind == TimerKind::Stopwatch {
            self.state.running = !self.state.running;
            return;
        }
        if self.state.remaining <= 0.0 {
            self.state.remaining = self.state.length;
        }
        self.state.running = !self.state.running;
    }

    /// Put the timer back to the start.
    pub fn reset(&mut self) {
        self.state.running = false;
        self.state.remaining = match self.state.kind {
            TimerKind::Stopwatch => 0.0,
            _ => self.state.length,
        };
    }

    /// Move the clock forward.
    pub fn tick(&mut self, seconds: f64) {
        if !self.state.running {
            return;
        }
        match self.state.kind {
            TimerKind::Stopwatch => self.state.remaining += seconds,
            _ => {
                self.state.remaining -= seconds;
                if self.state.remaining <= 0.0 {
                    self.state.remaining = 0.0;
                    self.state.running = false;
                    self.finished = true;
                    // A pomodoro goes on to its break by itself.
                    if self.state.kind == TimerKind::Pomodoro {
                        self.state.pomodoro_work = !self.state.pomodoro_work;
                        self.state.length = if self.state.pomodoro_work {
                            POMODORO_WORK
                        } else {
                            POMODORO_BREAK
                        };
                    }
                }
            }
        }
    }
}

/// Create the module when the timers are switched on.
pub fn build(features: &FeatureSet) -> Option<Timers> {
    features
        .is_enabled(atoll_core::features::FeatureId::Timers)
        .then(Timers::default)
}
