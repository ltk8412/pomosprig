//! Short synthesized interface sounds. The platform plays them.
use crate::timer::{Event, Phase};

/// Samples per second. Cues are mono, 16-bit and little-endian.
pub const SAMPLE_RATE: u32 = 48_000;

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
