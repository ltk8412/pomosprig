# PomoSprig · Implementation plan

**Status** Implementation in progress. The Rust core and GPUI desktop executable have separate manifests to support offline core tests. See the [README](../../README.md) for current commands and verification status. The milestones below preserve the approved plan.

## 1. Set up just and prove the Linux desktop build

Use a root `justfile` as the command interface for developers and GitHub Actions. Add the Cargo recipes with the package and the packaging recipe with the first AppImage. Document Rust, `just`, and Linux prerequisites in the README.

| Command | Planned behavior |
| --- | --- |
| `just` | List available recipes |
| `just setup` | Check prerequisites and fetch locked dependencies |
| `just run` | Launch the development build |
| `just fmt` | Apply rustfmt |
| `just fmt-check` | Run `cargo fmt --all -- --check` |
| `just lint` | Run `cargo clippy --locked --all-targets --all-features -- -D warnings` |
| `just test` | Run `cargo test --locked --all-features` |
| `just check` | Run `fmt-check`, `lint`, and `test` without modifying sources |
| `just build` | Run `cargo build --locked --release` |
| `just appimage` | Run `build` and package the release binary |

- Create one Cargo package named `pomosprig`. Keep startup in `src/main.rs` and shared modules in `src/lib.rs`. Commit the lockfile.
- Open a resizable GPUI window titled PomoSprig at 320 × 240 logical pixels. Check scaled text and keep secondary views collapsed on launch. Record the tested Rust toolchain, GPUI revision, Linux build dependencies, and launch commands in the README.
- Build a release binary and test a minimal AppImage on a clean graphical Linux environment. Document the tested distribution and any host graphics dependencies before promising support.

**Done when** on a fresh checkout with prerequisites installed, `just setup`, `just check`, and `just appimage` succeed. Both `just run` and the AppImage open the compact window.

## 2. Implement the clock and cycle

- Define validated settings and defaults in `src/profile.rs`. Convert minutes to durations with checked arithmetic.
- Model focus, short break, and long break separately from ready, running, and paused states in `src/timer.rs`. Accept elapsed time as input and emit one completion event per finished phase.
- In `src/ui/timer.rs`, wire controls and render the countdown. Measure elapsed time with a monotonic clock. Keep the timer, draft note, and monotonic deadline in `src/app.rs`. Schedule completion independently of window redraws. Cancel stale callbacks on pause or reset.

### Window and tray lifecycle

- Prototype tray registration and host availability in `src/tray.rs`. Route Show and Quit to the GPUI application thread. Keep the app alive while hidden and reuse the same timer when restoring the window.
- Handle window Close separately from Quit. Hide only when the tray can restore the window. Otherwise minimize the window. Only the tray menu can request Quit. Watch for tray loss and restore access if hidden.
- On Quit, cancel scheduling, finish pending writes, unregister the tray icon, and exit. If a completed session fails to save, surface the retry action before discarding data.

**Done when** deterministic tests cover the default cycle, zero and one short break, pause, resume, reset, late ticks, and repeated ticks after completion. Exercise Close, Show, and Quit with a running and paused timer. Verify the fallback both without a tray at launch and after losing the tray while hidden.

## 3. Persist settings and sessions

After step 2, establish the shared SQLite layer before building either data view.

- In `src/storage.rs`, open a database under the user's application data directory. Apply versioned migrations from `migrations/` transactionally. Run database work off the UI thread.
- Store named profiles with unique names and validated settings. Persist the selected profile ID. Seed Default only on initial setup.
- Store each completed focus or break phase with a stable unique ID, phase type, UTC start and finish timestamps, and active seconds. Notes apply only to focus sessions. Index phase and finish time. Derive the local date from the finish timestamp when grouping focus totals.
- Capture the completion record once. Retain it on write failure and reuse its ID on retry. Refresh history after a successful write.

**Done when** isolated database tests cover first launch, repeated migration checks, profile selection after reopening, duplicate retries, nullable notes, and totals on both sides of midnight.

## 4. Connect the three views

The profile editor and history view can proceed independently once step 3 defines their data access methods.

- In `src/ui/profiles.rs`, add creation, editing, selection, and field errors. Apply validated changes to the timer after saving. Test that edits cannot interrupt an active phase.
- In `src/ui/timer.rs`, capture the optional note on focus completion, retain drafts on reset, and expose save failures with a retry action.
- In `src/ui/history.rs`, show daily totals, expandable session details, and empty and error states. Keep saved notes visible even after switching profiles.

**Done when** an integration test completes two focus sessions with a break between them, reopens the database, and verifies one note and the correct total. Complete one session while hidden, restore the window, and verify the saved note and total. Manually repeat the flow in GPUI and verify that retrying a failed save creates one entry.

## 5. Add timer sounds

Follow the [audio plan](03-audio.md). Synthesize four cues in Rust, play them through `paplay` on a background worker, and persist the speaker button’s mute setting in SQLite.

**Done when** deterministic event tests pass without audio hardware and the listening check confirms distinct cues with the window hidden.

## 6. Automate delivery

- Keep the desktop entry, icon, and AppImage packaging script under `packaging/linux/`. Reuse the packaging steps validated in step 1.
- Add `.github/workflows/appimage.yml` for version tags and manual dispatch. Install the documented prerequisites and run `just setup`, `just check`, then `just appimage`. Package the binary and upload the versioned x86-64 AppImage as a workflow artifact.
- Document download and launch instructions. Download the actual artifact on the supported desktop and verify the compact layout, tray restore, audible and muted background completion, full Quit, and persistence after relaunch. Repeat on a desktop without a tray.

**Done when** a manual workflow run produces a working artifact and the [initial acceptance criteria](01-features.md) pass against that build.
