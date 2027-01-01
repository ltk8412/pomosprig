CREATE TABLE sessions (
 id TEXT PRIMARY KEY NOT NULL,
 phase TEXT NOT NULL CHECK(phase IN ('focus','short_break','long_break','countdown')),
 state TEXT NOT NULL DEFAULT 'in_progress' CHECK(state IN ('in_progress','completed','abandoned')),
 started_utc INTEGER NOT NULL,
 finished_utc INTEGER CHECK(finished_utc >= started_utc),
 seconds INTEGER CHECK(seconds > 0),
 note TEXT CHECK(note IS NULL OR phase IN ('focus','countdown')),
 CHECK(state != 'completed' OR (finished_utc IS NOT NULL AND seconds IS NOT NULL))
);
CREATE INDEX sessions_by_finish ON sessions(finished_utc DESC) WHERE state='completed';
CREATE TABLE session_pauses (
 id TEXT PRIMARY KEY NOT NULL,
 session_id TEXT NOT NULL REFERENCES sessions(id),
 paused_start_utc INTEGER NOT NULL,
 paused_end_utc INTEGER CHECK(paused_end_utc >= paused_start_utc),
 reason TEXT NOT NULL CHECK(length(trim(reason)) > 0)
);
CREATE INDEX pauses_by_session ON session_pauses(session_id, paused_start_utc);
CREATE UNIQUE INDEX open_pause ON session_pauses(session_id) WHERE paused_end_utc IS NULL;
CREATE TABLE drafts (
 kind TEXT PRIMARY KEY NOT NULL CHECK(kind IN ('focus','countdown')),
 text TEXT NOT NULL
);
PRAGMA user_version=1;
