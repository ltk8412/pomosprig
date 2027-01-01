use crate::{profile::Profile, timer::Phase};
use anyhow::{Result, ensure};
use chrono::{DateTime, Local, Utc};
use rusqlite::{Connection, params};
use std::path::Path;
#[derive(Debug, Clone)]
pub struct Session {
    pub id: String,
    pub phase: Phase,
    pub started: Option<i64>,
    pub finished: i64,
    pub seconds: i64,
    pub note: Option<String>,
}
impl Session {
    pub fn new(
        phase: Phase,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        minutes: u32,
        note: &str,
    ) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            phase,
            started: Some(start.timestamp()),
            finished: end.timestamp(),
            seconds: i64::from(minutes) * 60,
            note: (phase == Phase::Focus && !note.trim().is_empty())
                .then(|| note.trim().to_owned()),
        }
    }
}
#[derive(Default, Debug, Clone)]
pub struct Day {
    pub date: String,
    pub total: i64,
    pub entries: Vec<Session>,
}
#[derive(Debug, Clone)]
pub struct Data {
    pub profiles: Vec<Profile>,
    pub sound: bool,
    pub history: Vec<Day>,
}
pub struct Store(Connection);
impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let mut db = Connection::open(path)?;
        let tx = db.transaction()?;
        let version: i32 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        ensure!(version <= 2, "Database requires a newer PomoSprig version");
        // Earlier builds used versions 1 and 2 with a stored day and no start time.
        let legacy: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('sessions') WHERE name='day')",
            [],
            |r| r.get(0),
        )?;
        if legacy {
            tx.execute_batch("ALTER TABLE sessions RENAME TO old_sessions;")?;
            if version == 1 {
                tx.execute_batch(
                    "ALTER TABLE preferences ADD COLUMN draft TEXT NOT NULL DEFAULT '';",
                )?;
            }
        }
        if version == 0 || legacy {
            tx.execute_batch(include_str!("../migrations/001.sql"))?;
        }
        if legacy {
            tx.execute_batch(
                "INSERT INTO sessions(id,phase,finished_utc,seconds,note)
                SELECT id,'focus',finished_utc,seconds,note FROM old_sessions;
                DROP TABLE old_sessions;",
            )?;
        }
        tx.commit()?;
        Ok(Self(db))
    }
    pub fn load(&self) -> Result<Data> {
        let sound = self
            .0
            .query_row("SELECT sound FROM preferences", [], |r| r.get(0))?;
        let mut q = self.0.prepare(
            "SELECT id,name,focus,short,long,breaks FROM profiles
             ORDER BY id=(SELECT active FROM preferences) DESC,name",
        )?;
        let profiles = q
            .query_map([], |r| {
                Ok(Profile {
                    id: Some(r.get(0)?),
                    name: r.get(1)?,
                    focus: r.get(2)?,
                    short: r.get(3)?,
                    long: r.get(4)?,
                    breaks: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        ensure!(!profiles.is_empty(), "Missing active profile");
        let mut q = self.0.prepare(
            "SELECT id,started_utc,finished_utc,seconds,note FROM sessions
             WHERE phase='focus' ORDER BY finished_utc DESC",
        )?;
        let mut history: Vec<Day> = vec![];
        for row in q.query_map([], |r| {
            Ok(Session {
                id: r.get(0)?,
                phase: Phase::Focus,
                started: r.get(1)?,
                finished: r.get(2)?,
                seconds: r.get(3)?,
                note: r.get(4)?,
            })
        })? {
            let s = row?;
            let date = DateTime::from_timestamp(s.finished, 0)
                .ok_or_else(|| anyhow::anyhow!("Invalid session timestamp"))?
                .with_timezone(&Local)
                .date_naive()
                .to_string();
            if history.last().is_none_or(|d| d.date != date) {
                history.push(Day {
                    date,
                    ..Day::default()
                });
            }
            let day = history.last_mut().unwrap();
            day.total += s.seconds;
            day.entries.push(s);
        }
        Ok(Data {
            profiles,
            sound,
            history,
        })
    }
    pub fn save_profile(&mut self, p: &Profile) -> Result<()> {
        p.validate()?;
        let tx = self.0.transaction()?;
        let id: i64 = tx
            .query_row(
                "INSERT INTO profiles(id,name,focus,short,long,breaks)
             VALUES(?1,?2,?3,?4,?5,?6)
             ON CONFLICT(id) DO UPDATE SET
                name=excluded.name,focus=excluded.focus,short=excluded.short,
                long=excluded.long,breaks=excluded.breaks
             RETURNING id",
                params![p.id, p.name.trim(), p.focus, p.short, p.long, p.breaks],
                |r| r.get(0),
            )
            .map_err(|e| match &e {
                rusqlite::Error::SqliteFailure(err, _)
                    if err.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE =>
                {
                    anyhow::anyhow!("That profile name is already in use")
                }
                _ => e.into(),
            })?;
        tx.execute("UPDATE preferences SET active=?1", [id])?;
        tx.commit()?;
        Ok(())
    }
    pub fn draft(&self) -> Result<String> {
        Ok(self
            .0
            .query_row("SELECT draft FROM preferences", [], |row| row.get(0))?)
    }
    pub fn save_draft(&self, text: &str) -> Result<()> {
        self.0.execute("UPDATE preferences SET draft=?1", [text])?;
        Ok(())
    }
    pub fn sound(&self, enabled: bool) -> Result<()> {
        self.0
            .execute("UPDATE preferences SET sound=?1", [enabled])?;
        Ok(())
    }
    pub fn record(&self, s: &Session) -> Result<()> {
        let phase = match s.phase {
            Phase::Focus => "focus",
            Phase::Short => "short_break",
            Phase::Long => "long_break",
        };
        self.0.execute(
            "INSERT INTO sessions(id,phase,started_utc,finished_utc,seconds,note)
             VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(id) DO NOTHING",
            params![s.id, phase, s.started, s.finished, s.seconds, s.note],
        )?;
        Ok(())
    }
}
