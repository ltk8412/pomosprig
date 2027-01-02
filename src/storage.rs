use crate::app::Mode;
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Local};
use rusqlite::{Connection, OptionalExtension, params};
use std::{path::Path, time::Duration};
#[derive(Debug)]
pub struct Entry {
    pub mode: Mode,
    pub started: i64,
    pub finished: i64,
    pub seconds: i64,
    pub note: Option<String>,
}
#[derive(Default, Debug)]
pub struct Day {
    pub date: String,
    pub focus: i64,
    pub countdown: i64,
    pub stopwatch: i64,
    pub entries: Vec<Entry>,
}
pub struct Store(Connection);
impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let mut db = Connection::open(path)?;
        db.busy_timeout(Duration::ZERO)?;
        db.pragma_update(None, "foreign_keys", true)?;
        let tx = db.transaction()?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        ensure!(version <= 1, "Unsupported database version");
        if version == 0 {
            tx.execute_batch(include_str!("../migrations/001.sql"))?;
        }
        tx.execute(
            "UPDATE sessions SET state='abandoned' WHERE state='in_progress'",
            [],
        )?;
        tx.commit()?;
        Ok(Self(db))
    }
    pub fn draft(&self, kind: &str) -> Result<String> {
        Ok(self
            .0
            .query_row("SELECT text FROM drafts WHERE kind=?", [kind], |r| r.get(0))
            .optional()?
            .unwrap_or_default())
    }
    pub fn save_draft(&self, kind: &str, text: &str) -> Result<()> {
        self.0.execute(
            "INSERT INTO drafts VALUES(?,?) ON CONFLICT(kind) DO UPDATE SET text=excluded.text",
            params![kind, text],
        )?;
        Ok(())
    }
    pub fn start(&self, id: &str, phase: &str, wall: i64) -> Result<()> {
        self.0.execute(
            "INSERT INTO sessions(id,phase,started_utc) VALUES(?,?,?)",
            params![id, phase, wall],
        )?;
        Ok(())
    }
    pub fn pause(&self, id: &str, pause: &str, wall: i64, reason: &str) -> Result<()> {
        let rows = self.0.execute(
            "INSERT INTO session_pauses(id, session_id, paused_start_utc, reason)
             SELECT ?1, id, max(?3, started_utc, coalesce(
                (SELECT max(paused_end_utc) FROM session_pauses WHERE session_id=?2),
                started_utc)), ?4
             FROM sessions WHERE id=?2 AND state='in_progress'",
            params![pause, id, wall, reason],
        )?;
        ensure!(rows == 1, "Missing active session");
        Ok(())
    }
    fn close_pause(db: &Connection, id: &str, wall: i64) -> Result<usize> {
        Ok(db.execute(
            "UPDATE session_pauses SET paused_end_utc=max(?1,paused_start_utc)
             WHERE session_id=?2 AND paused_end_utc IS NULL",
            params![wall, id],
        )?)
    }
    pub fn resume(&self, id: &str, wall: i64) -> Result<()> {
        ensure!(
            Self::close_pause(&self.0, id, wall)? == 1,
            "Missing open pause"
        );
        Ok(())
    }
    pub fn abandon(&mut self, id: &str, wall: i64) -> Result<()> {
        let tx = self.0.transaction()?;
        Self::close_pause(&tx, id, wall)?;
        tx.execute(
            "UPDATE sessions SET state='abandoned',
             finished_utc=max(started_utc,?1,coalesce(
                (SELECT max(paused_end_utc) FROM session_pauses WHERE session_id=?2),
                started_utc))
             WHERE id=?2",
            params![wall, id],
        )?;
        tx.commit()?;
        Ok(())
    }
    pub fn finish(&self, id: &str, wall: i64, seconds: i64, note: Option<&str>) -> Result<()> {
        let rows = self.0.execute(
            "UPDATE sessions SET state='completed',
             finished_utc=max(started_utc,?1,coalesce(
                (SELECT max(paused_end_utc) FROM session_pauses WHERE session_id=?4),
                started_utc)),seconds=?2,note=?3
             WHERE id=?4",
            params![wall, seconds, note, id],
        )?;
        ensure!(rows == 1, "Missing session");
        Ok(())
    }
    pub fn history(&self) -> Result<Vec<Day>> {
        let mut q = self.0.prepare(
            "SELECT phase,started_utc,finished_utc,seconds,note FROM sessions
             WHERE state='completed' AND phase IN ('focus','countdown','stopwatch')
             ORDER BY finished_utc DESC,rowid DESC",
        )?;
        let mut days = Vec::<Day>::new();
        for row in q.query_map([], |r| {
            Ok(Entry {
                mode: Mode::from_key(&r.get::<_, String>(0)?),
                started: r.get(1)?,
                finished: r.get(2)?,
                seconds: r.get(3)?,
                note: r.get(4)?,
            })
        })? {
            let entry = row?;
            let date = local_time(entry.finished, "%Y-%m-%d")?;
            if days.last().is_none_or(|d| d.date != date) {
                days.push(Day {
                    date,
                    ..Default::default()
                });
            }
            let day = days.last_mut().unwrap();
            *match entry.mode {
                Mode::Pomodoro => &mut day.focus,
                Mode::Countdown => &mut day.countdown,
                Mode::Stopwatch => &mut day.stopwatch,
            } += entry.seconds;
            day.entries.push(entry);
        }
        Ok(days)
    }
}
pub fn local_time(wall: i64, format: &str) -> Result<String> {
    Ok(DateTime::from_timestamp(wall, 0)
        .context("Invalid timestamp")?
        .with_timezone(&Local)
        .format(format)
        .to_string())
}
