# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

@AGENTS.md

AGENTS.md holds the working agreements, layout table, and Rust conventions. This file adds what it leaves out. User-facing behavior and the theme key table are in [README.md](README.md).

## Commands

`just setup` fetches both lockfiles, `just run` launches the app, `just fmt` formats, and `just check` is what CI runs. Single tests have no recipe:

```sh
cargo test --locked --test cycle pause_intervals                        # integration test in tests/cycle.rs
cargo test --locked --lib timer::tests::cycles                          # core unit test
cargo test --manifest-path desktop/Cargo.toml --locked losing_tray      # desktop/tray test
```

CocoIndex is the `ccc` CLI: `ccc index` refreshes the index and `ccc search <query>` searches it.

## Two packages, no workspace

The root crate `pomosprig` is the UI-free core. `desktop/` is a separate package (binary `pomosprig`) that depends on it by path, with its own `Cargo.lock` and `target/`. A bare `cargo` command at the root covers only the core. Dependency changes to the core usually require updating both lockfiles, because every recipe uses `--locked`.

`desktop/vendor/` contains patched copies of `gpui-component` and `xattr`, wired through `[patch.crates-io]`. Each `PATCH.md` explains the local change. Keep GPUI types out of the core: `src/theme.rs` has plain RGB colors and `desktop/src/theme.rs` maps them onto gpui-component's theme.

## Architecture

**`Model` (`src/app.rs`) is the hub.** It owns settings, both timers, the SQLite store, note drafts, and an audio callback. The UI and tray code call its methods and read its state. Per-mode data is stored in two-element arrays indexed by `Mode as usize`.

- Time is always passed in as `now: Instant` (elapsed time) and `wall: i64` (UTC seconds for storage). Tests drive whole cycles this way, using `Model::new` with a temporary store, a temporary config, and a closure that records cues. `Model::open` is the production constructor with XDG paths and a single-instance lock.
- Only one timer may run, but the other can be paused. Config reload requires both to be `Ready`.
- `start`, `pause`, and `reset` write to the database before changing in-memory state, so a storage failure leaves the timer unchanged.
- Completion works the other way round: the timer advances first and the result is held in `pending` until `retry` saves it. New starts are refused while a save is pending. Once a Pomodoro phase is saved, `tick` starts the next one without a start cue.
- Profile changes apply only while the timer is `editable()`. `apply_profile` is called again after resets and phase changes to pick up deferred ones.

**The process outlives the window.** GPUI 0.2 ends its Linux event loop when the last window closes, so `main` in `desktop/src/main.rs` alternates between `show` (a new GPUI `Application` and `View`) and `wait_in_tray` (a blocking loop that keeps ticking the model). Anything that must survive closing to the tray belongs in `Session` or `Model`, not in `View`. Both loops tick every 100 ms through `Model::maintain`, which also flushes dirty drafts. Without a tray watcher, closing minimizes the window instead.

**`Session.model` is a `RefCell`.** In `ui.rs`, drop the borrow before updating an input entity whose change subscription borrows the model again (see `View::reload`).

**Config writes preserve the user's YAML.** `Settings::save` replaces only the source span of one top-level scalar, checks that the result parses to the expected config, and refuses to write if the file changed on disk. Do not serialize the whole config. An invalid file at startup yields temporary defaults that are never written back.

**Storage.** `Store::open` runs migrations based on `PRAGMA user_version` and rejects newer versions. It also marks leftover `in_progress` sessions as abandoned. A new migration needs a file in `migrations/` plus an update to the version checks there.
