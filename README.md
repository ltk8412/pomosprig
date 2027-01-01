# PomoSprig

A compact Pomodoro timer for Linux built with Rust, GPUI, and SQLite. The default rhythm is 25 minutes of focus, a 5-minute short break, and a 15-minute long break after the fourth focus session.

## Run from source

Install stable Rust with rustfmt and Clippy, `just`, and the Linux build dependencies listed in the [Ubuntu workflow](.github/workflows/appimage.yml). Use a graphical Linux session with working graphics drivers. For sound, install `paplay` (Ubuntu package `pulseaudio-utils`) and use a PulseAudio-compatible server.

```sh
just setup
just run
```

The [core](Cargo.toml) and [desktop](desktop/Cargo.toml) have separate manifests. Setup uses both lockfiles. The desktop pins GPUI 0.2.2 and gpui-component 0.5.1. Keep [the desktop lockfile](desktop/Cargo.lock) and [the xattr compatibility patch](desktop/vendor/xattr/PATCH.md) together when updating dependencies.

| Command | Purpose |
| --- | --- |
| `just` | List commands |
| `just fmt` | Format both packages |
| `just core-check` | Check formatting, lint the core, and run the core tests |
| `just check` | Include desktop linting and tray lifecycle tests |
| `just build` | Build `desktop/target/release/pomosprig` after setup |
| `just appimage` | Build a Linux x86-64 AppImage in `target/` |

**Verification status** The Linux release build passed the automated checks with Rust 1.100.1. AppImage extraction and contents were verified. Window behavior and audio playback still need verification in a graphical session.

## Using the timer

- Start each phase manually. Pause keeps your remaining time. Reset restores the current phase duration and keeps the draft note.
- Open Profiles before starting focus to create or switch rhythms. The short break count controls how many short breaks precede a long one.
- Type in the Session note box during focus. PomoSprig automatically saves the textbox contents in SQLite and restores them after a restart, even if you quit before finishing a session. Each completed focus session keeps its own copy. Edit or clear the box to change the note for future sessions. History groups completed sessions by local completion date. Select a day to see durations and notes.
- Close to the system tray on desktops with a StatusNotifier watcher. Choose Show PomoSprig to return. Only the tray menu offers Quit. Without tray support, the close button minimizes the window instead.
- The speaker button controls four synthesized cues. Missing audio output leaves the timer usable.

The database lives in `$XDG_DATA_HOME/pomosprig/history.sqlite3`, defaulting to `~/.local/share/pomosprig/history.sqlite3`. Notes are stored as plain text.

Each completed phase gets a row in `sessions`. The `phase` column distinguishes `focus`, `short_break`, and `long_break`. The `started_utc` and `finished_utc` fields use Unix timestamps in seconds. Pauses count toward the time between these timestamps but are excluded from the active duration in `seconds`. History groups focus time by the finish date in the current local time zone. Older records retain their finish times and have a null start time.

## AppImage

Run `just appimage` on x86-64 Linux. Packaging uses `linuxdeploy` from your PATH when available. Otherwise the script downloads [linuxdeploy 1-alpha-20251107-1](https://github.com/linuxdeploy/linuxdeploy/releases/tag/1-alpha-20251107-1) with `curl`, verifies its SHA-256 checksum, and caches the tool in `target/tools/`. The first download requires GitHub access. To supply a local AppImage runtime, set [LDAI_RUNTIME_FILE](https://github.com/linuxdeploy/linuxdeploy-plugin-appimage). Running PomoSprig with `just run` or compiling it with `just build` requires no packaging tools.

The [Linux workflow](.github/workflows/appimage.yml) checks and builds the desktop on pushes and pull requests. Version tags starting with `v` and manual runs also package the app. Download and extract the workflow artifact, make the AppImage executable with `chmod +x PomoSprig-*.AppImage`, then launch it. Audio uses the host's `paplay`.

See the [project brief](PROJECT.md), [acceptance criteria](docs/plans/01-features.md), [implementation plan](docs/plans/02-implementation.md), and [audio plan](docs/plans/03-audio.md).

## Asset credits

- [Tabler Icons](https://tabler.io/icons) by Paweł Kuna, © 2020–2026, provided under the [MIT license](desktop/assets/icons/LICENSE). The app embeds the outline SVGs for [Play](https://tabler.io/icons/icon/player-play), [Pause](https://tabler.io/icons/icon/player-pause), [Reset](https://tabler.io/icons/icon/rotate-clockwise), [Timer](https://tabler.io/icons/icon/clock), [Profiles](https://tabler.io/icons/icon/user), [History](https://tabler.io/icons/icon/history), [Sound on](https://tabler.io/icons/icon/volume), and [Sound off](https://tabler.io/icons/icon/volume-off).
- The system tray uses the host desktop’s `alarm-symbolic` icon. Its appearance and license depend on the installed icon theme.
- PomoSprig’s [application icon](packaging/linux/pomosprig.svg) and [synthesized timer cues](src/audio.rs) were created for this project. The audio uses no third-party recordings.
