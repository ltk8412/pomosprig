use chrono::{Duration, Local, TimeZone, Utc};
use pomosprig::timer::Phase;
use pomosprig::{profile::Profile, storage::*};
#[test]
fn restart_and_retry() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("test.db");
    let mut db = Store::open(&path)?;
    let mut p = Profile {
        name: "Reading".into(),
        ..Profile::default()
    };
    db.save_profile(&p)?;
    assert!(db.save_profile(&p).is_err());
    p = db.load()?.profiles.remove(0);
    p.focus = 12;
    db.save_profile(&p)?;
    db.sound(false)?;
    let midnight = Local
        .with_ymd_and_hms(2027, 1, 1, 0, 0, 0)
        .unwrap()
        .with_timezone(&Utc);
    for (offset, note) in [(-30, ""), (10, "chapter 1"), (45, "  ")] {
        let end = midnight + Duration::minutes(offset);
        let s = Session::new(Phase::Focus, end - Duration::minutes(25), end, 25, note);
        db.record(&s)?;
        db.record(&s)?;
    }
    drop(db);
    let d = Store::open(path)?.load()?;
    assert!(!d.sound);
    assert_eq!(d.profiles[0], p);
    assert_eq!(d.profiles.len(), 2);
    assert_eq!(d.history[0].date, "2027-01-01");
    assert_eq!(d.history[0].total, 3000);
    assert_eq!(d.history[1].total, 1500);
    assert_eq!(
        d.history[0]
            .entries
            .iter()
            .filter_map(|s| s.note.as_deref())
            .collect::<Vec<_>>(),
        ["chapter 1"]
    );
    Ok(())
}

#[test]
fn invalid_profiles_leave_last_selection_intact() -> anyhow::Result<()> {
    let mut db = Store::open(":memory:")?;
    let active = db.load()?.profiles.remove(0);
    for invalid in [
        Profile {
            name: "   ".into(),
            ..active.clone()
        },
        Profile {
            focus: 0,
            ..active.clone()
        },
        Profile {
            short: 0,
            ..active.clone()
        },
        Profile {
            long: 0,
            ..active.clone()
        },
        Profile {
            name: " default ".into(),
            ..Profile::default()
        },
    ] {
        assert!(db.save_profile(&invalid).is_err());
        assert_eq!(db.load()?.profiles[0], active);
    }
    Ok(())
}
