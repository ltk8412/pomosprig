# PomoSprig

A compact Pomodoro timer for Linux built with Rust, GPUI, and SQLite. The default rhythm is 25 minutes of focus, a 5-minute short break, and a 15-minute long break after the fourth focus session.

## Run from source

Install stable Rust with rustfmt and Clippy, `just`, and the Linux build dependencies listed in the [Ubuntu workflow](.github/workflows/appimage.yml). Use a graphical Linux session with working graphics drivers. For sound, install `paplay` (Ubuntu package `pulseaudio-utils`) and use a PulseAudio-compatible server.

```sh
just setup
just run
```

The [core](Cargo.toml) and [desktop](desktop/Cargo.toml) have separate manifests. Setup uses both lockfiles. The desktop pins GPUI 0.2.2 and gpui-component 0.5.1. When updating the desktop lockfile, review the [xattr compatibility patch](desktop/vendor/xattr/PATCH.md) and the [input selection color patch](desktop/vendor/gpui-component/PATCH.md).

| Command | Purpose |
| --- | --- |
| `just` | List commands |
| `just fmt` | Format both packages |
| `just core-check` | Check formatting, lint the core, and run the core tests |
| `just check` | Include desktop linting and tray lifecycle tests |
| `just build` | Build `desktop/target/release/pomosprig` after setup |
| `just appimage` | Build a Linux x86-64 AppImage in `target/` |

**Verification status** The Linux release build passed the automated checks with Rust 1.100.1. AppImage extraction and contents were verified. A graphical desktop check exercised countdown start, pause, resume, and completion. Automated tests cover tray lifecycle and sound cue selection. Audible output depends on the host audio server.

## Using the timers

- On **Pomodoro**, select a rhythm before starting focus. Press Start once: focus sessions and breaks then follow each other, and the cycle repeats after the long break. Stop ends the run, records when it ended, and returns to the first focus session. The short break count sets how many short breaks precede a long one.
- On **Timer**, click a preset, or click the minutes or seconds and type a new number, then click Start. Stop ends the countdown, records when it ended, and returns to the initial duration. A fresh start plays a click and completion plays a chime when sound is enabled.
- On **Stopwatch**, click Start to count up from zero. Stop saves the elapsed time and note to History. It cannot be paused, and runs under one second are discarded.
- One timer can run at a time. Pause opens a reason form. The clock keeps counting until you confirm a nonblank reason. You can then run another timer or resume the paused one.
- Write a session note in the field below the timer. Use the buttons above it, or Ctrl+B and Ctrl+I, for bold, italic and strikethrough. Long notes scroll.
- Each timer keeps its own autosaved note draft. Completed focus sessions, countdowns and stopwatch runs keep a copy in **History**, grouped by local completion date with separate daily totals. The latest one is also shown above the note field.
- Closing the window keeps timing in the tray. Choose **Show PomoSprig** to return or **Quit** to exit. Without a tray watcher the close button minimizes the window.

### Settings and data

Debug builds, including `just run`, are named **PomoSprig Dev** and keep their config, database and lock file in the gitignored `.dev/` folder of the repository. They ignore the XDG variables and can run beside a release build. Delete the folder to start over. The paths below apply to release builds.

On first launch PomoSprig installs [the default YAML configuration](src/default.yaml) at `$XDG_CONFIG_HOME/pomosprig/config.yaml`, or `~/.config/pomosprig/config.yaml` when the variable is empty, relative, or unset. Edit `pomodoro_presets` and `timer_presets` in file order. Use the reload arrow beside the speaker icon at the bottom right when all timers are ready. A running or paused session disables reload. The active Pomodoro preset and speaker setting persist in the same file. Invalid edits show a diagnostic and preserve the last loaded settings.

Sessions, pause intervals and draft notes live in `$XDG_DATA_HOME/pomosprig/history.sqlite3`, normally `~/.local/share/pomosprig/history.sqlite3`. Notes are Markdown. Pause reasons are plain text. Each pause records its reason and UTC boundaries. Stop and Quit mark unfinished Pomodoro and Timer sessions abandoned and record their end time. They save a running stopwatch as completed. After an interrupted exit, an unknown pause end stays empty. History shows completed sessions and excludes paused time from duration totals.

### UI colors

The built-in `black` theme uses a black window, light text and mint accents. Edit the `theme` section in `config.yaml` to override individual colors. Use quoted six-digit RGB values, then click the reload arrow while all timers are ready.

```yaml
theme:
  base: black
  colors:
    primary_background: "#FFD166"
    primary_text: "#121212"
    focus_ring: "#FFE6A6"
```

| Config key | Black default | Used for |
| --- | --- | --- |
| `background` | `#000000` | Window and page background |
| `surface` | `#181818` | Input fields, history details, tooltips |
| `text` | `#F5F5F5` | Headings, timer digits, body and input text |
| `muted_text` | `#B8B8B8` | Secondary labels and placeholders |
| `border` | `#808080` | Input outlines and dividers |
| `control_background` | `#282828` | Inactive tabs, presets, secondary buttons |
| `control_text` | `#F5F5F5` | Secondary button labels and icons |
| `control_hover` | `#404040` | Hovered secondary buttons |
| `primary_background` | `#91E6B5` | Primary action, selected tab and preset |
| `primary_text` | `#102219` | Text and icons on primary backgrounds |
| `primary_hover` | `#ABF2C9` | Hovered primary buttons |
| `disabled_background` | `#202020` | Disabled actions |
| `disabled_text` | `#999999` | Disabled labels and icons |
| `focus_ring` | `#99CFFF` | Keyboard focus indicator |
| `error_text` | `#FF9999` | Validation and storage errors |

## AppImage

Run `just appimage` on x86-64 Linux. Packaging uses `linuxdeploy` from your PATH when available. Otherwise the script downloads [linuxdeploy 1-alpha-20251107-1](https://github.com/linuxdeploy/linuxdeploy/releases/tag/1-alpha-20251107-1) with `curl`, verifies its SHA-256 checksum, and caches the tool in `target/tools/`. The first download requires GitHub access. To supply a local AppImage runtime, set [LDAI_RUNTIME_FILE](https://github.com/linuxdeploy/linuxdeploy-plugin-appimage). Running PomoSprig with `just run` or compiling it with `just build` requires no packaging tools.

The [Linux workflow](.github/workflows/appimage.yml) runs the checks on pushes to `main`, pull requests, and manual runs. Only version tags starting with `v` also build the release and package the app. Download and extract the workflow artifact, make the AppImage executable with `chmod +x PomoSprig-*.AppImage`, then launch it. Audio uses the host's `paplay`.

See the [project brief](PROJECT.md) and the [design](docs/design.md).

## Asset credits

- [Tabler Icons](https://tabler.io/icons) by Paweł Kuna, © 2020–2026, provided under the [MIT license](desktop/assets/icons/LICENSE). The app embeds the outline SVGs for [Play](https://tabler.io/icons/icon/player-play), [Pause](https://tabler.io/icons/icon/player-pause), [Stop](https://tabler.io/icons/icon/player-stop), [Reload](https://tabler.io/icons/icon/rotate-clockwise), [Timer](https://tabler.io/icons/icon/clock), [Stopwatch](https://tabler.io/icons/icon/stopwatch), [History](https://tabler.io/icons/icon/history), [Sound on](https://tabler.io/icons/icon/volume), and [Sound off](https://tabler.io/icons/icon/volume-off).
- PomoSprig’s [Pomodoro tab icon](desktop/assets/icons/tomato.svg), [application and tray icon](packaging/linux/pomosprig.svg) and [synthesized timer cues](src/audio.rs) were created for this project. The audio uses no third-party recordings.
