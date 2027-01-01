# PomoSprig

A Pomodoro timer in Rust / GPUI.

Features:

- Start in a small, unobtrusive timer window.
- Close to the system tray to keep timing. Quit only from the tray menu.
- Pomodoro timer (long break / short break). Standard default.
- Profile to save settings:
  - Long break / short break time, session time in minutes.
  - Session and break setup (how many short break before long break)
- Optional session note.
- Short, optional sounds for the start and end of focus sessions and breaks.
- Track sessions with local sqlite. and UI for viewing saved data in total time. Group by day.
- Github Action for AppImage build on linux.

Use `just` for development and build commands. Establish coding convention and directory structure for the project.
