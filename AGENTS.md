# PomoSprig

[PROJECT.md](PROJECT.md) defines the scope of this Rust and GPUI Pomodoro timer. See the [design](docs/design.md) for current behavior and the reasons behind it.

- Launch in a compact window. Keep the timer running when closed to the tray and offer Quit only in the tray menu.
- Alternate focus sessions with short and long breaks. Start with standard Pomodoro defaults.
- Run a separate countdown timer. Allow only one timer to run at a time and require a reason to pause.
- Read presets, sound, and theme colors from a YAML file. Preserve the user's formatting and comments when saving.
- Store sessions, pauses, and optional notes locally in SQLite. Show focus and countdown totals grouped by day in the UI.
- Build a Linux AppImage with GitHub Actions.

## Working agreements

Before implementing a feature, confirm requirements and acceptance criteria, inspect the relevant code with CocoIndex, and get approval for the plan. Refresh the index at session start and after significant changes. Delegate only with user authorization.

## Layout

Create modules as needed. Keep application startup in `desktop/src/main.rs` and expose shared logic through `src/lib.rs`.

| Path | Responsibility |
| --- | --- |
| `justfile` | Shared development, verification, and packaging commands |
| `src/app.rs` | Shared model: both timers, settings, drafts, and saving sessions |
| `src/config.rs` | YAML settings: loading, validation, and saving |
| `src/default.yaml` | Default configuration installed on first launch |
| `src/theme.rs` | Theme colors and their defaults, independent of GPUI |
| `src/audio.rs` | Optional [timer sounds](docs/design.md#sound) and playback |
| `src/tray.rs` | Linux system tray integration |
| `src/timer.rs` | Focus and break transitions, elapsed time, and cycle counts |
| `src/countdown.rs` | One-shot countdown timer |
| `src/profile.rs` | Pomodoro preset type and minute conversion |
| `src/storage.rs` | SQLite access and daily totals |
| `desktop/src/main.rs` | Startup, window lifetime, and the tray loop |
| `desktop/src/ui.rs` | GPUI timer controls, session notes, pause form, and history views |
| `desktop/src/theme.rs` | Maps theme colors to gpui-component |
| `desktop/src/icons.rs` | Embedded SVG icons |
| `desktop/vendor/` | Patched dependencies, each explained in its `PATCH.md` |
| `packaging/linux/` | AppImage script, desktop entry, and application icon |
| `migrations/` | Versioned SQLite schema changes |
| `tests/` | Integration tests |
| `.github/workflows/` | Linux AppImage build |

## Rust conventions

- Use rustfmt, `snake_case` for functions and modules, `UpperCamelCase` for types, and `SCREAMING_SNAKE_CASE` for constants.
- Convert profile minutes to `Duration` at the settings boundary. Keep timer transitions independent of UI callbacks and database access.
- Pass elapsed time into timer logic so tests can advance a cycle without sleeping.
- Return `Result` for fallible operations and surface actionable errors in the UI.
- Place unit tests beside the code. Cover the transition to a long break, config edits that preserve the file, and daily totals across midnight. Use isolated test databases.

## Verification

Use `just` to list recipes and `just check` for formatting, linting, and tests. Run `just core-check` when desktop dependencies are unavailable. Keep local and CI commands in the same `justfile`. Use shared runner results when available and run uncovered checks locally.
