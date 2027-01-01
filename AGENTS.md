# PomoSprig

[PROJECT.md](PROJECT.md) defines the scope of this Rust and GPUI Pomodoro timer. See [initial features](docs/plans/01-features.md) and the [implementation plan](docs/plans/02-implementation.md) for proposed behavior and delivery order.

- Launch in a compact window. Keep the timer running when closed to the tray and offer Quit only in the tray menu.
- Alternate focus sessions with short and long breaks. Start with standard Pomodoro defaults.
- Save profiles with focus, short break, and long break durations in minutes and the number of short breaks before a long break.
- Store sessions and optional notes locally in SQLite. Show total focus time grouped by day in the UI.
- Build a Linux AppImage with GitHub Actions.

## Working agreements

Before implementing a feature, confirm requirements and acceptance criteria, inspect the relevant code with CocoIndex, and get approval for the plan. Refresh the index at session start and after significant changes. Delegate only with user authorization.

## Layout

Create modules as needed. Keep application startup in `desktop/src/main.rs` and expose shared logic through `src/lib.rs`.

| Path | Responsibility |
| --- | --- |
| `justfile` | Shared development, verification, and packaging commands |
| `src/app.rs` | Application lifetime, timer scheduling, and window visibility |
| `src/audio.rs` | Optional [timer sounds](docs/plans/03-audio.md) and playback |
| `src/tray.rs` | Linux system tray integration |
| `src/timer.rs` | Focus and break transitions, elapsed time, and cycle counts |
| `src/profile.rs` | Defaults, settings validation, and profile types |
| `src/storage.rs` | SQLite access and daily totals |
| `desktop/src/ui.rs` | GPUI timer controls, session notes, profile editing, and history views |
| `migrations/` | Versioned SQLite schema changes |
| `tests/` | Integration tests |
| `.github/workflows/` | Linux AppImage build |

## Rust conventions

- Use rustfmt, `snake_case` for functions and modules, `UpperCamelCase` for types, and `SCREAMING_SNAKE_CASE` for constants.
- Convert profile minutes to `Duration` at the settings boundary. Keep timer transitions independent of UI callbacks and database access.
- Pass elapsed time into timer logic so tests can advance a cycle without sleeping.
- Return `Result` for fallible operations and surface actionable errors in the UI.
- Place unit tests beside the code. Cover the transition to a long break, profile round trips, and daily totals across midnight. Use isolated test databases.

## Verification

Use `just` to list recipes and `just check` for formatting, linting, and tests. Run `just core-check` when desktop dependencies are unavailable. Keep local and CI commands in the same `justfile`. Use shared runner results when available and run uncovered checks locally.
