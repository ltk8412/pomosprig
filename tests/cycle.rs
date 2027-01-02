use pomosprig::{
    app::{
        Mode::{Countdown, Pomodoro, Stopwatch},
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
    assert!(m.latest(Countdown).is_none());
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
    for (mode, seconds, note) in [(Pomodoro, 1500, "Reading"), (Countdown, 45, "Tea")] {
        let last = m.latest(mode).unwrap();
        assert_eq!((last.seconds, last.note.as_deref()), (seconds, Some(note)));
    }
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
    m.quit(at(1555), 1555)?;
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
            1 => m.quit(n, 7)?,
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
    let data = dir.path().join("test.db");
    let mut m = Model::new(Store::open(&data)?, settings, |_| {})?;
    let check = Connection::open(&data)?;
    let n = Instant::now();
    m.set_draft(Pomodoro, "keep".into());
    m.edit_time("01:23".into());
    m.start(Pomodoro, n, 0)?;
    // A failed save stops the chain and leaves the break ready.
    check.execute_batch("CREATE TRIGGER fail BEFORE UPDATE OF state ON sessions BEGIN SELECT RAISE(ABORT,'disk full'); END;")?;
    assert!(m.tick(n + Duration::from_secs(1500), 1500).is_err());
    check.execute_batch("DROP TRIGGER fail;")?;
    m.retry()?;
    assert_eq!(m.timer.phase, Phase::Short);
    assert_eq!(m.state(Pomodoro), State::Ready);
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
    assert!(matches!(m.state(Pomodoro), State::Running(_)));
    assert_eq!(m.draft(Pomodoro), "keep");
    m.reset(Pomodoro, 2301)?;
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
#[test]
fn breaks_enforce_pause_reasons_and_block_reload() -> anyhow::Result<()> {
    for (breaks, phase, kind, length) in [
        (3, Phase::Short, "short_break", 300),
        (0, Phase::Long, "long_break", 900),
    ] {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("test.db");
        let config = dir.path().join("config.yaml");
        let yaml = DEFAULT.replace(
            "short_breaks_before_long: 3",
            &format!("short_breaks_before_long: {breaks}"),
        );
        fs::write(&config, &yaml)?;
        let (settings, warning) = Settings::open(config.clone());
        assert!(warning.is_none());
        let mut m = Model::new(Store::open(&path)?, settings, |_| {})?;
        let check = Connection::open(&path)?;
        let origin = Instant::now();
        let at = |s| origin + Duration::from_secs(s);
        m.start(Pomodoro, at(0), 0)?;
        m.tick(at(1500), 1500)?;
        assert_eq!(m.timer.phase, phase);

        // A valid edit on disk must stay unread until both timers are ready.
        fs::write(&config, yaml.replace("sound: true", "sound: false"))?;
        let id = m.run_id(Pomodoro).unwrap().to_owned();
        assert!(m.reload().is_err());
        assert!(m.select("Deep work").is_err());
        assert!(m.start(Countdown, at(1501), 1501).is_err());
        assert!(m.pause(Pomodoro, &id, " \t ", at(1502), 1502).is_err());
        assert!(matches!(m.state(Pomodoro), State::Running(_)));
        let pauses = || {
            check.query_row("SELECT count(*) FROM session_pauses", [], |r| {
                r.get::<_, i64>(0)
            })
        };
        assert_eq!(pauses()?, 0);

        m.pause(Pomodoro, &id, " door ", at(1510), 1510)?;
        assert!(m.reload().is_err());
        assert!(m.settings.config.sound);
        m.start(Countdown, at(1511), 1511)?;
        assert!(m.start(Pomodoro, at(1512), 1512).is_err());
        assert_eq!(m.state(Pomodoro), State::Paused);
        m.reset(Countdown, 1513)?;
        assert!(m.reload().is_err());

        // Resume at 1520 with ten seconds elapsed, then expire with the form open.
        m.start(Pomodoro, at(1520), 1520)?;
        let end = 1520 + length - 10;
        assert_eq!(m.left(Pomodoro, at(end - 1)), Duration::from_secs(1));
        m.pause(Pomodoro, &id, "too late", at(end), end as i64)?;
        assert_eq!(m.timer.phase, Phase::Focus);
        assert_eq!(pauses()?, 1);
        assert_eq!(
            check.query_row(
                "SELECT phase, state, seconds, paused_start_utc, paused_end_utc, reason
                 FROM sessions JOIN session_pauses ON session_id=sessions.id
                 WHERE sessions.id=?",
                [&id],
                |r| Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, String>(5)?,
                )),
            )?,
            (
                kind.into(),
                "completed".into(),
                length as i64,
                1510,
                1520,
                "door".into()
            )
        );
        assert_eq!(m.history[0].entries.len(), 1);
        assert!(m.reload().is_err());
        m.reset(Pomodoro, end as i64)?;
        m.reload()?;
        assert!(!m.settings.config.sound);
    }
    Ok(())
}
#[cfg(unix)]
#[test]
fn unwritable_config_keeps_settings_and_running_timer() -> anyhow::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir()?;
    let folder = dir.path().join("config");
    let path = folder.join("config.yaml");
    let (settings, warning) = Settings::open(path.clone());
    assert!(warning.is_none());
    let mut m = Model::new(Store::open(":memory:")?, settings, |_| {})?;
    let now = Instant::now();
    // Atomic saves need to create a file beside the config.
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555))?;
    if fs::write(folder.join("probe"), "").is_ok() {
        eprintln!("skipped: this user bypasses directory permissions");
        return Ok(());
    }
    let select = m.select("Deep work");
    m.start(Pomodoro, now, 0)?;
    let sound = m.sound();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755))?;
    assert!(select.is_err());
    assert!(sound.is_err());
    assert_eq!(m.settings.config.active().name, "Default");
    assert_eq!(m.timer.profile.name, "Default");
    assert!(m.settings.config.sound);
    assert_eq!(fs::read_to_string(&path)?, DEFAULT);
    assert_eq!(
        m.left(Pomodoro, now + Duration::from_secs(10)),
        Duration::from_secs(1490)
    );
    m.sound()?;
    assert!(!m.settings.config.sound);
    Ok(())
}
#[test]
fn cycle_repeats_until_stopped() -> anyhow::Result<()> {
    for breaks in [0, 3] {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("test.db");
        let config = dir.path().join("config.yaml");
        fs::write(
            &config,
            DEFAULT.replace(
                "short_breaks_before_long: 3",
                &format!("short_breaks_before_long: {breaks}"),
            ),
        )?;
        let (settings, _) = Settings::open(config);
        let cues = Rc::new(RefCell::new(vec![]));
        let sink = cues.clone();
        let mut m = Model::new(Store::open(&path)?, settings, move |c| {
            sink.borrow_mut().push(c)
        })?;
        let check = Connection::open(&path)?;
        let origin = Instant::now();
        let mut expected = vec![Some(Cue::Click)];
        let mut t = 0;
        m.start(Pomodoro, origin, 0)?;
        for _ in 0..2 {
            for i in 0..=breaks {
                let (rest, length) = if i == breaks {
                    (Phase::Long, 900)
                } else {
                    (Phase::Short, 300)
                };
                for (phase, length, cue) in
                    [(Phase::Focus, 1500, Cue::Chime), (rest, length, Cue::Bell)]
                {
                    assert_eq!(m.timer.phase, phase);
                    t += length;
                    m.tick(origin + Duration::from_secs(t), t as i64)?;
                    assert!(matches!(m.state(Pomodoro), State::Running(_)));
                    expected.push(Some(cue));
                }
            }
            assert_eq!((m.timer.phase, m.timer.completed), (Phase::Focus, 0));
        }
        assert_eq!(*cues.borrow(), expected);

        // Stop partway through the following break.
        t += 1500;
        m.tick(origin + Duration::from_secs(t), t as i64)?;
        assert_ne!(m.timer.phase, Phase::Focus);
        let id = m.run_id(Pomodoro).unwrap().to_owned();
        let focus = m.history.iter().map(|d| d.focus).sum::<i64>();
        m.reset(Pomodoro, t as i64 + 60)?;
        assert_eq!((m.timer.phase, m.timer.completed), (Phase::Focus, 0));
        assert_eq!(m.state(Pomodoro), State::Ready);
        assert_eq!(
            check.query_row(
                "SELECT state, started_utc, finished_utc FROM sessions WHERE id=?",
                [&id],
                |r| Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?
                )),
            )?,
            ("abandoned".into(), t as i64, t as i64 + 60)
        );
        m.tick(origin + Duration::from_secs(t + 9999), t as i64 + 9999)?;
        assert_eq!(m.state(Pomodoro), State::Ready);
        assert_eq!(m.history.iter().map(|d| d.focus).sum::<i64>(), focus);
    }
    Ok(())
}
#[test]
fn failed_automatic_start_leaves_next_phase_ready() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.db");
    let (settings, _) = Settings::open(dir.path().join("config.yaml"));
    let mut m = Model::new(Store::open(&path)?, settings, |_| {})?;
    let check = Connection::open(&path)?;
    let now = Instant::now();
    m.start(Pomodoro, now, 0)?;
    check.execute_batch(
        "CREATE TRIGGER fail BEFORE INSERT ON sessions BEGIN SELECT RAISE(ABORT,'disk full'); END;",
    )?;
    let end = now + Duration::from_secs(1500);
    assert!(m.tick(end, 1500).is_err());
    assert!(!m.needs_retry());
    assert_eq!(m.history[0].focus, 1500);
    assert_eq!(m.timer.phase, Phase::Short);
    assert_eq!(m.state(Pomodoro), State::Ready);
    check.execute_batch("DROP TRIGGER fail;")?;
    m.start(Pomodoro, end, 1501)?;
    assert!(matches!(m.state(Pomodoro), State::Running(_)));
    Ok(())
}
#[test]
fn quit_stops_both_timers_and_records_their_end() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.db");
    let (settings, _) = Settings::open(dir.path().join("config.yaml"));
    let mut m = Model::new(Store::open(&path)?, settings, |_| {})?;
    let now = Instant::now();
    m.start(Pomodoro, now, 10)?;
    let id = m.run_id(Pomodoro).unwrap().to_owned();
    m.pause(Pomodoro, &id, "call", now, 20)?;
    m.start(Countdown, now, 30)?;
    m.quit(now, 40)?;
    assert!(m.idle());
    let rows = Connection::open(&path)?
        .prepare("SELECT phase, state, finished_utc FROM sessions ORDER BY started_utc")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<Vec<(String, String, i64)>, _>>()?;
    assert_eq!(
        rows,
        [
            ("focus".into(), "abandoned".into(), 40),
            ("countdown".into(), "abandoned".into(), 40)
        ]
    );
    Ok(())
}
#[test]
fn stopwatch_saves_elapsed_time_and_excludes_other_timers() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.db");
    let (settings, _) = Settings::open(dir.path().join("config.yaml"));
    let cues = Rc::new(RefCell::new(vec![]));
    let sink = cues.clone();
    let mut m = Model::new(Store::open(&path)?, settings, move |c| {
        sink.borrow_mut().push(c)
    })?;
    let check = Connection::open(&path)?;
    let origin = Instant::now();
    let at = |s| origin + Duration::from_secs(s);

    // A running timer blocks the stopwatch. A paused one does not.
    m.start(Pomodoro, at(0), 0)?;
    assert!(m.start(Stopwatch, at(1), 1).is_err());
    let focus = m.run_id(Pomodoro).unwrap().to_owned();
    m.pause(Pomodoro, &focus, "call", at(2), 2)?;
    m.start(Stopwatch, at(10), 10)?;
    assert!(m.start(Stopwatch, at(11), 11).is_err());
    let error = m.start(Pomodoro, at(11), 11).unwrap_err().to_string();
    assert_eq!(error, "Stop Stopwatch first");
    assert!(m.start(Countdown, at(11), 11).is_err());
    assert!(m.reload().is_err());
    let id = m.run_id(Stopwatch).unwrap().to_owned();
    assert!(m.pause(Stopwatch, &id, "call", at(12), 12).is_err());

    // It never completes by itself, and a failed save keeps it running.
    m.tick(at(5000), 5000)?;
    assert_eq!(m.clock(Stopwatch, at(5000)), 4990);
    m.set_draft(Stopwatch, "  Reading  ".into());
    check.execute_batch("CREATE TRIGGER fail BEFORE UPDATE OF state ON sessions BEGIN SELECT RAISE(ABORT,'disk full'); END;")?;
    assert!(m.stop(Stopwatch, at(5001), 5001).is_err());
    assert_eq!(m.clock(Stopwatch, at(5002)), 4992);
    check.execute_batch("DROP TRIGGER fail;")?;
    m.stop(Stopwatch, at(5010), 5010)?;
    assert_eq!(m.state(Stopwatch), State::Ready);
    assert_eq!(m.clock(Stopwatch, at(5010)), 0);
    assert_eq!(m.state(Pomodoro), State::Paused);
    assert_eq!(m.draft(Stopwatch), "  Reading  ");
    let last = m.latest(Stopwatch).unwrap();
    assert_eq!(
        (
            last.started,
            last.finished,
            last.seconds,
            last.note.as_deref()
        ),
        (10, 5010, 5000, Some("Reading"))
    );
    assert!(m.latest(Pomodoro).is_none() && m.latest(Countdown).is_none());
    assert_eq!(*cues.borrow(), [Some(Cue::Click), Some(Cue::Click)]);

    // Less than a second is discarded. Quit saves a running stopwatch.
    m.start(Stopwatch, at(5020), 5020)?;
    m.stop(Stopwatch, at(5020) + Duration::from_millis(999), 5021)?;
    assert_eq!(m.history.iter().map(|d| d.stopwatch).sum::<i64>(), 5000);
    m.start(Stopwatch, at(5030), 5030)?;
    m.quit(at(5040), 5040)?;
    assert!(m.idle());
    drop(m);
    let store = Store::open(path)?;
    let days = store.history()?;
    assert_eq!(days.iter().map(|d| d.stopwatch).sum::<i64>(), 5010);
    assert_eq!(store.draft("stopwatch")?, "  Reading  ");
    Ok(())
}
