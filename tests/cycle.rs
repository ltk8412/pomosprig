use pomosprig::{
    app::Model,
    audio::Cue,
    profile::Profile,
    storage::Store,
    timer::{Phase, State},
};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

fn flush(model: &mut Model) {
    let timeout = Instant::now() + Duration::from_secs(3);
    while model.busy() {
        assert!(Instant::now() < timeout);
        model.poll();
        std::thread::sleep(Duration::from_millis(1));
    }
}
#[test]
fn focus_break_focus_with_failed_save() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("history.db");
    let cues = Rc::new(RefCell::new(Vec::new()));
    let sink = cues.clone();
    let mut model = Model::new(Store::open(&path)?, move |cue| sink.borrow_mut().push(cue))?;
    let control = rusqlite::Connection::open(&path)?;
    control.execute_batch(
        "CREATE TRIGGER fail BEFORE INSERT ON sessions BEGIN SELECT RAISE(ABORT,'disk full'); END;",
    )?;
    let origin = Instant::now();
    let wall = chrono::Utc::now();
    let mut now = origin;
    model.advance_at(now, true, wall + (now - origin));
    model.save(Profile {
        name: "Unavailable".into(),
        ..Profile::default()
    });
    assert!(!model.busy());
    now += Duration::from_secs(15);
    model.advance_at(now, true, wall + (now - origin));
    now += Duration::from_secs(100);
    model.advance_at(now, true, wall + (now - origin));
    now += Duration::from_secs(1485);
    model.set_draft("chapter one");
    model.advance_at(now, false, wall + (now - origin));
    model.advance_at(now, false, wall + (now - origin));
    flush(&mut model);
    assert!(model.retry.is_some());
    assert!(model.data.history.is_empty());
    control.execute_batch("DROP TRIGGER fail;")?;
    model.retry();
    flush(&mut model);
    let focus = &model.data.history[0].entries[0];
    assert_eq!(focus.finished - focus.started.unwrap(), 1600);
    assert_eq!(focus.seconds, 1500);
    assert_eq!(model.timer.phase, Phase::Short);
    assert_eq!(model.timer.state, State::Ready);
    model.advance_at(now, true, wall + (now - origin));
    now += Duration::from_secs(300);
    model.advance_at(now, false, wall + (now - origin));
    flush(&mut model);
    let short: (i64, i64, Option<String>) = control.query_row(
        "SELECT finished_utc-started_utc,seconds,note FROM sessions WHERE phase='short_break'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    assert_eq!(short, (300, 300, None));
    assert_eq!(
        *cues.borrow(),
        [
            Some(Cue::Click),
            Some(Cue::Chime),
            Some(Cue::Drop),
            Some(Cue::Bell)
        ]
    );
    model.set_draft("");
    model.toggle_sound();
    flush(&mut model);
    model.advance_at(now, true, wall + (now - origin));
    now += Duration::from_secs(1500);
    model.advance_at(now, false, wall + (now - origin));
    flush(&mut model);
    assert_eq!(cues.borrow().len(), 5);
    assert_eq!(cues.borrow()[4], None);
    let data = Store::open(&path)?.load()?;
    assert!(!data.sound);
    assert_eq!(data.history.iter().map(|day| day.total).sum::<i64>(), 3000);
    assert_eq!(
        data.history
            .iter()
            .flat_map(|day| &day.entries)
            .filter_map(|s| s.note.as_deref())
            .collect::<Vec<_>>(),
        ["chapter one"]
    );
    Ok(())
}

#[test]
fn draft_survives_restart_and_history_keeps_its_own_copy() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("history.db");
    let open = || Model::new(Store::open(&path)?, |_| {});
    let mut model = open()?;
    model.set_draft("First");
    model.set_draft("First draft");
    model.set_draft("  Chapter 2 — sửa lỗi  ");
    flush(&mut model);
    drop(model);

    let mut model = open()?;
    assert_eq!(model.draft(), "  Chapter 2 — sửa lỗi  ");
    assert!(model.data.history.is_empty());
    let now = Instant::now();
    model.advance(now, true);
    model.advance(now + Duration::from_secs(1500), false);
    flush(&mut model);
    drop(model);

    let mut model = open()?;
    assert_eq!(model.draft(), "  Chapter 2 — sửa lỗi  ");
    model.set_draft("");
    flush(&mut model);
    drop(model);

    let model = open()?;
    assert_eq!(model.draft(), "");
    assert_eq!(
        model.data.history[0].entries[0].note.as_deref(),
        Some("Chapter 2 — sửa lỗi")
    );
    Ok(())
}

#[test]
fn existing_database_migrates_and_failed_draft_can_retry() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("old.db");
    let db = rusqlite::Connection::open(&path)?;
    db.execute_batch("CREATE TABLE preferences(id INTEGER PRIMARY KEY,active INTEGER,sound INTEGER);
        INSERT INTO preferences VALUES(1,1,1);
        CREATE TABLE sessions(id TEXT PRIMARY KEY,finished_utc INTEGER,day TEXT,seconds INTEGER,note TEXT);
        PRAGMA user_version=1;")?;
    db.execute_batch("INSERT INTO sessions VALUES('old',0,'2026-12-31',60,'older note');")?;
    let mut model = Model::new(Store::open(&path)?, |_| {})?;
    assert_eq!(model.draft(), "");
    assert_eq!(model.data.history[0].entries[0].started, None);
    assert_eq!(
        model.data.history[0].entries[0].note.as_deref(),
        Some("older note")
    );
    db.execute_batch("CREATE TRIGGER fail BEFORE UPDATE OF draft ON preferences BEGIN SELECT RAISE(ABORT,'disk full'); END;")?;
    model.set_draft("keep this");
    flush(&mut model);
    assert!(model.draft_error.is_some());
    assert_eq!(model.draft(), "keep this");
    db.execute_batch("DROP TRIGGER fail;")?;
    model.flush_draft();
    flush(&mut model);
    assert!(model.draft_error.is_none());
    assert_eq!(Store::open(path)?.draft()?, "keep this");
    Ok(())
}

#[test]
fn long_break_timestamps_and_reset() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("history.db");
    let mut model = Model::new(Store::open(&path)?, |_| {})?;
    model.save(Profile {
        name: "Deep work".into(),
        focus: 1,
        breaks: 0,
        long: 2,
        ..Profile::default()
    });
    flush(&mut model);
    let origin = Instant::now();
    let wall = chrono::Utc::now();
    let mut now = origin;
    model.advance_at(now, true, wall + (now - origin));
    now += Duration::from_secs(60);
    model.advance_at(now, false, wall + (now - origin));
    flush(&mut model);
    assert_eq!(model.timer.phase, Phase::Long);
    model.advance_at(now, true, wall + (now - origin));
    now += Duration::from_secs(20);
    model.timer.reset();
    model.advance_at(now, true, wall + (now - origin));
    now += Duration::from_secs(120);
    model.advance_at(now, false, wall + (now - origin));
    model.advance_at(now, false, wall + (now - origin));
    flush(&mut model);
    let db = rusqlite::Connection::open(path)?;
    let count: i64 = db.query_row("SELECT count(*) FROM sessions", [], |r| r.get(0))?;
    assert_eq!(count, 2);
    let long: (i64, i64) = db.query_row(
        "SELECT finished_utc-started_utc,seconds FROM sessions WHERE phase='long_break'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    assert_eq!(long, (120, 120));
    assert_eq!(model.data.history[0].total, 60);
    Ok(())
}

#[test]
fn version_two_preserves_draft_and_history_without_day() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("old.db");
    let db = rusqlite::Connection::open(&path)?;
    db.execute_batch("CREATE TABLE preferences(id INTEGER PRIMARY KEY,active INTEGER,sound INTEGER,draft TEXT);
        INSERT INTO preferences VALUES(1,1,0,'keep');
        CREATE TABLE sessions(id TEXT PRIMARY KEY,finished_utc INTEGER,day TEXT,seconds INTEGER,note TEXT);
        CREATE INDEX by_day ON sessions(day DESC,finished_utc DESC);
        INSERT INTO sessions VALUES('old',1800000000,'2027-01-15',60,'original');
        PRAGMA user_version=2;")?;
    for _ in 0..2 {
        let store = Store::open(&path)?;
        assert_eq!(store.draft()?, "keep");
        let data = store.load()?;
        assert!(!data.sound);
        assert_eq!(data.history[0].entries.len(), 1);
        assert_eq!(data.history[0].entries[0].finished, 1800000000);
        assert_eq!(data.history[0].entries[0].started, None);
    }
    let days: i64 = db.query_row(
        "SELECT count(*) FROM pragma_table_info('sessions') WHERE name='day'",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(days, 0);
    Ok(())
}
