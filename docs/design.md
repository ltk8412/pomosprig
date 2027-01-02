# PomoSprig design

How PomoSprig behaves and why, as implemented. This replaces the numbered plans that guided the first release; they remain in git history under `docs/plans/`. The [README](../README.md) covers installation, usage and the theme key table, and the [development guide](development.md) covers building and packaging. Update this file when behavior changes.

## Timers

There are four tabs: **Pomodoro**, **Timer**, **Stopwatch** and **History**. The app opens on Pomodoro in a resizable window, 400 wide and 80% of the screen height. Reload config and the speaker toggle stay at the bottom right while the page above them scrolls.

### Pomodoro

- Start begins a run. Each focus session and break then starts automatically when the previous one ends, and the cycle repeats until stopped. The default rhythm is 25 minutes of focus, 5-minute short breaks, and a 15-minute long break after the fourth focus session.
- `short_breaks_before_long` counts the short breaks in a cycle. Zero gives a long break after every focus session. Finishing the long break starts a new cycle.
- Stop ends the whole run, records when the current session ended, and returns to the first focus session of a cycle. It is disabled when there is nothing to stop.
- If a finished session cannot be saved, or the next one cannot be recorded, the run halts with the next phase ready. Press Start to continue.
- Presets can be switched only while focus is ready. Choosing a different one starts a new cycle. Choosing the active one does nothing.

### Timer

- A one-shot countdown, separate from the Pomodoro cycle. It opens with the first timer preset.
- The ready time uses the same large clock as a running countdown. Minutes and seconds are edited separately around a fixed colon. Clicking a number selects it so typing replaces it. Tab or a typed colon moves from minutes to seconds, and Enter finishes.
- Presets fill the time without starting. A typed value that equals a preset highlights that preset.
- Minutes accept up to four digits and seconds accept 00 to 59; other typing is ignored. Missing digits become zeros. A total of zero shows an error below the time and disables Start.
- The time cannot be edited and the presets are disabled while running or paused. Stop and completion both return to the initial time. Stop also records when the session ended, and is disabled when the timer is ready.

### Stopwatch

- Counts up from zero until stopped. It has no pause.
- Stop saves the elapsed time and note as a completed session and returns to zero. Runs under one second are discarded.
- If the save fails, the stopwatch keeps running and shows the error.

### One running timer

Only one timer runs at a time, including breaks. The model rejects Start and Resume while another timer runs, and the UI disables the button and says which timer to pause or stop. A paused timer keeps its remaining time while another runs.

### Pausing

Pause opens a form that needs a nonblank reason. The clock keeps running until the reason is confirmed. Cancel or Escape closes the form. If the session expires first, it completes normally and no pause is recorded. A failed write leaves the timer running and the form open.

### Notes

The note is a multi-line field below the timer. It fills the height left in the window, shows at least six lines, and scrolls longer text. Enter starts a new line and Tab moves to the next control.

Three buttons above it, or Ctrl+B and Ctrl+I, set bold, italic and strikethrough. There is no underline because Markdown has none. They change the selection, or the text typed next when nothing is selected, and light up for the styles in effect. Undo covers text but not formatting. Copy and paste use plain text.

The field shows styles, never markers. Notes are stored as Markdown: `**bold**`, `*italic*` and `~~strikethrough~~`. `src/richtext.rs` converts each line separately. It reads with the `markdown` crate, limited to these styles and escapes, and escapes literal markers when writing. Markers cannot express a few combinations, such as a style that ends at punctuation right before a letter. Saving then drops the style that does not fit, never any text. Older plain notes are read the same way, so paired asterisks or underscores in them become styles. Other Markdown, such as lists, stays visible as typed.

GPUI cannot make variable fonts bold. Notes therefore use the first common family installed with separate bold and italic files, such as Noto Sans. Without one, bold and italic are saved but look plain.

Each timer has its own draft. Drafts are saved automatically and survive completion, stop and restart. A completed focus session, countdown or stopwatch run stores a trimmed copy; a blank note is stored as none. Breaks hide the field and never store a note.

A line above the field shows that timer's latest completed session: its duration, start and finish times, and note on a single line. The date appears only when it finished on another day.

### History

Completed focus sessions, countdowns and stopwatch runs are grouped by the local date they finished, newest first, with separate Focus, Timer and Stopwatch totals. Each day expands to show durations, start and finish times, and notes. Breaks, paused time and abandoned sessions are excluded.

## Window and tray

- GPUI on Wayland knows the screens only after the event loop starts, and the exact scale only once a window is visible. The window opens at an estimated height. If the screen turns out to need another one, it is reopened at the right height, which is kept for the next time.
- Closing the window hides it to the tray, and timing continues. Show PomoSprig, or activating the tray icon, opens it again. Only the tray menu offers Quit.
- Without a tray, closing minimizes the window. If the tray disappears while the window is hidden, the window returns without requesting focus.
- GPUI 0.2 ends its event loop when the last window closes. `desktop/src/main.rs` therefore alternates between a GPUI application and a blocking tray loop. `Session` and `Model` outlive both. Each loop ticks every 100 ms.
- Quit saves drafts, retries a pending completion, and stops every timer, recording when their sessions ended. A running stopwatch is saved as completed. If any of that fails, the app stays open and shows the error.

## Debug and release builds

A debug build, such as `just run`, never touches real data. It keeps `config.yaml`, `history.sqlite3` and the lock file in the gitignored `.dev/` folder of the repository and ignores the XDG variables. Its window, tray item and application ID are named PomoSprig Dev. It can run beside a release build, and each has its own timers. The choice is made at compile time from `debug_assertions`, in `src/config.rs` for the names and `desktop/src/platform/mod.rs` for the folders. The paths in the following sections apply to Linux release builds. On Windows, the config is in `%APPDATA%\PomoSprig` and the database and lock file are in `%LOCALAPPDATA%\PomoSprig`.

## Platforms

The core has no OS-specific code. `desktop/src/platform/` has one backend per system, chosen at compile time. Plain functions are enough because a build never has more than one.

| | Linux | Windows | Other |
| --- | --- | --- | --- |
| Folders | XDG | AppData | Error in release builds |
| Sound | `paplay` | `PlaySound` | None |
| Tray | `ksni` over D-Bus | `tray-icon`, on a thread with its own message loop | None |

An Android app would need its own UI package on the core, because GPUI 0.2 has no Android backend. Its folders and sound would be passed to `Model::open`.

## Configuration

Presets, the active Pomodoro preset, sound and theme live in `config.yaml` under `$XDG_CONFIG_HOME/pomosprig`, or `~/.config/pomosprig` when that variable is unset, empty or relative. First launch installs [the default file](../src/default.yaml).

- Both preset lists must be nonempty. Names are trimmed and must be nonblank and unique within a list, ignoring case. Pomodoro durations are positive whole minutes.
- The whole file is validated before anything is applied. Type and theme errors include the path to the field.
- An invalid or unreadable file at startup shows a warning and uses temporary defaults. Changes made in the UI are then not written to disk until a reload succeeds.

### Saving

Only the speaker toggle and the active Pomodoro preset are written back. `Settings::save` replaces that one value in the YAML text, which preserves comments, order and formatting. It refuses to save if the file changed on disk since it was loaded. The write is atomic and follows symlinks.

### Reloading

Reload is available only when all timers are ready; the model enforces this too. It never writes to the file or changes drafts. A failure keeps the previous settings and shows the error.

- A changed Pomodoro preset applies at once when focus is ready. During a ready break, possible only after a run halts on a storage error, it waits for the next focus session, and the UI says so.
- A selected timer preset is refreshed by name. If it was removed, its time stays as a custom value. Typed input is preserved.
- New colors apply immediately and keep the current tab, input text and keyboard focus.

## Theme

`black` is the only base theme. The `theme` section and each color in it are optional, and omitted colors use the built-in value. Colors are quoted six-digit RGB strings. Unknown bases and keys are errors. See the [key table](../README.md#colors).

- `src/theme.rs` holds plain RGB values. `desktop/src/theme.rs` maps them to gpui-component. The palette is applied at startup, on reload, and whenever the window is reopened.
- Selected tabs, presets and the expanded history day use the primary fill.
- The focus ring is drawn outside each button, separated by a gap in the background color, because the default ring and primary colors have similar brightness.
- Selected input text uses the primary foreground. This and the styles in notes need the [gpui-component patch](../desktop/vendor/gpui-component/PATCH.md).
- Default enabled text meets a 4.5:1 contrast ratio, checked by a test.

## Storage

Sessions, pauses and drafts are in `history.sqlite3` under `$XDG_DATA_HOME/pomosprig`, or `~/.local/share/pomosprig`. A lock file beside it allows one running instance. The schema is in [001.sql](../migrations/001.sql).

| Table | Contents |
| --- | --- |
| `sessions` | One row per started focus session, break, countdown or stopwatch run, with its state: in progress, completed or abandoned |
| `session_pauses` | One row per confirmed pause, with its reason and start and end times. At most one is open per session |
| `drafts` | The current note for each timer, as Markdown |

- Timestamps are UTC seconds. Elapsed time uses a monotonic clock, so wall-clock changes do not affect a running timer.
- Start, pause, resume and stop write to the database before changing the timer, so a failed write leaves it unchanged.
- Completion advances the timer first and holds the result until it is saved. **Retry save** appears if the write fails, and no timer can start until it succeeds. Saving updates the existing row, so a retry cannot add a duplicate.
- For Pomodoro and Timer, Stop and Quit close an open pause, mark the session abandoned and record its end in `finished_utc`. After a crash, the next launch marks unfinished sessions abandoned and leaves an open pause without an end time.

## Sound

`src/audio.rs` synthesizes four cues. The platform backend plays them from a background thread.

| Event | Cue | Duration |
| --- | --- | --- |
| Focus, countdown or stopwatch starts | Click | 75 ms |
| Focus or countdown ends | Chime | 540 ms |
| Break starts | Drop | 135 ms |
| Break ends | Bell | 760 ms |

Cues also play while the window is hidden. Automatic starts play only the cue for the phase that ended. Pause, resume, stop and save retries are silent. A new cue replaces one still playing, and muting stops playback. Timers work normally without audio.

## Build and delivery

The UI-free core and the `desktop/` package have separate manifests and lockfiles, so the core can be tested without desktop dependencies. Local work and CI share the `justfile`.

The [workflow](../.github/workflows/appimage.yml) runs the checks on Linux and Windows for pushes to `main`, pull requests, and manual runs. Version tags also package an x86-64 AppImage and a portable Windows exe and publish both in a GitHub release. There is no installer. The exe links the C runtime statically, so it needs no other files.

## Verification

`just check` runs formatting, Clippy and all tests. Tests use temporary files and injected time.

| Location | Coverage |
| --- | --- |
| `src/timer.rs` | Cycles with zero, one and three short breaks, late ticks, pause and reset |
| `src/config.rs` | Validation, preserved edits, symlinks, inaccessible files, theme values and contrast |
| `src/richtext.rs` | Markdown round trips, literal and older text, style changes, edits |
| `src/audio.rs` | Cue selection and generated samples |
| `tests/cycle.rs` | One running timer, pauses, breaks, reload rules, failed writes and retries, sound cues, stopwatch saves |
| `tests/history.rs` | Daily totals across local midnight |
| `desktop/src/note.rs` | Formatting shortcuts, saved and restored styles |
| `desktop/src/platform/` | Debug and release paths, tray icon pixels, WAV header |
| `desktop/src/main.rs` | Hidden completion, restoring from the tray, tray loss |

Check these by hand before a release:

- Hover, disabled and keyboard focus states on every tab, including with custom colors.
- Hide, restore and Quit, both with and without a tray.
- All four cues, including while hidden and muted.
- The downloaded AppImage and exe: each opens, and history and settings survive a relaunch.
