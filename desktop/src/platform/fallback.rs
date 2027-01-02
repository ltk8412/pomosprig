//! For systems without a backend: no sound and no tray, so closing minimizes the window.
use super::Action;
use anyhow::{Result, bail};
use pomosprig::{audio::Cue, config::Dirs};
use std::sync::mpsc::{Receiver, channel};

pub fn dirs() -> Result<Dirs> {
    bail!("PomoSprig does not support this operating system yet")
}

pub fn audio() -> impl Fn(Option<Cue>) + 'static {
    |_| {}
}

pub fn start_tray() -> Receiver<Action> {
    channel().1
}
