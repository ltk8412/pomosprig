//! Short synthesized interface sounds. Playback never waits on the UI thread.
use crate::timer::{Event, Phase};
use std::{
    io::Write,
    process::{Child, Command, Stdio},
    sync::mpsc::{Sender, channel},
    time::Duration,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Click,
    Chime,
    Drop,
    Bell,
}
impl From<Event> for Cue {
    fn from(e: Event) -> Self {
        match e {
            Event::Started(Phase::Focus) => Self::Click,
            Event::Finished(Phase::Focus) => Self::Chime,
            Event::Started(_) => Self::Drop,
            Event::Finished(_) => Self::Bell,
        }
    }
}
impl Cue {
    pub fn samples(self) -> Vec<u8> {
        let (length, hz, sweep, gain, decay) = match self {
            Self::Click => (75, 1150., -3500., 0.15, 55.),
            Self::Chime => (540, 880., 0., 0.24, 6.5),
            Self::Drop => (135, 690., -2650., 0.16, 20.),
            Self::Bell => (760, 554., 0., 0.26, 5.),
        };
        (0..length * 48)
            .flat_map(|n| {
                let t = f64::from(n) / 48000.;
                let phase = std::f64::consts::TAU * t * (hz + sweep * t / 2.);
                let envelope = (t * 250.).min(1.)
                    * (-decay * t).exp()
                    * ((f64::from(length) / 1000. - t) * 40.).min(1.);
                let signal = phase.sin() + 0.26 * (phase * 2.02).sin() + 0.1 * (phase * 3.05).sin();
                ((signal * envelope * gain * 32767.) as i16).to_le_bytes()
            })
            .collect()
    }
}
fn play(cue: Cue) -> std::io::Result<Child> {
    let mut player = Command::new("paplay")
        .args(["--raw", "--format=s16le", "--rate=48000", "--channels=1"])
        .stdin(Stdio::piped())
        .spawn()?;
    if let Err(e) = player.stdin.take().unwrap().write_all(&cue.samples()) {
        let _ = player.kill();
        let _ = player.wait();
        return Err(e);
    }
    Ok(player)
}
pub struct Audio(Sender<Option<Cue>>);
fn stop(child: &mut Option<Child>) {
    if let Some(mut c) = child.take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}
impl Default for Audio {
    fn default() -> Self {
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
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        if let Some(c) = child.as_mut()
                            && matches!(c.try_wait(), Ok(Some(_)))
                        {
                            child = None;
                        }
                    }
                    Err(_) => {
                        stop(&mut child);
                        break;
                    }
                }
            }
        });
        Self(tx)
    }
}
impl Audio {
    pub fn set(&self, cue: Option<Cue>) {
        let _ = self.0.send(cue);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signals() {
        for (phase, start, end) in [
            (Phase::Focus, Cue::Click, Cue::Chime),
            (Phase::Short, Cue::Drop, Cue::Bell),
            (Phase::Long, Cue::Drop, Cue::Bell),
        ] {
            assert_eq!(Cue::from(Event::Started(phase)), start);
            assert_eq!(Cue::from(Event::Finished(phase)), end);
            for cue in [start, end] {
                let bytes = cue.samples();
                assert!(bytes.len() < 96000 && bytes.iter().any(|v| *v != 0));
            }
        }
    }
}
