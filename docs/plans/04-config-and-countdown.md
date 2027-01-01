# YAML settings, Pomodoro presets, and a countdown timer

Proposed for the first release. This plan supersedes the profile editor, settings storage, and timer navigation in [01-features](01-features.md) and [02-implementation](02-implementation.md). Use a fresh database and edit only `migrations/001.sql`. Remove legacy upgrade code and fixtures. No additional migration or import is needed.

## User experience

Launch on **Pomodoro**. The three tabs are **Pomodoro** (new tomato outline icon), **Timer** (existing clock), and **History**. Remove the Profiles tab and editor. Edit both preset lists in one YAML file. Use the small **Reload config** icon beside the speaker icon in the tab row to apply changes without restarting.

- **Pomodoro** shows a button for each Pomodoro preset in file order, with the active one highlighted. Select a different preset while ready for focus to reset the cycle and display its focus time. Clicking the active Pomodoro preset does nothing. Disable switching during breaks and while running or paused. Preserve the focus note and the existing manual phase starts.
- **Timer** opens with the first preset loaded. Show an editable minutes:seconds field, preset buttons, Start/Pause/Resume, Reset, and a session note. Clicking a preset fills the field without starting. Typing a custom value changes only this timer. Highlight a matching preset and clear the highlight for a custom time.
- Lock the field and presets while running or paused. Reset cancels without adding a completed history entry and restores the last valid initial time. At zero, record once and return to that same ready time. Never start a break or advance the Pomodoro cycle.
- **History** groups focus and countdown entries by local completion date. Label each entry Pomodoro or Timer and show its duration, start and finish times, and optional note. Keep daily focus totals exclusive to focus. Show a separate Timer total, including days with only countdowns. Keep breaks out of the list.

**Only one timer may run at a time.** While a Pomodoro focus or break is running, disable Timer Start and Resume, and vice versa. Identify the running timer and explain how to pause it. Switching tabs or hiding the window leaves it running. Pausing frees the other timer to start or resume. Preserve the paused timer’s remaining time and cycle progress until it resumes or resets.

**Pausing requires a reason.** For focus, either break, and Timer, Pause opens a form with a reason field, Confirm pause, and Cancel. The timer keeps counting while the form is open. Require a nonblank trimmed reason on confirmation. Cancel or Escape dismisses the form and the timer continues. If the session expires first, dismiss the form and complete the session normally. A reason belongs to one pause and is separate from the session note.

Keep separate autosaved drafts for Pomodoro and Timer. As today, completing or resetting leaves the draft available for reuse. Restart restores drafts and the selected Pomodoro preset, with both timers ready.

## Configuration contract

Use `$XDG_CONFIG_HOME/pomosprig/config.yaml` when the variable is absolute. For an unset, empty, or relative value, use `~/.config/pomosprig/config.yaml`. Create the directory and install the embedded default file on first launch. Use the same file as the documented example and test fixture.

```yaml
sound: true
active_pomodoro_preset: Default
pomodoro_presets:
  - name: Default
    focus_minutes: 25
    short_break_minutes: 5
    long_break_minutes: 15
    short_breaks_before_long: 3
  - name: Deep work
    focus_minutes: 50
    short_break_minutes: 10
    long_break_minutes: 20
    short_breaks_before_long: 2
timer_presets:
  - name: Tea
    time: "03:30"
  - name: Stretch
    time: "05:00"
  - name: Reading
    time: "15:00"
```

- Require nonempty lists and nonblank names unique within each list after trimming and ignoring case. Resolve the active Pomodoro preset by name. Accept positive whole minutes and a nonnegative short break count. Zero means a long break after every focus.
- Use one parser for YAML time strings and keyboard input. Accept one or more minute digits, a colon, and exactly two seconds digits from 00 to 59. Display at least two minute digits. Reject zero duration, signs, fractions, malformed text, and overflow. Disable Start on invalid input and explain the error by the field.
- Persist Pomodoro preset selection and the speaker toggle in YAML. Update only those values, preserving list order, user edits, and comments. Check for external changes before saving and avoid overwriting a changed file. Write atomically via a temporary file in the same directory.
- At startup, if configuration is invalid or unreadable, show the path and cause, use embedded defaults until a successful reload, and leave the file untouched. Explain when changes are temporary. Report save failures without interrupting a running timer.

### Reload config

Enable **Reload config** only when both timers are in the `Ready` state. A running or paused focus session, break, or countdown disables reload on every tab. Enforce this in the shared model before reading the file and again before applying any asynchronous result.

Read and validate the entire file before applying any changes. On failure, keep the last working settings, show the path and cause, and let the user fix the file and retry. On success, refresh sound and both button lists immediately. Never write back during reload or change either note draft.

- Apply a changed Pomodoro selection or rhythm when ready for focus. While a break is ready but has yet to start, keep the current rhythm until the next ready focus and indicate the pending change. Preserve cycle progress if the selected preset and its values are unchanged.
- For a ready Timer with a selected preset, refresh its value by name. If removed, keep its time as a custom value. Preserve manual input.

## Delivery order

### 1. Separate configuration from user data

Add `src/config.rs`, export it from `src/lib.rs`, and adapt `src/profile.rs` to drop SQLite IDs. Choose a YAML reader and editing strategy that passes the preservation tests. Update both Cargo lockfiles. Validate settings and convert times to `Duration` at the boundary. In `src/app.rs`, load settings independently of history so database refreshes cannot overwrite selections.

Keep the existing XDG data path for `history.sqlite3`. In `migrations/001.sql` store only user-produced data.

- Give each run a stable session ID on Start. Store its phase, UTC start, and lifecycle state (in progress, completed, or abandoned). On completion, store the UTC finish, positive active seconds, and optional focus or countdown note. History and daily totals query completed sessions only.
- Add `session_pauses` in the same migration. Each row has its own primary key, a required `session_id` foreign key to `sessions.id`, `paused_start_utc`, nullable `paused_end_utc`, and a required nonblank `reason`. Use UTC Unix seconds. Check that end is at or after start and use a partial unique index on session ID for rows with an open end. Enable SQLite foreign keys on the writing connection.
- Persist one interval at confirmation and close that same row on successful Resume. Record Reset or orderly Quit as the end of an open pause and mark the unfinished session abandoned in the same transaction. On startup after an abrupt exit, mark interrupted runs abandoned and leave any unknown pause end null. Keep their recorded reasons available in SQLite.
- Store user-written drafts in a small `drafts` table keyed by focus or countdown. Remove profiles, preferences, and all settings seeds.
- In `src/storage.rs`, replace the minutes-only session constructor with one accepting exact duration. Map stored kinds explicitly, keeping countdown outside the Pomodoro phase sequence. Load both visible kinds and accumulate separate daily totals. Keep retry writes idempotent by session ID.

### 2. Enforce one running timer and save completions

Keep Pomodoro transitions in `src/timer.rs`. Add a one-shot countdown in `src/countdown.rs` and export it. Share elapsed-time arithmetic where useful. Pass monotonic time into both timers. Track initial and remaining duration separately, preserve the first wall-clock start across pauses, and exclude paused time from active seconds.

In `src/app.rs` and `desktop/src/main.rs`, advance only the running timer from the visible and hidden tick paths. Enforce the Start/Resume restriction in the shared model as well as the UI. Reject conflicting requests without changing either timer. When sound is enabled, play the existing click once on a fresh countdown Start and the chime once when the countdown reaches zero, including while hidden to the tray. Trigger playback from model transitions so tab changes, extra ticks, and history save retries cannot repeat a cue. Snapshot each note at completion. Track pending draft writes per timer and retain the existing completion retry path. Drain writes on Quit and surface unresolved failures for retry.

Route every Pause action through the reason form and validate the reason again in the model. At confirmation, recheck the session ID, running state, and remaining time. Use the confirmation instant for the pause boundary. Serialize transitions while the write is pending. On failure keep the prior timer state, preserve the reason for retry, and show the error. Resume closes the interval only after the model grants the timer permission to run. Use stable pause IDs so a retry cannot create a second interval.

### 3. Wire the desktop views and document the change

In `desktop/src/ui.rs`, replace the editor with Pomodoro preset buttons, connect the shared Reload config button to the configuration loader in `src/app.rs`, build the Timer view, and update History. Keep independent note inputs bound to their own drafts. Wrap or scroll long button lists so primary controls remain usable at compact size. Register the tomato SVG in `desktop/src/icons.rs`, remove the unused user icon, and update asset credits. Update `README.md` and `PROJECT.md` with the config path, editing workflow, controls, and history semantics.

## Acceptance checks

Run `just check` for the integrated change. Use `just core-check` for core work when desktop dependencies are unavailable. Use temporary directories, isolated SQLite databases, and injected time.

- **Config** — Test XDG resolution and first launch, custom presets of both kinds, selection and sound across restart, comment preservation, external changes, invalid YAML, missing active Pomodoro preset, duplicate names, and unwritable files. Confirm the schema contains no settings tables.
- **Reload config** — Change both preset lists and sound on disk. For both running and paused states of focus, each break, and countdown, verify that the button is disabled across tabs and the model rejects reload without changing settings. Reset or finish one timer while the other is paused and verify reload stays disabled. Verify reload works once both timers are ready. Verify immediate and deferred changes, preserved custom input, unaffected drafts, and no extra history rows. Try a malformed file, correct it, and reload successfully without restarting.
- **Pause reasons** — For focus, both breaks, and countdown, exercise blank input, Cancel, and expiry during entry. Each produces zero pause rows. Confirm and resume twice within one session using different reasons. Reopen SQLite and verify two rows with the same session ID, the expected UTC boundaries, and the correct reasons. Check active seconds exclude both pauses. Cover blocked resume, failed writes and retries, paused Reset, orderly Quit, and interrupted runs.
- **One running timer** — Test both directions, including breaks. Reject Start and Resume while the other timer runs. Pause one, start the other, and verify only the running timer advances. After completion or reset, resume the paused timer from its saved time.
- **Pomodoro** — In `tests/cycle.rs`, retain long-break and zero-short-break coverage. Verify switching presets starts a fresh cycle only when allowed.
- **Timer** — Test `0:01`, `03:30`, and `120:00`, plus `00:00`, `1:60`, incomplete input, and overflow. Load Tea, edit to `00:45`, pause, resume, and finish. Expect one 45-second entry even after extra ticks. Reset mid-run produces no completed entry.
- **Countdown audio** — Capture emitted cues for Start, Pause, Resume, and expiry. Expect exactly one click followed by one chime. Verify mute suppresses both, Reset before expiry produces no chime, and hidden expiry plays the chime once.
- **History** — In `tests/history.rs`, finish the timers in sequence with distinct notes. Fail and retry both writes, reopen, and verify one row each. Check draft isolation, blank notes, timer-only days, and local midnight. A 25-minute focus plus Tea yields 25 minutes of focus and 3 minutes 30 seconds of Timer time.
- **Desktop** — Check tab labels and icons, preset clicks without auto-start, keyboard editing, disabled controls, and compact layout. Switch tabs, hide to tray, let the running timer finish, restore, and verify history and sound. Confirm Quit remains tray-only.
