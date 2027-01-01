use crate::{
    audio::{Audio, Cue},
    profile::Profile,
    storage::{Data, Session, Store},
    timer::{Event, Timer},
};
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, Sender, channel},
    time::Instant,
};

enum Write {
    Draft(String),
    Profile(Profile),
    Sound(bool),
    Finished(Session),
}
pub struct Model {
    pub data: Data,
    pub timer: Timer,
    pub error: Option<String>,
    phase_start: Option<DateTime<Utc>>,
    pending: usize,
    draft: String,
    saving_draft: bool,
    pub draft_error: Option<String>,
    pub retry: Option<Session>,
    requests: Sender<Write>,
    responses: Receiver<(Write, Result<Option<Data>>)>,
    audio: Box<dyn Fn(Option<Cue>)>,
}
impl Model {
    pub fn open() -> Result<Self> {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
            .context("Set HOME or XDG_DATA_HOME")?
            .join("pomosprig");
        std::fs::create_dir_all(&base)?;
        let audio = Audio::default();
        Self::new(Store::open(base.join("history.sqlite3"))?, move |cue| {
            audio.set(cue)
        })
    }
    pub fn new(mut db: Store, audio: impl Fn(Option<Cue>) + 'static) -> Result<Self> {
        let data = db.load()?;
        let draft = db.draft()?;
        let (requests, rx) = channel();
        let (tx, responses) = channel();
        std::thread::spawn(move || {
            for job in rx {
                let result = match &job {
                    Write::Draft(text) => db.save_draft(text),
                    Write::Profile(p) => db.save_profile(p),
                    Write::Sound(enabled) => db.sound(*enabled),
                    Write::Finished(s) => db.record(s),
                }
                .and_then(|_| match job {
                    Write::Draft(_) => Ok(None),
                    _ => db.load().map(Some),
                });
                if tx.send((job, result)).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            timer: Timer::new(data.profiles[0].clone()),
            data,
            requests,
            responses,
            audio: Box::new(audio),
            phase_start: None,
            pending: 0,
            draft,
            saving_draft: false,
            draft_error: None,
            error: None,
            retry: None,
        })
    }
    fn submit(&mut self, job: Write) {
        self.pending += 1;
        self.error = None;
        self.requests.send(job).expect("database worker stopped");
    }
    pub fn save(&mut self, p: Profile) {
        if self.timer.editable() && self.pending == 0 {
            self.submit(Write::Profile(p))
        }
    }
    pub fn toggle_sound(&mut self) {
        if self.pending == 0 {
            self.data.sound = !self.data.sound;
            if !self.data.sound {
                (self.audio)(None)
            }
            self.submit(Write::Sound(self.data.sound))
        }
    }
    pub fn retry(&mut self) {
        if let Some(s) = self.retry.take() {
            self.submit(Write::Finished(s))
        }
    }
    pub fn draft(&self) -> &str {
        &self.draft
    }
    pub fn set_draft(&mut self, text: &str) {
        if self.draft != text {
            text.clone_into(&mut self.draft);
            self.flush_draft();
        }
    }
    // Coalesce edits while SQLite is writing. Only the latest value needs to survive.
    pub fn flush_draft(&mut self) {
        if !self.saving_draft {
            self.saving_draft = true;
            self.draft_error = None;
            self.requests
                .send(Write::Draft(self.draft.clone()))
                .expect("database worker stopped");
        }
    }
    pub fn busy(&self) -> bool {
        self.pending > 0 || self.saving_draft
    }
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok((job, result)) = self.responses.try_recv() {
            if let Write::Draft(text) = job {
                self.saving_draft = false;
                if text != self.draft {
                    self.flush_draft();
                } else if let Err(e) = result {
                    self.draft_error = Some(format!("Could not save session note: {e}"));
                    changed = true;
                }
                continue;
            }
            changed = true;
            self.pending -= 1;
            match result {
                Ok(None) => unreachable!("only drafts skip reloading"),
                Ok(Some(data)) => {
                    if matches!(job, Write::Profile(_)) {
                        self.timer = Timer::new(data.profiles[0].clone())
                    }
                    self.data = data;
                }
                Err(e) => {
                    if let Write::Finished(s) = job {
                        self.retry = Some(s)
                    }
                    self.error = Some(e.to_string());
                }
            }
        }
        changed
    }
    pub fn advance(&mut self, now: Instant, toggle: bool) -> Option<Event> {
        self.advance_at(now, toggle, Utc::now())
    }
    // The countdown is monotonic. Record wall time separately so timestamps
    // reflect system sleep as well as pauses.
    pub fn advance_at(&mut self, now: Instant, toggle: bool, wall: DateTime<Utc>) -> Option<Event> {
        let event = if toggle {
            if self.pending > 0 || self.retry.is_some() {
                return None;
            }
            self.timer.toggle(now)
        } else {
            self.timer.tick(now)
        }?;
        if self.data.sound {
            (self.audio)(Some(event.into()))
        }
        match event {
            // Resume emits no Started event. A fresh Start after Reset replaces the old one.
            Event::Started(_) => self.phase_start = Some(wall),
            Event::Finished(phase) => {
                let started = self
                    .phase_start
                    .take()
                    .expect("phase started before completion");
                let finished = wall.max(started);
                self.submit(Write::Finished(Session::new(
                    phase,
                    started,
                    finished,
                    self.timer.minutes(phase),
                    &self.draft,
                )));
            }
        }
        Some(event)
    }
}
