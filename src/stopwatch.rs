use crate::timer::State;
use std::time::{Duration, Instant};
/// Counts up from zero until stopped. It is never paused.
pub struct Stopwatch {
    pub state: State,
}
impl Stopwatch {
    pub fn new() -> Self {
        Self {
            state: State::Ready,
        }
    }
    pub fn elapsed(&self, now: Instant) -> Duration {
        match self.state {
            State::Running(start) => now.saturating_duration_since(start),
            _ => Duration::ZERO,
        }
    }
}
impl Default for Stopwatch {
    fn default() -> Self {
        Self::new()
    }
}
