//! Everything that depends on the operating system. Each build has one backend, which provides
//! `dirs`, `audio` and `start_tray`. No other module checks the target.
use anyhow::Result;
use pomosprig::{audio::Cue, config::Dirs};
use std::sync::mpsc::Receiver;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod os;
#[cfg(windows)]
#[path = "windows.rs"]
mod os;
#[cfg(not(any(target_os = "linux", windows)))]
#[path = "fallback.rs"]
mod os;

/// Application icon as raw RGBA. Regenerate with `just tray-icon`.
#[cfg(any(target_os = "linux", windows))]
const ICON_RGBA: &[u8] = include_bytes!("../../assets/tray.rgba");
#[cfg(any(target_os = "linux", windows))]
const ICON_SIZE: u32 = 64;

/// What the tray reports to the session.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
pub enum Action {
    Show,
    Quit,
    /// Whether a tray can currently bring the window back.
    Available(bool),
}

/// The folders for the config and the database. Debug builds ignore the environment.
pub fn dirs() -> Result<Dirs> {
    if cfg!(debug_assertions) {
        return Ok(Dirs::debug());
    }
    os::dirs()
}

/// Returns a player that never blocks the caller. A cue replaces the one playing and None stops it.
pub fn audio() -> impl Fn(Option<Cue>) + 'static {
    os::audio()
}

/// Starts the tray in the background. Without one, the receiver disconnects.
pub fn start_tray() -> Receiver<Action> {
    os::start_tray()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_builds_use_the_repository() {
        let repository = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap();
        let dirs = dirs().unwrap();
        for dir in [dirs.data, dirs.config] {
            if cfg!(debug_assertions) {
                assert_eq!(dir, repository.join(".dev"));
            } else {
                assert!(!dir.starts_with(repository));
            }
        }
    }
}
