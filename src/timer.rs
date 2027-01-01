use crate::profile::Profile;
use std::time::{Duration, Instant};
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Phase {
    Focus,
    Short,
    Long,
}
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum State {
    Ready,
    Running(Instant),
    Paused,
}
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Event {
    Started(Phase),
    Finished(Phase),
}
pub struct Timer {
    pub profile: Profile,
    pub phase: Phase,
    pub state: State,
    pub completed: u32,
    remaining: Duration,
}
impl Timer {
    pub fn new(profile: Profile) -> Self {
        let mut timer = Self {
            profile,
            phase: Phase::Focus,
            state: State::Ready,
            completed: 0,
            remaining: Duration::ZERO,
        };
        timer.reset();
        timer
    }
    pub fn editable(&self) -> bool {
        self.phase == Phase::Focus && self.state == State::Ready
    }
    pub fn minutes(&self, phase: Phase) -> u32 {
        match phase {
            Phase::Focus => self.profile.focus,
            Phase::Short => self.profile.short,
            Phase::Long => self.profile.long,
        }
    }
    pub fn reset(&mut self) {
        self.state = State::Ready;
        self.remaining = Duration::from_secs(u64::from(self.minutes(self.phase)) * 60);
    }
    pub fn left(&self, now: Instant) -> Duration {
        match self.state {
            State::Running(start) => self
                .remaining
                .saturating_sub(now.saturating_duration_since(start)),
            _ => self.remaining,
        }
    }
    pub fn toggle(&mut self, now: Instant) -> Option<Event> {
        match self.state {
            State::Running(_) => {
                if let Some(end) = self.tick(now) {
                    return Some(end);
                }
                self.remaining = self.left(now);
                self.state = State::Paused;
                None
            }
            state => {
                self.state = State::Running(now);
                (state == State::Ready).then_some(Event::Started(self.phase))
            }
        }
    }
    pub fn tick(&mut self, now: Instant) -> Option<Event> {
        if !matches!(self.state, State::Running(_)) || !self.left(now).is_zero() {
            return None;
        }
        let ended = self.phase;
        self.phase = match ended {
            Phase::Focus if self.completed == self.profile.breaks => Phase::Long,
            Phase::Focus => {
                self.completed += 1;
                Phase::Short
            }
            Phase::Short => Phase::Focus,
            Phase::Long => {
                self.completed = 0;
                Phase::Focus
            }
        };
        self.reset();
        Some(Event::Finished(ended))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cycles() {
        for breaks in [0, 1, 3] {
            let mut t = Timer::new(Profile {
                breaks,
                ..Profile::default()
            });
            let now = Instant::now();
            for i in 0..=breaks {
                for phase in [
                    Phase::Focus,
                    if i == breaks {
                        Phase::Long
                    } else {
                        Phase::Short
                    },
                ] {
                    assert_eq!(t.toggle(now), Some(Event::Started(phase)));
                    let late = now + Duration::from_secs(2000);
                    assert_eq!(t.tick(late), Some(Event::Finished(phase)));
                    assert_eq!(t.tick(late), None);
                }
            }
            assert!(t.editable());
            assert_eq!(t.completed, 0);
        }
    }
    #[test]
    fn pause_resume_and_reset() {
        let mut t = Timer::new(Profile::default());
        let n = Instant::now();
        t.toggle(n);
        assert_eq!(t.toggle(n + Duration::from_secs(10)), None);
        let later = n + Duration::from_secs(9999);
        assert_eq!(t.left(later).as_secs(), 1490);
        assert_eq!(t.toggle(later), None);
        t.reset();
        assert_eq!(t.left(later).as_secs(), 1500);
        assert_eq!(t.tick(later), None);
    }
}
