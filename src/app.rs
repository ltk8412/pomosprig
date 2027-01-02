use crate::{
    audio::{Audio, Cue},
    config::{self, Settings},
    countdown::Countdown,
    stopwatch::Stopwatch,
    storage::{Day, Entry, Store},
    timer::{Phase, State, Timer},
};
use anyhow::{Context, Result, bail, ensure};
use std::{
    fs::File,
    time::{Duration, Instant},
};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Pomodoro,
    Countdown,
    Stopwatch,
}
impl Mode {
    /// Every mode, in the order of its index in per-mode arrays.
    pub const ALL: [Self; 3] = [Self::Pomodoro, Self::Countdown, Self::Stopwatch];
    /// The mode of a stored session that appears in the history.
    pub(crate) fn from_key(key: &str) -> Self {
        match key {
            "countdown" => Self::Countdown,
            "stopwatch" => Self::Stopwatch,
            _ => Self::Pomodoro,
        }
    }
    /// How to free the clock for another timer. The stopwatch cannot be paused.
    pub fn yield_hint(self) -> String {
        let verb = if self == Self::Stopwatch {
            "Stop"
        } else {
            "Pause"
        };
        format!("{verb} {}", self.label())
    }
    fn key(self) -> &'static str {
        match self {
            Self::Pomodoro => "focus",
            Self::Countdown => "countdown",
            Self::Stopwatch => "stopwatch",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Pomodoro => "Pomodoro",
            Self::Countdown => "Timer",
            Self::Stopwatch => "Stopwatch",
        }
    }
}
struct Completion {
    id: String,
    end: i64,
    seconds: i64,
    note: Option<String>,
}
pub struct Model {
    pub settings: Settings,
    pub timer: Timer,
    pub countdown: Countdown,
    pub stopwatch: Stopwatch,
    pub history: Vec<Day>,
    pub error: Option<String>,
    pub config_warning: Option<String>,
    db: Store,
    runs: [Option<String>; 3],
    drafts: [String; 3],
    dirty: [bool; 3],
    pending: Option<Completion>,
    audio: Box<dyn Fn(Option<Cue>)>,
    _lock: Option<File>,
}
impl Model {
    pub fn open() -> Result<Self> {
        let base = config::app_dir("XDG_DATA_HOME", ".local/share")?;
        std::fs::create_dir_all(&base)?;
        let lock = File::create(base.join("session.lock"))?;
        lock.try_lock()
            .context("Another PomoSprig instance is using this database")?;
        let (settings, warning) =
            Settings::open(config::app_dir("XDG_CONFIG_HOME", ".config")?.join("config.yaml"));
        let audio = Audio::default();
        let mut model = Self::new(
            Store::open(base.join("history.sqlite3"))?,
            settings,
            move |cue| audio.set(cue),
        )?;
        model._lock = Some(lock);
        model.config_warning = warning;
        Ok(model)
    }
    pub fn new(
        db: Store,
        settings: Settings,
        audio: impl Fn(Option<Cue>) + 'static,
    ) -> Result<Self> {
        let timer = Timer::new(settings.config.active().clone());
        let p = &settings.config.timer_presets[0];
        let countdown = Countdown::new(&p.name, p.time);
        Ok(Self {
            history: db.history()?,
            drafts: [
                db.draft("focus")?,
                db.draft("countdown")?,
                db.draft("stopwatch")?,
            ],
            dirty: [false; 3],
            runs: Default::default(),
            pending: None,
            config_warning: None,
            error: None,
            timer,
            countdown,
            stopwatch: Stopwatch::new(),
            db,
            settings,
            audio: Box::new(audio),
            _lock: None,
        })
    }
    pub fn state(&self, mode: Mode) -> State {
        match mode {
            Mode::Pomodoro => self.timer.state,
            Mode::Countdown => self.countdown.state,
            Mode::Stopwatch => self.stopwatch.state,
        }
    }
    /// Time until the session completes by itself. The stopwatch never does.
    pub fn left(&self, mode: Mode, now: Instant) -> Duration {
        match mode {
            Mode::Pomodoro => self.timer.left(now),
            Mode::Countdown => self.countdown.left(now),
            Mode::Stopwatch => Duration::MAX,
        }
    }
    /// Whole seconds on the clock: elapsed for the stopwatch, remaining otherwise.
    pub fn clock(&self, mode: Mode, now: Instant) -> u64 {
        match mode {
            Mode::Stopwatch => self.stopwatch.elapsed(now).as_secs(),
            _ => self.left(mode, now).as_secs_f64().ceil() as u64,
        }
    }
    pub fn running(&self) -> Option<Mode> {
        Mode::ALL
            .into_iter()
            .find(|&m| matches!(self.state(m), State::Running(_)))
    }
    pub fn idle(&self) -> bool {
        Mode::ALL.iter().all(|&m| self.state(m) == State::Ready)
    }
    pub fn reload(&mut self) -> Result<()> {
        ensure!(self.idle(), "Stop or finish all timers before reloading");
        self.settings.reload()?;
        self.config_warning = None;
        self.apply_profile();
        if let Some(name) = self.countdown.preset.clone() {
            if let Some(p) = self
                .settings
                .config
                .timer_presets
                .iter()
                .find(|p| p.name == name)
            {
                self.countdown = Countdown::new(&p.name, p.time);
            } else {
                self.countdown.preset = None;
            }
        }
        if !self.settings.config.sound {
            (self.audio)(None);
        }
        Ok(())
    }
    fn apply_profile(&mut self) {
        if self.timer.editable() && self.timer.profile != *self.settings.config.active() {
            self.timer = Timer::new(self.settings.config.active().clone());
        }
    }
    pub fn select(&mut self, name: &str) -> Result<()> {
        ensure!(self.timer.editable(), "Wait until focus is ready");
        if self.timer.profile.name != name {
            self.settings.select(name)?;
            self.apply_profile();
        }
        Ok(())
    }
    pub fn edit_time(&mut self, input: String) {
        let value = config::duration(&input).ok();
        let preset = self
            .settings
            .config
            .timer_presets
            .iter()
            .find(|p| Some(p.time) == value)
            .map(|p| p.name.clone());
        self.countdown.edit(input, preset);
    }
    pub fn sound(&mut self) -> Result<()> {
        self.settings.sound()?;
        if !self.settings.config.sound {
            (self.audio)(None);
        }
        Ok(())
    }
    fn cue(&self, cue: Cue) {
        if self.settings.config.sound {
            (self.audio)(Some(cue));
        }
    }
    /// The most recently completed session of a timer.
    pub fn latest(&self, m: Mode) -> Option<&Entry> {
        self.history
            .iter()
            .flat_map(|day| &day.entries)
            .find(|e| e.mode == m)
    }
    pub fn draft(&self, m: Mode) -> &str {
        &self.drafts[m as usize]
    }
    /// The trimmed draft to store with a completed session, if it is not blank.
    fn note(&self, m: Mode) -> Option<&str> {
        Some(self.draft(m).trim()).filter(|text| !text.is_empty())
    }
    pub fn set_draft(&mut self, m: Mode, text: String) {
        self.drafts[m as usize] = text;
        self.dirty[m as usize] = true;
    }
    pub fn flush_drafts(&mut self) -> Result<()> {
        for m in Mode::ALL {
            if self.dirty[m as usize] {
                self.db.save_draft(m.key(), self.draft(m))?;
                self.dirty[m as usize] = false;
            }
        }
        Ok(())
    }
    pub fn run_id(&self, m: Mode) -> Option<&str> {
        self.runs[m as usize].as_deref()
    }
    pub fn start(&mut self, m: Mode, now: Instant, wall: i64) -> Result<()> {
        if let Some(cue) = self.begin(m, now, wall)? {
            self.cue(cue);
        }
        Ok(())
    }
    /// Starts or resumes a timer and returns the cue for a fresh start.
    fn begin(&mut self, m: Mode, now: Instant, wall: i64) -> Result<Option<Cue>> {
        if let Some(other) = self.running().filter(|&r| r != m) {
            bail!("{} first", other.yield_hint());
        }
        ensure!(
            self.pending.is_none(),
            "Retry saving the last session first"
        );
        let state = self.state(m);
        ensure!(
            !matches!(state, State::Running(_)),
            "Session already running"
        );
        let fresh = state == State::Ready;
        let duration = if m == Mode::Countdown && fresh {
            Some(config::duration(&self.countdown.input)?)
        } else {
            None
        };
        if fresh {
            let id = Uuid::new_v4().to_string();
            let phase = match m {
                Mode::Countdown | Mode::Stopwatch => m.key(),
                Mode::Pomodoro => match self.timer.phase {
                    Phase::Focus => "focus",
                    Phase::Long => "long_break",
                    Phase::Short => "short_break",
                },
            };
            self.db.start(&id, phase, wall)?;
            self.runs[m as usize] = Some(id);
        } else {
            self.db
                .resume(self.run_id(m).context("Missing session")?, wall)?;
        }
        Ok(match m {
            Mode::Pomodoro => self.timer.toggle(now).map(Cue::from),
            Mode::Countdown => {
                if let Some(d) = duration {
                    self.countdown.start(now, d);
                    Some(Cue::Click)
                } else {
                    self.countdown.state = State::Running(now);
                    None
                }
            }
            Mode::Stopwatch => {
                self.stopwatch.state = State::Running(now);
                Some(Cue::Click)
            }
        })
    }
    pub fn pause(
        &mut self,
        m: Mode,
        id: &str,
        reason: &str,
        now: Instant,
        wall: i64,
    ) -> Result<()> {
        ensure!(m != Mode::Stopwatch, "The stopwatch cannot be paused");
        ensure!(
            self.run_id(m) == Some(id) && matches!(self.state(m), State::Running(_)),
            "This session is no longer running"
        );
        if self.left(m, now).is_zero() {
            return self.tick(now, wall);
        }
        let reason = reason.trim();
        ensure!(!reason.is_empty(), "Enter a pause reason");
        self.db
            .pause(id, &Uuid::new_v4().to_string(), wall, reason)?;
        match m {
            Mode::Pomodoro => {
                self.timer.toggle(now);
            }
            Mode::Countdown => self.countdown.pause(now),
            Mode::Stopwatch => unreachable!("rejected above"),
        }
        Ok(())
    }
    /// Stops a timer. Stopping the stopwatch completes its session, unless it ran for less
    /// than a second. Other unfinished sessions are abandoned.
    pub fn stop(&mut self, m: Mode, now: Instant, wall: i64) -> Result<()> {
        let seconds = self.stopwatch.elapsed(now).as_secs();
        if m != Mode::Stopwatch || seconds == 0 {
            return self.reset(m, wall);
        }
        let id = self.run_id(m).context("Missing session")?;
        self.db.finish(id, wall, seconds as i64, self.note(m))?;
        self.runs[m as usize] = None;
        self.stopwatch = Stopwatch::new();
        self.history = self.db.history()?;
        Ok(())
    }
    /// Abandons any unfinished session. Pomodoro returns to the first focus of a cycle.
    pub fn reset(&mut self, m: Mode, wall: i64) -> Result<()> {
        if let Some(id) = &self.runs[m as usize] {
            self.db.abandon(id, wall)?;
            self.runs[m as usize] = None;
        }
        match m {
            Mode::Pomodoro => self.timer = Timer::new(self.settings.config.active().clone()),
            Mode::Countdown => self.countdown.reset(),
            Mode::Stopwatch => self.stopwatch = Stopwatch::new(),
        }
        Ok(())
    }
    pub fn tick(&mut self, now: Instant, wall: i64) -> Result<()> {
        for m in Mode::ALL {
            if !matches!(self.state(m), State::Running(_)) || !self.left(m, now).is_zero() {
                continue;
            }
            let (seconds, save_note, cue) = match m {
                Mode::Stopwatch => continue,
                Mode::Countdown => {
                    let seconds = self.countdown.initial().as_secs();
                    self.countdown.reset();
                    (seconds, true, Cue::Chime)
                }
                Mode::Pomodoro => {
                    let phase = self.timer.phase;
                    let seconds = self.timer.duration(phase).as_secs();
                    let event = self.timer.tick(now).unwrap();
                    self.apply_profile();
                    (seconds, phase == Phase::Focus, event.into())
                }
            };
            self.cue(cue);
            let note = self.note(m).filter(|_| save_note).map(str::to_owned);
            self.pending = Some(Completion {
                id: self.runs[m as usize].take().unwrap(),
                end: wall,
                seconds: seconds as i64,
                note,
            });
            self.retry()?;
            if m == Mode::Pomodoro {
                // Stay silent so the start cue does not cut off the completion cue.
                self.begin(m, now, wall)?;
            }
        }
        Ok(())
    }
    pub fn needs_retry(&self) -> bool {
        self.pending.is_some()
    }
    pub fn retry(&mut self) -> Result<()> {
        if let Some(c) = &self.pending {
            self.db.finish(&c.id, c.end, c.seconds, c.note.as_deref())?;
            self.history = self.db.history()?;
            self.pending = None;
        }
        Ok(())
    }
    pub fn quit(&mut self, now: Instant, wall: i64) -> Result<()> {
        self.flush_drafts()?;
        self.retry()?;
        for m in Mode::ALL {
            self.stop(m, now, wall)?;
        }
        Ok(())
    }
    pub fn report(&mut self, result: Result<()>) {
        self.error = result.err().map(|e| format!("{e:#}"));
    }
    pub fn maintain(&mut self, now: Instant, wall: i64) {
        if let Err(e) = self.tick(now, wall).and_then(|_| self.flush_drafts()) {
            self.error = Some(format!("{e:#}"));
        }
    }
}
pub fn wall_now() -> i64 {
    chrono::Utc::now().timestamp()
}
