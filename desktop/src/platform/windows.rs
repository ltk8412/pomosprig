//! AppData folders, `PlaySound` for sound, and a notification area icon.
use super::{Action, ICON_RGBA, ICON_SIZE};
use anyhow::{Context, Result, ensure};
use pomosprig::{
    audio::{Cue, SAMPLE_RATE},
    config::{APP_NAME, Dirs},
};
use std::{
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};
use windows_sys::Win32::{
    Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT},
    UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG, TranslateMessage},
};

pub fn dirs() -> Result<Dirs> {
    Ok(Dirs {
        data: app_dir("LOCALAPPDATA")?,
        config: app_dir("APPDATA")?,
    })
}
fn app_dir(variable: &str) -> Result<PathBuf> {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("PomoSprig"))
        .with_context(|| format!("Set {variable}"))
}

/// Wraps the samples of a cue in a WAV header.
fn wav(cue: Cue) -> Vec<u8> {
    let samples = cue.samples();
    let size = samples.len() as u32;
    let mut wav = Vec::with_capacity(44 + samples.len());
    wav.extend(b"RIFF");
    wav.extend((36 + size).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes()); // PCM
    wav.extend(1u16.to_le_bytes()); // Channels
    wav.extend(SAMPLE_RATE.to_le_bytes());
    wav.extend((SAMPLE_RATE * 2).to_le_bytes()); // Bytes per second
    wav.extend(2u16.to_le_bytes()); // Bytes per frame
    wav.extend(16u16.to_le_bytes()); // Bits per sample
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    wav.extend(samples);
    wav
}
fn stop() {
    // SAFETY: a null sound stops the one playing and reads no memory.
    unsafe { PlaySoundW(null(), null_mut(), 0) };
}
pub fn audio() -> impl Fn(Option<Cue>) + 'static {
    let (tx, rx) = channel::<Option<Cue>>();
    std::thread::spawn(move || {
        // Windows reads this buffer while it plays, so it is freed only after stopping.
        let mut playing = Vec::new();
        for cue in rx {
            stop();
            playing.clear();
            let Some(cue) = cue else { continue };
            playing = wav(cue);
            // SAFETY: `playing` is a complete WAV file that stays unchanged until `stop`.
            let started = unsafe {
                PlaySoundW(
                    playing.as_ptr().cast(),
                    null_mut(),
                    SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
                )
            };
            if started == 0 {
                eprintln!("Timer audio unavailable");
            }
        }
        stop();
    });
    move |cue| {
        let _ = tx.send(cue);
    }
}

pub fn start_tray() -> Receiver<Action> {
    let (send, recv) = channel();
    // The icon belongs to the thread that creates it, which has to handle its messages.
    // GPUI's own message loop stops while the window is closed.
    std::thread::spawn(move || {
        if let Err(e) = run_tray(&send) {
            eprintln!("System tray unavailable: {e:#}");
        }
        let _ = send.send(Action::Available(false));
    });
    recv
}
fn run_tray(send: &Sender<Action>) -> Result<()> {
    let show = MenuItem::new(format!("Show {APP_NAME}"), true, None);
    let quit = MenuItem::new("Quit", true, None);
    let menu = Menu::with_items(&[&show, &quit])?;

    let (show, quit) = (show.id().clone(), quit.id().clone());
    let sender = send.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        if event.id == show {
            let _ = sender.send(Action::Show);
        } else if event.id == quit {
            let _ = sender.send(Action::Quit);
        }
    })));
    let sender = send.clone();
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            let _ = sender.send(Action::Show);
        }
    }));

    let _icon = TrayIconBuilder::new()
        .with_tooltip(APP_NAME)
        .with_icon(Icon::from_rgba(ICON_RGBA.to_vec(), ICON_SIZE, ICON_SIZE)?)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()?;
    let _ = send.send(Action::Available(true));

    let mut message = MSG::default();
    loop {
        // SAFETY: `message` is valid for writes, and a null window selects this thread's messages.
        let result = unsafe { GetMessageW(&mut message, null_mut(), 0, 0) };
        ensure!(result != -1, std::io::Error::last_os_error());
        if result == 0 {
            return Ok(());
        }
        // SAFETY: GetMessageW filled in `message`.
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header_matches_samples() {
        let samples = Cue::Click.samples();
        let wav = wav(Cue::Click);
        assert_eq!(wav.len(), 44 + samples.len());
        assert_eq!(wav[4..8], (wav.len() as u32 - 8).to_le_bytes());
        assert_eq!(wav[40..44], (samples.len() as u32).to_le_bytes());
        assert_eq!(wav[44..], samples);
    }
}
