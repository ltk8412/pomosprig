<h1 align="center">
  <img src="packaging/linux/pomosprig.svg" alt="" width="112"><br>
  PomoSprig
</h1>

A compact Pomodoro timer, countdown and stopwatch for Linux and Windows that keeps a history of your work. Everything stays on your computer. The default rhythm is 25 minutes of focus, a 5-minute short break, and a 15-minute long break after the fourth focus session.

<p align="center">
  <img src="docs/images/pomodoro.png" alt="Pomodoro tab with a running focus session and a formatted note" width="31%">
  <img src="docs/images/timer.png" alt="Timer tab with presets and a countdown ready to start" width="31%">
  <img src="docs/images/history.png" alt="History tab with daily totals and the sessions of one day" width="31%">
</p>

## Install

PomoSprig is a single file for x86-64 Linux or Windows, so there is nothing to install.

### Linux

The AppImage needs a graphical session with working graphics drivers. Sound needs `paplay` (Ubuntu package `pulseaudio-utils`) and a PulseAudio-compatible server.

1. Download `PomoSprig-<version>-x86_64.AppImage` from the [latest release](https://github.com/ltk8412/pomosprig/releases/latest).
2. Make it executable: `chmod +x PomoSprig-*.AppImage`
3. Open the AppImage.

### Windows

1. Download `PomoSprig-<version>-x86_64.exe` from the [latest release](https://github.com/ltk8412/pomosprig/releases/latest).
2. Open it from any folder. The exe is not signed, so Windows may ask you to confirm the first time.

To remove PomoSprig, delete the exe and the [settings and data folders](#settings).

## Use the timers

Only one timer runs at a time.

- **Pomodoro:** choose a preset and press Start once. Focus sessions and breaks follow each other, and the cycle repeats after the long break. Stop ends the run and returns to the first focus session.
- **Timer:** click a preset, or click the minutes or seconds and type a number, then press Start. Stop returns to the initial time.
- **Stopwatch:** press Start to count up from zero. Stop saves the time to History. It cannot be paused, and runs under one second are discarded.

**Pause** asks for a reason, and the clock keeps running until you confirm it. You can then run another timer or resume the paused one.

**Closing the window** keeps the timer running in the system tray. Choose **Show PomoSprig** in the tray menu to return or **Quit** to exit. Without a system tray, the close button minimizes the window.

### Notes

Write a session note in the field below the timer. Use the buttons above it, or Ctrl+B and Ctrl+I, for bold, italic and strikethrough. Each timer keeps its own note, which is saved as you type and stays until you change it.

### History

**History** lists completed focus sessions, countdowns and stopwatch runs by day, with daily totals. Click a day to see times and notes. Paused time is not counted. Pomodoro sessions and countdowns that you stop early are left out. The latest completed session is also shown above the note field.

## Settings

Settings are in `~/.config/pomosprig/config.yaml` on Linux and `%APPDATA%\PomoSprig\config.yaml` on Windows. The file is created on first launch. Edit the file, then click the reload arrow at the bottom right. Reloading works only while all timers are ready. If the file has a mistake, the app shows it and keeps the previous settings.

```yaml
sound: true
active_pomodoro_preset: Default
pomodoro_presets:
  - name: Default
    focus_minutes: 25
    short_break_minutes: 5
    long_break_minutes: 15
    short_breaks_before_long: 3
timer_presets:
  - name: Tea
    time: "03:30"
```

`short_breaks_before_long` sets how many short breaks come before a long one. Presets appear in file order. The app saves the selected Pomodoro preset and the speaker button to the same file and keeps your comments.

### Colors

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

## Your data

Sessions, pauses and notes are in `~/.local/share/pomosprig/history.sqlite3`. To back them up, quit PomoSprig and copy the file. Notes are stored as Markdown.

If you set `XDG_CONFIG_HOME` or `XDG_DATA_HOME`, PomoSprig uses a `pomosprig` folder there instead. On Windows, history is in `%LOCALAPPDATA%\PomoSprig`.

## Development

See the [development guide](docs/development.md) to build PomoSprig from source and the [design](docs/design.md) for how it works.

## Asset credits

- [Tabler Icons](https://tabler.io/icons) by Paweł Kuna, © 2020–2026, provided under the [MIT license](desktop/assets/icons/LICENSE). The app embeds the outline SVGs for [Play](https://tabler.io/icons/icon/player-play), [Pause](https://tabler.io/icons/icon/player-pause), [Stop](https://tabler.io/icons/icon/player-stop), [Reload](https://tabler.io/icons/icon/rotate-clockwise), [Timer](https://tabler.io/icons/icon/clock), [Stopwatch](https://tabler.io/icons/icon/stopwatch), [History](https://tabler.io/icons/icon/history), [Sound on](https://tabler.io/icons/icon/volume), [Sound off](https://tabler.io/icons/icon/volume-off), [Bold](https://tabler.io/icons/icon/bold), [Italic](https://tabler.io/icons/icon/italic), and [Strikethrough](https://tabler.io/icons/icon/strikethrough).
- PomoSprig’s [Pomodoro tab icon](desktop/assets/icons/tomato.svg), [application and tray icon](packaging/linux/pomosprig.svg) and [synthesized timer cues](src/audio.rs) were created for this project. The audio uses no third-party recordings.
