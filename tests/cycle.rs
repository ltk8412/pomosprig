use pomosprig::{
    app::{
        Mode::{Countdown, Pomodoro},
        Model,
    },
    audio::Cue,
    config::{DEFAULT, Settings},
    storage::Store,
    timer::{Phase, State},
};
use rusqlite::Connection;
use std::{
    cell::RefCell,
    fs,
    rc::Rc,
    time::{Duration, Instant},
};

#[test]
fn pause_intervals_remain_attached_to_their_sessions() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("history.db");
    let db = Store::open(&path)?;
    let check = Connection::open(&path)?;
    let (settings, _) = Settings::open(dir.path().join("config.yaml"));
    let cues = Rc::new(RefCell::new(vec![]));
    let sink = cues.clone();
    let mut m = Model::new(db, settings, move |cue| sink.borrow_mut().push(cue))?;
    let origin = Instant::now();
    let at = |s| origin + Duration::from_secs(s);
    m.start(Pomodoro, at(0), 0)?;
    assert!(m.start(Countdown, at(1), 1).is_err());
    let focus = m.run_id(Pomodoro).unwrap().to_owned();
    assert!(m.pause(Pomodoro, &focus, "   ", at(2), 2).is_err());
    m.pause(Pomodoro, &focus, "  call  ", at(3), 3)?;
    assert!(m.reload().is_err());
    m.edit_time("00:45".into());
    m.start(Countdown, at(4), 4)?;
    assert!(m.start(Pomodoro, at(5), 5).is_err());
    let timer = m.run_id(Countdown).unwrap().to_owned();
    m.pause(Countdown, &timer, "door", at(6), 6)?;
    assert!(m.reload().is_err());
    m.start(Countdown, at(9), 9)?;
    m.set_draft(Countdown, "Tea".into());
    m.set_draft(Pomodoro, "Reading".into());
    check.execute_batch("CREATE TRIGGER fail BEFORE UPDATE OF state ON sessions BEGIN SELECT RAISE(ABORT,'disk full'); END;")?;
    assert!(m.tick(at(52), 52).is_err());
    assert!(m.needs_retry());
    check.execute_batch("DROP TRIGGER fail;")?;
    m.retry()?;
    m.retry()?;
    assert_eq!(m.history[0].countdown, 45);
    assert_eq!(m.history[0].focus, 0);
    assert!(m.reload().is_err());
    m.start(Pomodoro, at(53), 53)?;
    m.pause(Pomodoro, &focus, "water", at(60), 60)?;
    m.start(Pomodoro, at(64), 64)?;
    m.tick(at(1554), 1554)?;
    assert_eq!(m.timer.phase, Phase::Short);
    assert_eq!(m.history[0].focus, 1500);
    let pauses=check.prepare("SELECT paused_start_utc,paused_end_utc,reason FROM session_pauses WHERE session_id=? ORDER BY paused_start_utc")?.query_map([focus],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,String>(2)?)))?.collect::<Result<Vec<_>,_>>()?;
    assert_eq!(pauses, [(3, 53, "call".into()), (60, 64, "water".into())]);
    assert_eq!(
        *cues.borrow(),
        [
            Some(Cue::Click),
            Some(Cue::Click),
            Some(Cue::Chime),
            Some(Cue::Chime)
        ]
    );
    m.quit(1555)?;
    drop(m);
    let store = Store::open(path)?;
    assert_eq!(store.draft("focus")?, "Reading");
    assert_eq!(store.draft("countdown")?, "Tea");
    Ok(())
}
#[test]
fn expire_during_form_and_abandon_paused_runs() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.db");
    let db = Store::open(&path)?;
    let check = Connection::open(&path)?;
    let (settings, _) = Settings::open(dir.path().join("config.yaml"));
    let mut m = Model::new(db, settings, |_| {})?;
    let n = Instant::now();
    m.edit_time("00:01".into());
    m.start(Countdown, n, 1)?;
    let id = m.run_id(Countdown).unwrap().to_owned();
    m.pause(Countdown, &id, "late", n + Duration::from_secs(1), 2)?;
    assert_eq!(m.state(Countdown), State::Ready);
    assert_eq!(
        check.query_row("SELECT count(*) FROM session_pauses", [], |r| r
            .get::<_, i64>(0))?,
        0
    );
    for (i, mode) in [Countdown, Pomodoro, Countdown].into_iter().enumerate() {
        m.start(mode, n, 4)?;
        let id = m.run_id(mode).unwrap().to_owned();
        m.pause(mode, &id, "call", n, 5)?;
        match i {
            0 => m.reset(mode, 6)?,
            1 => m.quit(7)?,
            _ => {}
        }
    }
    drop(m);
    let reopened = Store::open(path)?;
    assert_eq!(reopened.history()?[0].entries.len(), 1);
    assert_eq!(
        check.query_row(
            "SELECT count(*) FROM sessions WHERE state='abandoned'",
            [],
            |r| r.get::<_, i64>(0)
        )?,
        3
    );
    assert_eq!(
        check.query_row(
            "SELECT count(*) FROM session_pauses WHERE paused_end_utc IS NULL",
            [],
            |r| r.get::<_, i64>(0)
        )?,
        1
    );
    Ok(())
}
#[test]
fn reload_preserves_drafts_cycles_and_manual_time() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("config.yaml");
    let (settings, _) = Settings::open(path.clone());
    let mut m = Model::new(Store::open(":memory:")?, settings, |_| {})?;
    let n = Instant::now();
    m.set_draft(Pomodoro, "keep".into());
    m.edit_time("01:23".into());
    m.start(Pomodoro, n, 0)?;
    m.tick(n + Duration::from_secs(1500), 1500)?;
    fs::write(
        &path,
        DEFAULT.replace(
            "active_pomodoro_preset: Default",
            "active_pomodoro_preset: Deep work",
        ),
    )?;
    m.reload()?;
    assert_eq!(m.timer.profile.name, "Default");
    assert_eq!(m.countdown.input, "01:23");
    m.start(Pomodoro, n, 2000)?;
    m.tick(n + Duration::from_secs(300), 2300)?;
    assert_eq!(m.timer.profile.name, "Deep work");
    assert_eq!(m.draft(Pomodoro), "keep");
    fs::write(&path, "broken: [")?;
    assert!(m.reload().is_err());
    assert_eq!(m.settings.config.active().name, "Deep work");
    Ok(())
}
#[test]
fn failed_pause_and_resume_keep_previous_state() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.db");
    let db = Store::open(&path)?;
    let control = Connection::open(&path)?;
    let (settings, _) = Settings::open(dir.path().join("config.yaml"));
    let mut m = Model::new(db, settings, |_| {})?;
    let now = Instant::now();
    m.start(Pomodoro, now, 0)?;
    let id = m.run_id(Pomodoro).unwrap().to_owned();
    control.execute_batch("BEGIN IMMEDIATE")?;
    assert!(m.pause(Pomodoro, &id, "call", now, 1).is_err());
    assert!(matches!(m.state(Pomodoro), State::Running(_)));
    control.execute_batch("ROLLBACK")?;
    m.pause(Pomodoro, &id, "call", now, 2)?;
    control.execute_batch("BEGIN IMMEDIATE")?;
    assert!(m.start(Pomodoro, now, 3).is_err());
    assert_eq!(m.state(Pomodoro), State::Paused);
    control.execute_batch("ROLLBACK")?;
    m.start(Pomodoro, now, 4)?;
    assert_eq!(
        control.query_row("SELECT count(*) FROM session_pauses", [], |r| r
            .get::<_, i64>(0))?,
        1
    );
    Ok(())
}
#[test]
fn muted_countdown_and_reset() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let (settings, _) = Settings::open(dir.path().join("config.yaml"));
    let cues = Rc::new(RefCell::new(vec![]));
    let sink = cues.clone();
    let mut m = Model::new(Store::open(":memory:")?, settings, move |c| {
        sink.borrow_mut().push(c)
    })?;
    let n = Instant::now();
    m.start(Countdown, n, 1)?;
    m.reset(Countdown, 2)?;
    assert!(m.history.is_empty());
    m.sound()?;
    m.edit_time("0:01".into());
    m.start(Countdown, n, 3)?;
    m.tick(n + Duration::from_secs(1), 4)?;
    assert_eq!(*cues.borrow(), [Some(Cue::Click), None]);
    assert_eq!(m.history[0].countdown, 1);
    Ok(())
}
