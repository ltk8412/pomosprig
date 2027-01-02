# PomoSprig

[PROJECT.md](PROJECT.md) defines the scope of this Rust and GPUI Pomodoro timer. See the [design](docs/design.md) for current behavior and the reasons behind it, and the [README](README.md) for user-facing behavior and the theme key table. The README is for users only. Put build, test and packaging details in the [development guide](docs/development.md).

- Launch in a narrow window at 80% of the screen height. Keep the timer running when closed to the tray and offer Quit only in the tray menu.
- Alternate focus sessions with short and long breaks. Start with standard Pomodoro defaults.
- Run a separate countdown timer and a stopwatch. Allow only one timer to run at a time and require a reason to pause. The stopwatch has no pause.
- Read presets, sound, and theme colors from a YAML file. Preserve the user's formatting and comments when saving.
- Store sessions, pauses, and optional notes locally in SQLite. Show focus, countdown and stopwatch totals grouped by day in the UI.
- Build a Linux AppImage and a portable Windows exe with GitHub Actions. Do not add an installer.

## Working agreements

Before implementing a feature, confirm requirements and acceptance criteria, inspect the relevant code with CocoIndex, and get approval for the plan. Refresh the index with `ccc index` at session start and after significant changes, and search it with `ccc search <query>`. Delegate only with user authorization.

## Layout

Create modules as needed. Keep application startup in `desktop/src/main.rs` and expose shared logic through `src/lib.rs`.

## Two packages, no workspace

The root crate `pomosprig` is the UI-free core. `desktop/` is a separate package (binary `pomosprig`) that depends on it by path, with its own `Cargo.lock` and `target/`. A bare `cargo` command at the root covers only the core. Dependency changes to the core usually require updating both lockfiles, because every recipe uses `--locked`.

`desktop/vendor/` contains patched copies of `gpui-component` and `xattr`, wired through `[patch.crates-io]`. Each `PATCH.md` explains the local change. Keep GPUI types and OS-specific code out of the core: `src/theme.rs` has plain RGB colors and `desktop/src/theme.rs` maps them onto gpui-component's theme.

## Architecture

**`Model` (`src/app.rs`) is the hub.** It owns settings, all timers, the SQLite store, note drafts, and an audio callback. The UI and tray code call its methods and read its state. Per-mode data is stored in arrays indexed by `Mode as usize`.

- Time is always passed in as `now: Instant` (elapsed time) and `wall: i64` (UTC seconds for storage). Tests drive whole cycles this way, using `Model::new` with a temporary store, a temporary config, and a closure that records cues. `Model::open` is the production constructor with a single-instance lock. Release builds use the folders from the platform backend. Debug builds use the gitignored `.dev/` folder in the repository and the name PomoSprig Dev, both defined in `src/config.rs`.
- Only one timer may run, but Pomodoro and the countdown can be paused meanwhile. Config reload requires all to be `Ready`.
- `start`, `pause`, and `reset` write to the database before changing in-memory state, so a storage failure leaves the timer unchanged.
- The UI and Quit call `stop`. For the stopwatch it saves a completed session, then resets it. For the others it calls `reset`, which abandons the session.
- Completion works the other way round: the timer advances first and the result is held in `pending` until `retry` saves it. New starts are refused while a save is pending. Once a Pomodoro phase is saved, `tick` starts the next one without a start cue.
- Profile changes apply only while the timer is `editable()`. `apply_profile` is called again after resets and phase changes to pick up deferred ones.

**Platform code lives in `desktop/src/platform/`.** `mod.rs` picks one backend per target, and each provides `dirs`, `audio` and `start_tray`. `Model::open` receives the folders and the audio callback. The other modules, including the core, do not check the target OS. `fallback.rs` has no sound or tray.

**The process outlives the window.** GPUI 0.2 ends its event loop when the last window closes, so `main` in `desktop/src/main.rs` alternates between `show` (a new GPUI `Application` and `View`) and `wait_in_tray` (a blocking loop that keeps ticking the model). Anything that must survive closing to the tray belongs in `Session` or `Model`, not in `View`. Both loops tick every 100 ms through `Model::maintain`, which also flushes dirty drafts. Without a tray watcher, closing minimizes the window instead.

**`Session.model` is a `RefCell`.** In `ui.rs`, drop the borrow before updating an input entity whose change subscription borrows the model again (see `View::reload`).

**Config writes preserve the user's YAML.** `Settings::save` replaces only the source span of one top-level scalar, checks that the result parses to the expected config, and refuses to write if the file changed on disk. Do not serialize the whole config. An invalid file at startup yields temporary defaults that are never written back.

**Storage.** `Store::open` runs migrations based on `PRAGMA user_version` and rejects newer versions. It also marks leftover `in_progress` sessions as abandoned. A new migration needs a file in `migrations/` plus an update to the version checks there.

## Rust conventions

- Convert profile minutes to `Duration` at the settings boundary. Keep timer transitions independent of UI callbacks and database access.
- Pass elapsed time into timer logic so tests can advance a cycle without sleeping.
- Return `Result` for fallible operations and surface actionable errors in the UI.
- Place unit tests beside the code. Cover the transition to a long break, config edits that preserve the file, and daily totals across midnight. Use isolated test databases.

## Commands and verification

`just setup` fetches both lockfiles, `just run` launches the app, and `just fmt` formats. `just check` runs formatting, linting, and tests, as CI does. Run `just core-check` when desktop dependencies are unavailable. Keep local and CI commands in the same `justfile`. Use shared runner results when available and run uncovered checks locally.

Single tests have no recipe:

```sh
cargo test --locked --test cycle pause_intervals                        # integration test in tests/cycle.rs
cargo test --locked --lib timer::tests::cycles                          # core unit test
cargo test --manifest-path desktop/Cargo.toml --locked losing_tray      # desktop/tray test
```
