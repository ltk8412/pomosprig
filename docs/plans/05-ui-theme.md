# Configurable UI colors and a default black theme

Build on [the YAML configuration and countdown plan](04-config-and-countdown.md). First launch uses a pure black window background with light text across Pomodoro, Timer, and History. Users can override individual colors in the same `pomosprig/config.yaml` file and apply them with **Reload config** when both timers are ready.

## Configuration

Ship one built-in theme named `black`. An absent `theme` section selects its full palette. The embedded default config includes `theme: { base: black }`. For example, a user who wants amber primary buttons and a gold keyboard focus outline can add these overrides:

```yaml
theme:
  base: black
  colors:
    primary_background: "#FFD166"
    primary_text: "#121212"
    focus_ring: "#FFE6A6"
```

Accept quoted six-digit RGB hex strings, case-insensitively. Each omitted color inherits its built-in value. Validate the whole configuration before applying it. Report an unknown base, unknown color key, or invalid value with the path to the field. Follow plan 04 for startup fallback, reload errors, and preserving user edits when saving other settings.

| Config key            | Black default | Used for                                    |
| --------------------- | ------------- | ------------------------------------------- |
| `background`          | `#000000`     | Window and page background                  |
| `surface`             | `#181818`     | Input fields, history details, tooltips     |
| `text`                | `#F5F5F5`     | Headings, timer digits, body and input text |
| `muted_text`          | `#B8B8B8`     | Secondary labels and placeholders           |
| `border`              | `#808080`     | Input outlines and dividers                 |
| `control_background`  | `#282828`     | Inactive tabs, presets, secondary buttons   |
| `control_text`        | `#F5F5F5`     | Secondary button labels and icons           |
| `control_hover`       | `#404040`     | Hovered secondary buttons                   |
| `primary_background`  | `#91E6B5`     | Primary action, selected tab and preset     |
| `primary_text`        | `#102219`     | Text and icons on primary backgrounds       |
| `primary_hover`       | `#ABF2C9`     | Hovered primary buttons                     |
| `disabled_background` | `#202020`     | Disabled actions                            |
| `disabled_text`       | `#999999`     | Disabled labels and icons                   |
| `focus_ring`          | `#99CFFF`     | Keyboard focus indicator                    |
| `error_text`          | `#FF9999`     | Validation and storage errors               |

## Implementation sequence

1. Extend the config loader from plan 04 with a typed palette. Resolve overrides once per load and keep RGB parsing independent of GPUI. Document the keys and example in the README.
2. In `desktop/src/ui.rs`, replace the literal colors in the button helper, page layout, secondary text, and error messages. Use the same foreground for each SVG and its label. Replace whole-button hover opacity with the corresponding hover background. Keep a visible outline for keyboard focus and distinguish the selected tab.
3. In `desktop/src/main.rs`, apply the resolved palette to GPUI components after initialization and before creating the root view, including when reopening from the tray. Map input text, caret, selection, placeholder, focus border, and tooltip colors to the palette. Use the primary foreground/background pair for selected text.
4. On a successful idle reload, apply all new colors to the component theme and redraw the current view together. Preserve the current tab, input contents, drafts, and keyboard focus. If validation fails, keep the last working palette and display the field error using that palette.

## Acceptance checks

- Load a config without a theme, the embedded example, and a config with one override. Verify a black default background, exact override values, and inheritance for every omitted key.
- Reject malformed hex, an unknown color, and an unknown base. Confirm a failed reload preserves the displayed theme. Verify saving the sound setting preserves theme overrides and comments.
- In a graphical session, inspect all three tabs, notes, countdown input, history details, tooltips, and errors. Check hover, selected, disabled, and keyboard-focus states. Verify the default text pairs meet a 4.5:1 contrast target for normal enabled text.
- Change the accent and focus colors, reload while both timers are ready, then hide and restore the window. Verify controls and GPUI inputs retain the new palette. Repeat after restart. Verify reload stays disabled while either timer is running or paused.
- Run `just check` for core configuration tests and desktop integration checks.
