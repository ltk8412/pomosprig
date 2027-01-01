CREATE TABLE IF NOT EXISTS profiles(
 id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE,
 focus INTEGER NOT NULL CHECK(focus>0), short INTEGER NOT NULL CHECK(short>0),
 long INTEGER NOT NULL CHECK(long>0), breaks INTEGER NOT NULL CHECK(breaks>=0)
);
CREATE TABLE IF NOT EXISTS preferences(
 id INTEGER PRIMARY KEY CHECK(id=1), active INTEGER NOT NULL REFERENCES profiles(id),
 sound INTEGER NOT NULL DEFAULT 1, draft TEXT NOT NULL DEFAULT ''
);
INSERT INTO profiles SELECT 1,'Default',25,5,15,3 WHERE NOT EXISTS (SELECT 1 FROM profiles);
INSERT INTO preferences(id,active) SELECT 1,1 WHERE NOT EXISTS (SELECT 1 FROM preferences);
CREATE TABLE sessions(
 id TEXT PRIMARY KEY,
 phase TEXT NOT NULL CHECK(phase IN ('focus','short_break','long_break')),
 started_utc INTEGER, -- Unknown only for sessions recorded before start tracking.
 finished_utc INTEGER NOT NULL,
 seconds INTEGER NOT NULL CHECK(seconds>0),
 note TEXT,
 CHECK(started_utc IS NULL OR started_utc <= finished_utc),
 CHECK(phase='focus' OR note IS NULL)
);
CREATE INDEX sessions_by_phase_finish ON sessions(phase,finished_utc DESC);
PRAGMA user_version=1;
