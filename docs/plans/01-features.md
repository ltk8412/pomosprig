# PomoSprig · Initial features

The [project brief](../../PROJECT.md) sets the scope. The details below describe the first Linux release. See the [implementation plan](02-implementation.md) for sequencing and tests.

## 1. Run a focus cycle

Show the current phase, remaining minutes and seconds, and progress toward the next long break. Start each phase manually. Pause freezes the countdown, resume continues it, and reset restores the current phase to its full duration.

| Default setting | Value |
| --- | --- |
| Focus | 25 minutes |
| Short break | 5 minutes |
| Long break | 15 minutes |
| Short breaks before a long break | 3 |

**Acceptance**

- A new installation opens ready for a 25-minute focus session.
- The first three completed focus sessions each lead to a short break. The fourth leads to a long break. Finishing that break starts a fresh cycle at the ready screen.
- Resetting a phase leaves the cycle count unchanged. Paused time never reduces the remaining duration.
- A delayed screen update that crosses zero completes the phase once. The next phase waits for Start.

## 2. Save a rhythm as a profile

Create, edit, and select named profiles. Each stores the three durations in whole minutes and the number of short breaks before a long break.

**Acceptance**

- First launch supplies a Default profile. Saved profiles and the active selection survive a restart.
- Reject blank or duplicate names, nonpositive durations, and negative break counts. Show the error by the field and preserve the last saved values.
- Allow profile changes while ready for focus. Applying a different rhythm starts a new cycle. A count of zero gives a long break after every focus session.

## 3. Add an optional session note

Provide a plain text field during focus, including while paused. Save the note with the completed session.

**Acceptance**

- Leaving the field empty or entering only whitespace saves a session without a note.
- Completing a session with a note makes it readable in that day's history after reopening the app.
- The note stays in the textbox across resets, completed sessions, and restarts until edited or cleared. Earlier history keeps its saved notes. Breaks hide the textbox.

## 4. Review daily focus time

Show local calendar days newest first, with total focus time per day. Expand a day to see individual sessions, durations, and notes. Show an empty state before the first completion.

**Acceptance**

- Two completed 25-minute sessions and a five-minute break show 50 minutes of focus. Pauses, resets, and abandoned sessions contribute nothing.
- Assign each session to the local date it finished. A 25-minute session ending at 00:10 contributes all 25 minutes to the new day.
- Changing a profile leaves past durations intact. Restarting preserves totals and notes.
- A failed save offers a retry. Retrying records the completion exactly once.

## 5. Keep the timer out of the way

Launch directly into a small, resizable timer window. Keep the phase, countdown, cycle progress, and primary controls visible. Give Start and Reset equal shares of the full row. Keep the note field visible throughout focus. Reveal profiles and history on demand.

**Acceptance**

- Target 320 × 240 logical pixels on first launch. At normal and high display scaling, the timer controls fit without scrolling or clipping. Allow more space if text scaling requires it.
- Use normal window stacking. Phase changes never raise the window, steal focus, or reopen a hidden window.
- With a usable tray, the window close button and Alt+F4 hide the window. Running timers continue, paused timers stay paused, and draft notes survive.
- **Show PomoSprig** in the tray restores one window with the current state. A focus session that finishes while hidden is saved once. The next phase waits for Start.
- **Quit** in the tray menu alone exits the process and removes the icon. An unfinished session contributes no time. Relaunch opens a fresh focus cycle with the saved profile and history.
- If the tray is unavailable, Close minimizes the window. If the tray disappears while hidden, make the window accessible again without taking keyboard focus.

## 6. Hear phase changes

Use the [four synthesized timer sounds](03-audio.md) to signal the start and end of focus and break periods.

**Acceptance**

- Starting focus, completing focus, starting a break, and completing a break each play one distinct cue. Both break lengths use the same sounds.
- A hidden timer still plays cues. Pause, resume, reset, and waiting for the next phase stay silent.
- Muting with the speaker button silences all cues across restarts. Without audio output the timer and session history still work.

## 7. Download a Linux AppImage

Provide a GitHub Actions workflow that builds a Linux x86-64 AppImage on a version tag or manual run.

**Acceptance**

- A successful run publishes a downloadable workflow artifact named with the app, version, and architecture.
- On a supported Linux desktop, the downloaded AppImage opens after making it executable. A saved profile and a completed session remain available after choosing Quit and relaunching it.
