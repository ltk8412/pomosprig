use crate::{
    config::{display, duration},
    timer::State,
};
use std::time::{Duration, Instant};
pub struct Countdown {
    pub input: String,
    pub preset: Option<String>,
    pub state: State,
    initial: Duration,
    remaining: Duration,
}
impl Countdown {
    pub fn new(name: &str, initial: Duration) -> Self {
        Self {
            input: display(initial.as_secs()),
            preset: Some(name.into()),
            state: State::Ready,
            initial,
            remaining: initial,
        }
    }
    pub fn initial(&self) -> Duration {
        self.initial
    }
    pub fn left(&self, now: Instant) -> Duration {
        match self.state {
            State::Running(start) => self
                .remaining
                .saturating_sub(now.saturating_duration_since(start)),
            _ => self.remaining,
        }
    }
    pub fn start(&mut self, now: Instant, initial: Duration) {
        self.initial = initial;
        self.remaining = initial;
        self.state = State::Running(now);
    }
    pub fn pause(&mut self, now: Instant) {
        self.remaining = self.left(now);
        self.state = State::Paused;
    }
    pub fn reset(&mut self) {
        self.state = State::Ready;
        self.remaining = self.initial;
        self.input = display(self.initial.as_secs());
    }
    pub fn edit(&mut self, text: String, preset: Option<String>) {
        if self.state == State::Ready {
            if let Ok(value) = duration(&text) {
                self.initial = value;
                self.remaining = value;
            }
            self.input = text;
            self.preset = preset;
        }
    }
}
