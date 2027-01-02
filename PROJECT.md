# PomoSprig

A Linux and Windows Pomodoro timer, countdown and stopwatch built with Rust and GPUI.

- Alternate focus with short and long breaks using named Pomodoro presets.
- Run one timer at a time. The Timer tab supports saved countdown presets and an editable minutes:seconds duration. The Stopwatch tab counts up and saves its time when stopped.
- Confirm a reason before pausing. Keep a separate note draft for each timer, with basic formatting stored as Markdown.
- Configure presets and sound in the system's configuration directory. Reload settings while all timers are ready.
- Store sessions, pause intervals and drafts locally in SQLite. Show completed focus, countdown and stopwatch totals by local day.
- Close to the system tray and keep timing. Quit from the tray menu.
- Build the Linux AppImage and a portable Windows exe, without an installer, with GitHub Actions. Use the shared justfile for development, tests, and builds.

See [configuration and controls](README.md#use-the-timers), the [design](docs/design.md) and the [development guide](docs/development.md).
