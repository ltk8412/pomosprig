use chrono::{Local, TimeZone};
use pomosprig::storage::Store;
#[test]
fn totals_follow_local_finish_date_and_kind() -> anyhow::Result<()> {
    let store = Store::open(":memory:")?;
    let midnight = Local
        .with_ymd_and_hms(2027, 1, 1, 0, 0, 0)
        .unwrap()
        .timestamp();
    for (id, kind, offset, seconds) in [
        ("a", "countdown", -1, 45),
        ("b", "focus", 10, 1500),
        ("c", "countdown", 20, 210),
        ("d", "short_break", 30, 300),
        ("e", "stopwatch", 40, 75),
    ] {
        let end = midnight + offset;
        store.start(id, kind, end - seconds)?;
        store.finish(id, end, seconds, None)?;
        store.finish(id, end, seconds, None)?;
    }
    let days = store.history()?;
    assert_eq!(days.len(), 2);
    assert_eq!(days[0].date, "2027-01-01");
    assert_eq!((days[0].focus, days[0].countdown), (1500, 210));
    assert_eq!((days[0].stopwatch, days[1].stopwatch), (75, 0));
    assert_eq!((days[1].focus, days[1].countdown), (0, 45));
    Ok(())
}
