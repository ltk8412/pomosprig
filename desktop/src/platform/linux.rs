//! XDG folders, `paplay` for sound, and a StatusNotifierItem tray.
use super::{Action, ICON_RGBA, ICON_SIZE};
use anyhow::{Context, Result};
use ksni::{blocking::TrayMethods, menu::StandardItem};
use pomosprig::{
    audio::{Cue, SAMPLE_RATE},
    config::{APP_ID, APP_NAME, Dirs},
};
use std::{
    io::Write,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    time::Duration,
};

pub fn dirs() -> Result<Dirs> {
    Ok(Dirs {
        data: app_dir("XDG_DATA_HOME", ".local/share")?,
        config: app_dir("XDG_CONFIG_HOME", ".config")?,
    })
}
fn app_dir(variable: &str, fallback: &str) -> Result<PathBuf> {
    resolve_dir(
        std::env::var_os(variable).map(PathBuf::from),
        std::env::var_os("HOME").map(PathBuf::from),
        fallback,
    )
    .with_context(|| format!("Set HOME or {variable}"))
}
fn resolve_dir(xdg: Option<PathBuf>, home: Option<PathBuf>, fallback: &str) -> Option<PathBuf> {
    let base = xdg
        .filter(|p| p.is_absolute())
        .or_else(|| home.filter(|p| p.is_absolute()).map(|p| p.join(fallback)))?;
    Some(base.join("pomosprig"))
}

fn play(cue: Cue) -> std::io::Result<Child> {
    let mut player = Command::new("paplay")
        .args(["--raw", "--format=s16le", "--channels=1"])
        .arg(format!("--rate={SAMPLE_RATE}"))
        .stdin(Stdio::piped())
        .spawn()?;
    if let Err(e) = player.stdin.take().unwrap().write_all(&cue.samples()) {
        let _ = player.kill();
        let _ = player.wait();
        return Err(e);
    }
    Ok(player)
}
fn stop(child: &mut Option<Child>) {
    if let Some(mut c) = child.take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}
pub fn audio() -> impl Fn(Option<Cue>) + 'static {
    let (tx, rx) = channel::<Option<Cue>>();
    std::thread::spawn(move || {
        let mut child = None;
        loop {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(cue) => {
                    stop(&mut child);
                    child = cue.and_then(|c| {
                        play(c)
                            .map_err(|e| eprintln!("Timer audio unavailable: {e}"))
                            .ok()
                    });
                }
                Err(RecvTimeoutError::Timeout) => {
                    if let Some(c) = child.as_mut()
                        && matches!(c.try_wait(), Ok(Some(_)))
                    {
                        child = None;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    stop(&mut child);
                    break;
                }
            }
        }
    });
    move |cue| {
        let _ = tx.send(cue);
    }
}

struct Icon(Sender<Action>);
impl ksni::Tray for Icon {
    fn id(&self) -> String {
        APP_ID.into()
    }
    fn title(&self) -> String {
        APP_NAME.into()
    }
    // Sent as pixels because the AppImage does not install a themed icon.
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![app_icon()]
    }
    fn activate(&mut self, _: i32, _: i32) {
        let _ = self.0.send(Action::Show);
    }
    fn watcher_online(&self) {
        let _ = self.0.send(Action::Available(true));
    }
    fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
        let _ = self.0.send(Action::Available(false));
        true
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        let show = format!("Show {APP_NAME}");
        [(show, Action::Show), ("Quit".into(), Action::Quit)]
            .into_iter()
            .map(|(label, action)| {
                StandardItem {
                    label,
                    activate: Box::new(move |tray: &mut Self| {
                        let _ = tray.0.send(action);
                    }),
                    ..Default::default()
                }
                .into()
            })
            .collect()
    }
}

/// Converts the embedded RGBA pixels to the ARGB32 layout the tray protocol expects.
fn app_icon() -> ksni::Icon {
    ksni::Icon {
        width: ICON_SIZE as i32,
        height: ICON_SIZE as i32,
        data: ICON_RGBA
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, a]| [a, r, g, b])
            .collect(),
    }
}

pub fn start_tray() -> Receiver<Action> {
    let (send, recv) = channel();
    std::thread::spawn(move || match Icon(send.clone()).spawn() {
        Ok(handle) => {
            let _ = send.send(Action::Available(true));
            while !handle.is_closed() {
                std::thread::sleep(Duration::from_millis(500));
            }
            let _ = send.send(Action::Available(false));
        }
        Err(e) => eprintln!("System tray unavailable: {e}"),
    });
    recv
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xdg_dirs() {
        let home = Some(PathBuf::from("/home/test"));
        for value in [None, Some(""), Some("relative")] {
            assert_eq!(
                resolve_dir(value.map(PathBuf::from), home.clone(), ".config"),
                Some(PathBuf::from("/home/test/.config/pomosprig"))
            );
        }
        assert_eq!(
            resolve_dir(Some("/custom".into()), None, ".config"),
            Some("/custom/pomosprig".into())
        );
    }

    #[test]
    fn app_icon_is_argb() {
        let icon = app_icon();
        assert_eq!(icon.data.len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
        // Transparent outside the rounded corner, opaque green inside the edge.
        assert_eq!(icon.data[0], 0);
        let edge = (32 * 64 + 2) * 4;
        assert_eq!(icon.data[edge..edge + 4], [0xff, 0x16, 0x3e, 0x30]);
    }
}
