# PomoSprig · Timer sounds

PomoSprig synthesizes four short cues in [src/audio.rs](../../src/audio.rs). They work offline without downloaded recordings. Short and long breaks share the same cues.

| Event | Cue | Duration |
| --- | --- | --- |
| Focus starts | Click | 75 ms |
| Focus ends | Chime | 540 ms |
| Break starts | Drop | 135 ms |
| Break ends | Bell | 760 ms |

## Behavior

- Play one start cue when a ready phase starts and one completion cue when it expires. Wait silently for the next manual start.
- Keep launch, pause, resume, reset, tray actions, and Quit silent. A hidden timer plays the same cues without raising the window.
- Enable sound by default. The speaker button stops playback when muted. SQLite stores this preference across profiles and restarts.

## Playback

[The app model](../../src/app.rs) sends timer events to a background worker. The worker generates mono 48 kHz signed 16-bit little-endian PCM and streams it to the host’s `paplay`. A new cue replaces any cue still playing. Database retries do not replay sounds.

Both source builds and the AppImage use the host’s `paplay` and a PulseAudio-compatible server. See the [setup instructions](../../README.md#run-from-source). If playback fails, the timer and session history continue working.

## Verification

Run `just test` to check cue mappings, generated samples, and event delivery without audio hardware.

For the desktop listening check, compare all four cues at the same volume on headphones and laptop speakers. Confirm that starts are quieter than completions and that the chime and bell are easy to distinguish. Repeat with the window hidden, verify mute after quitting and relaunching, and confirm that a session saves when audio is unavailable.
