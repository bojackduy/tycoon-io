//! Short synthesized sound effects. No files: every cue is built from a few
//! oscillators when the game starts. Missing audio hardware is silent.

use std::f32::consts::TAU;
use std::num::{NonZeroU16, NonZeroU32};

use rodio::buffer::SamplesBuffer;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Source};

const RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Click,
    Dice,
    Step,
    Coin,
    Pay,
    Tax,
    Card,
    Jail,
    Buy,
    Build,
    Doubles,
    Jackpot,
    Bankrupt,
    Win,
}

impl Cue {
    const ALL: [Cue; 14] = [
        Cue::Click,
        Cue::Dice,
        Cue::Step,
        Cue::Coin,
        Cue::Pay,
        Cue::Tax,
        Cue::Card,
        Cue::Jail,
        Cue::Buy,
        Cue::Build,
        Cue::Doubles,
        Cue::Jackpot,
        Cue::Bankrupt,
        Cue::Win,
    ];
}

pub struct Audio {
    output: Option<MixerDeviceSink>,
    bank: Vec<Vec<f32>>,
}

impl Audio {
    /// Opens the default output device; `mute` (or no device) keeps it silent.
    pub fn new(mute: bool) -> Self {
        let output = (!mute)
            .then(|| {
                DeviceSinkBuilder::from_default_device()
                    .ok()?
                    .with_error_callback(|_| {})
                    .open_sink_or_fallback()
                    .ok()
            })
            .flatten()
            .map(|mut output| {
                output.log_on_drop(false);
                output
            });
        let bank = if output.is_some() {
            Cue::ALL.iter().map(|&cue| compose(cue)).collect()
        } else {
            vec![]
        };
        if let Some(output) = &output {
            // Cheerful loop under the cues. A mixer source cannot be
            // removed, so the settings toggle rebuilds Audio instead.
            output.mixer().add(
                SamplesBuffer::new(
                    NonZeroU16::MIN,
                    NonZeroU32::new(RATE).unwrap(),
                    compose_music(),
                )
                .repeat_infinite(),
            );
        }
        Self { output, bank }
    }

    pub fn available(&self) -> bool {
        self.output.is_some()
    }

    /// Plays `cue` at `volume` percent, mixed over whatever is already playing.
    pub fn play(&self, cue: Cue, volume: u8) {
        let Some(output) = &self.output else {
            return;
        };
        if volume == 0 {
            return;
        }
        let index = Cue::ALL.iter().position(|&c| c == cue).unwrap();
        let gain = f32::from(volume.min(100)) / 100.0;
        let samples: Vec<f32> = self.bank[index].iter().map(|s| s * gain).collect();
        output.mixer().add(SamplesBuffer::new(
            NonZeroU16::MIN,
            NonZeroU32::new(RATE).unwrap(),
            samples,
        ));
    }
}

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    Square,
    Triangle,
    Noise,
}

/// A buffer that notes are mixed into.
struct Track(Vec<f32>);

impl Track {
    fn new(seconds: f32) -> Self {
        Self(vec![0.0; (seconds * RATE as f32) as usize])
    }

    /// Adds a note: frequency glides from `f0` to `f1`, with a quick attack
    /// and an exponential decay so nothing clicks.
    #[allow(clippy::too_many_arguments)]
    fn note(&mut self, at: f32, len: f32, f0: f32, f1: f32, wave: Wave, volume: f32, decay: f32) {
        let start = (at * RATE as f32) as usize;
        let count = (len * RATE as f32) as usize;
        let mut phase = 0.0f32;
        let mut seed = 0x2545_f491u32 ^ (f0 as u32).wrapping_mul(2_654_435_761);
        for i in 0..count {
            let Some(slot) = self.0.get_mut(start + i) else {
                break;
            };
            let t = i as f32 / RATE as f32;
            let k = i as f32 / count as f32;
            let freq = f0 + (f1 - f0) * k;
            phase = (phase + freq / RATE as f32).fract();
            let raw = match wave {
                Wave::Sine => (phase * TAU).sin(),
                Wave::Square => {
                    if phase < 0.5 {
                        0.6
                    } else {
                        -0.6
                    }
                }
                Wave::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
                Wave::Noise => {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    (seed as f32 / u32::MAX as f32) * 2.0 - 1.0
                }
            };
            let attack = (t / 0.004).min(1.0);
            let release = ((len - t) / 0.01).clamp(0.0, 1.0);
            *slot += raw * volume * attack * release * (-t * decay).exp();
        }
    }

    fn done(self) -> Vec<f32> {
        self.0.into_iter().map(|s| s.clamp(-1.0, 1.0)).collect()
    }
}

/// Note frequency from a MIDI number (69 = A4).
fn midi(note: i32) -> f32 {
    440.0 * 2f32.powf((note - 69) as f32 / 12.0)
}

/// A cheerful loop under the cues: four sections over C–Am–F–G (with a
/// Dm bridge), about a minute at a relaxed tempo so it does not repeat
/// soon enough to grate.
fn compose_music() -> Vec<f32> {
    use Wave::*;
    const STEP: f32 = 0.42;
    // Each section is four bars of eighth notes; 0 rests.
    const A: [i32; 32] = [
        76, 79, 84, 79, 76, 79, 72, 76, //
        81, 79, 76, 79, 84, 81, 79, 76, //
        77, 81, 84, 81, 79, 81, 77, 79, //
        83, 79, 74, 79, 86, 83, 79, 0,
    ];
    const B: [i32; 32] = [
        84, 79, 76, 79, 81, 84, 88, 84, //
        81, 84, 88, 81, 79, 76, 79, 81, //
        84, 81, 77, 81, 84, 86, 84, 81, //
        79, 83, 86, 83, 79, 74, 79, 83,
    ];
    const BRIDGE: [i32; 32] = [
        76, 79, 84, 79, 76, 79, 72, 76, //
        81, 79, 76, 79, 81, 84, 81, 79, //
        74, 77, 81, 77, 74, 77, 81, 84, //
        86, 83, 79, 83, 74, 79, 83, 86,
    ];
    const ENDING: [i32; 32] = [
        84, 79, 76, 79, 72, 76, 79, 84, //
        81, 79, 76, 79, 81, 76, 74, 76, //
        77, 81, 84, 81, 79, 77, 76, 74, //
        76, 74, 72, 74, 79, 0, 0, 0,
    ];
    // C, Am, F, G per section; Dm in the bridge's third bar.
    let roots = [
        48, 45, 53, 55, 48, 45, 53, 55, 48, 45, 50, 55, 48, 45, 53, 55,
    ];
    let mut melody = Vec::with_capacity(128);
    for section in [A, B, BRIDGE, ENDING] {
        melody.extend_from_slice(&section);
    }
    let mut t = Track::new(STEP * 128.0);
    for (i, &m) in melody.iter().enumerate() {
        let at = i as f32 * STEP;
        if m > 0 {
            let f = midi(m);
            t.note(at, STEP * 0.95, f, f, Triangle, 0.10, 6.0);
        }
        let bar = i / 8;
        let pattern = if bar < 8 {
            [0, 7, 0, 7, 0, 7, 0, 7]
        } else {
            [0, 7, 12, 7, 0, 7, 9, 7]
        };
        let f = midi(roots[bar] + pattern[i % 8]);
        t.note(at, STEP * 0.9, f, f, Sine, 0.05, 4.0);
    }
    t.done()
}

fn compose(cue: Cue) -> Vec<f32> {
    use Wave::*;
    let mut t;
    match cue {
        Cue::Click => {
            t = Track::new(0.05);
            t.note(0.0, 0.04, 1800.0, 1200.0, Triangle, 0.25, 60.0);
        }
        Cue::Dice => {
            // Dice tumbling on wood: a burst of clicks that slow down.
            t = Track::new(0.9);
            let mut at = 0.0;
            let mut gap = 0.04;
            for i in 0..12 {
                t.note(
                    at,
                    0.025,
                    900.0 + (i % 3) as f32 * 260.0,
                    500.0,
                    Noise,
                    0.35,
                    90.0,
                );
                t.note(
                    at,
                    0.03,
                    420.0 + (i % 4) as f32 * 70.0,
                    300.0,
                    Triangle,
                    0.25,
                    70.0,
                );
                at += gap;
                gap *= 1.16;
            }
        }
        Cue::Step => {
            t = Track::new(0.08);
            t.note(0.0, 0.07, 520.0, 380.0, Triangle, 0.28, 45.0);
        }
        Cue::Coin => {
            // The classic two-note coin: B5 then E6.
            t = Track::new(0.5);
            t.note(0.0, 0.08, midi(83), midi(83), Square, 0.22, 6.0);
            t.note(0.07, 0.4, midi(88), midi(88), Square, 0.22, 7.0);
        }
        Cue::Pay => {
            t = Track::new(0.45);
            t.note(0.0, 0.15, midi(76), midi(76), Square, 0.18, 8.0);
            t.note(0.14, 0.3, midi(69), midi(67), Square, 0.18, 6.0);
        }
        Cue::Tax => {
            // A sad trombone in three steps.
            t = Track::new(1.0);
            for (i, n) in [62, 61, 60].into_iter().enumerate() {
                let at = i as f32 * 0.22;
                t.note(at, 0.2, midi(n), midi(n), Square, 0.16, 3.0);
            }
            t.note(0.66, 0.34, midi(59), midi(57), Square, 0.16, 3.0);
        }
        Cue::Card => {
            // A whoosh as the card flips, then a chime.
            t = Track::new(0.8);
            t.note(0.0, 0.25, 300.0, 2400.0, Noise, 0.12, 6.0);
            t.note(0.22, 0.5, midi(84), midi(84), Sine, 0.28, 5.0);
            t.note(0.28, 0.5, midi(91), midi(91), Sine, 0.18, 6.0);
        }
        Cue::Jail => {
            t = Track::new(0.9);
            t.note(0.0, 0.5, 110.0, 98.0, Square, 0.22, 2.0);
            t.note(0.5, 0.06, 2000.0, 800.0, Noise, 0.3, 40.0);
            t.note(0.56, 0.3, 180.0, 140.0, Triangle, 0.35, 12.0);
        }
        Cue::Buy => {
            // Cash register: bell, then coins.
            t = Track::new(0.8);
            t.note(0.0, 0.6, midi(93), midi(93), Sine, 0.25, 5.0);
            t.note(0.0, 0.6, midi(100), midi(100), Sine, 0.1, 6.0);
            for i in 0..4 {
                t.note(
                    0.12 + i as f32 * 0.06,
                    0.05,
                    5000.0,
                    4000.0,
                    Noise,
                    0.08,
                    50.0,
                );
            }
        }
        Cue::Build => {
            t = Track::new(0.5);
            for i in 0..2 {
                let at = i as f32 * 0.16;
                t.note(at, 0.06, 1400.0, 600.0, Noise, 0.3, 50.0);
                t.note(at, 0.1, 240.0, 160.0, Triangle, 0.35, 25.0);
            }
            t.note(0.34, 0.15, midi(84), midi(88), Square, 0.12, 10.0);
        }
        Cue::Doubles => {
            t = Track::new(0.5);
            for (i, n) in [72, 76, 79, 84].into_iter().enumerate() {
                t.note(i as f32 * 0.07, 0.18, midi(n), midi(n), Square, 0.14, 10.0);
            }
        }
        Cue::Jackpot => {
            t = Track::new(1.4);
            for i in 0..14 {
                let n = [72, 76, 79, 84, 88, 91, 96][i % 7] + if i >= 7 { 0 } else { -12 };
                t.note(i as f32 * 0.06, 0.25, midi(n), midi(n), Square, 0.12, 8.0);
            }
            t.note(0.84, 0.5, midi(96), midi(96), Sine, 0.2, 4.0);
        }
        Cue::Bankrupt => {
            t = Track::new(1.6);
            for (i, n) in [67, 66, 65].into_iter().enumerate() {
                t.note(i as f32 * 0.3, 0.28, midi(n), midi(n), Triangle, 0.3, 2.0);
            }
            t.note(0.9, 0.7, midi(64), midi(60), Triangle, 0.3, 1.5);
        }
        Cue::Win => {
            t = Track::new(1.8);
            let tune = [
                (72, 0.0, 0.14),
                (72, 0.15, 0.14),
                (72, 0.3, 0.14),
                (79, 0.45, 0.5),
                (76, 0.95, 0.15),
                (79, 1.1, 0.6),
            ];
            for (n, at, len) in tune {
                t.note(at, len, midi(n), midi(n), Square, 0.16, 2.0);
                t.note(at, len, midi(n - 12), midi(n - 12), Triangle, 0.2, 2.0);
            }
        }
    }
    t.done()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cue_is_short_audible_and_never_clips() {
        for cue in Cue::ALL {
            let samples = compose(cue);
            let seconds = samples.len() as f32 / RATE as f32;
            assert!(seconds > 0.0 && seconds <= 2.0, "{cue:?}");
            let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(peak > 0.05 && peak <= 1.0, "{cue:?} peak {peak}");
        }
    }
}
