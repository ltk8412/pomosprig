//! Fills the empty development database with sample sessions and notes. Run it with `just seed`.
use anyhow::{Context, Result, ensure};
use chrono::{Days, Local, NaiveTime, TimeZone};
use pomosprig::{config, storage::Store};
use std::fs::File;
use uuid::Uuid;

/// Phase, minutes, and an optional note. Sessions of a day follow each other.
type Session = (&'static str, i64, Option<&'static str>);

const BREAK: Session = ("short_break", 5, None);

/// The latest day comes first.
const DAYS: [&[Session]; 4] = [
    &[
        (
            "focus",
            25,
            Some("Outline the **release notes**\n- new note field\n- ~~old screenshots~~"),
        ),
        BREAK,
        ("countdown", 15, Some("Read *Deep Work*, chapter 3")),
        ("stopwatch", 42, Some("Pair on the **tray** bug")),
        BREAK,
        ("focus", 25, Some("Write tests for *midnight* totals")),
    ],
    &[
        ("focus", 25, Some("Plan the week")),
        BREAK,
        ("focus", 25, Some("Review **two** pull requests")),
        BREAK,
        ("focus", 25, None),
        BREAK,
        ("focus", 25, Some("Fix the *flaky* reload test")),
        ("long_break", 15, None),
        ("countdown", 5, Some("Stretch")),
    ],
    &[
        ("stopwatch", 68, Some("Sketch the **history** page")),
        BREAK,
        ("focus", 50, Some("Try *three* color themes")),
    ],
    &[
        ("focus", 25, Some("Read the SQLite docs")),
        BREAK,
        ("focus", 25, Some("First draft of the schema")),
        ("countdown", 3, None),
    ],
];

const DRAFTS: [(&str, &str); 3] = [
    (
        "focus",
        "**Finish the README**\n- add the *logo*\n- take screenshots\n- ~~split the developer docs~~\n\nAsk about the **v0.0.1** release date.",
    ),
    ("countdown", "Read *Deep Work*, chapter 4"),
    ("stopwatch", "Sort the **bug reports**"),
];

fn main() -> Result<()> {
    ensure!(
        cfg!(debug_assertions),
        "Only a debug build may seed: a release build uses your real data"
    );
    let dir = config::app_dir("XDG_DATA_HOME", ".local/share")?;
    std::fs::create_dir_all(&dir)?;
    let lock = File::create(dir.join("session.lock"))?;
    lock.try_lock().context("Quit PomoSprig Dev first")?;
    let store = Store::open(dir.join("history.sqlite3"))?;
    let mut used = !store.history()?.is_empty();
    for (kind, _) in DRAFTS {
        used |= !store.draft(kind)?.is_empty();
    }
    ensure!(
        !used,
        "The database already has data. Delete {} to start over",
        dir.display()
    );

    let now = Local::now();
    for (age, sessions) in (0..).zip(DAYS) {
        let mut wall = if age == 0 {
            // End shortly before now, so that nothing lies in the future.
            let minutes: i64 = sessions.iter().map(|(_, minutes, _)| minutes).sum();
            now.timestamp() - (minutes + 10) * 60
        } else {
            let day = now.date_naive() - Days::new(age);
            let morning = day.and_time(NaiveTime::from_hms_opt(9, 10, 0).unwrap());
            Local
                .from_local_datetime(&morning)
                .earliest()
                .context("No such local time")?
                .timestamp()
        };
        for (phase, minutes, note) in sessions {
            let id = Uuid::new_v4().to_string();
            store.start(&id, phase, wall)?;
            wall += minutes * 60;
            store.finish(&id, wall, minutes * 60, *note)?;
        }
    }
    for (kind, text) in DRAFTS {
        store.save_draft(kind, text)?;
    }
    println!("Seeded {}", dir.display());
    Ok(())
}
