# PomoSprig

A compact Linux Pomodoro and countdown timer built with Rust and GPUI.

- Alternate focus with short and long breaks using named Pomodoro presets.
- Run one timer at a time. The Timer tab supports saved countdown presets and an editable minutes:seconds duration.
- Confirm a reason before pausing. Keep a separate note draft for each timer.
- Configure presets and sound in the XDG configuration directory. Reload settings while both timers are ready.
- Store sessions, pause intervals and drafts locally in SQLite. Show completed focus and countdown totals by local day.
- Close to the system tray and keep timing. Quit from the tray menu.
- Build the Linux AppImage with GitHub Actions. Use the shared justfile for development, tests, and builds.

See [configuration and controls](README.md#using-the-timers) and [plan 04](docs/plans/04-config-and-countdown.md).
