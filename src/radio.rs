//! A pretend receiver: 192 kHz of the 20 m amateur band as complex (IQ) samples, made up as they're asked for.
//!
//! To show a real radio instead, give `Analyzer::push` samples from its driver in place of `Radio::read`'s.

use rustfft::num_complex::Complex32;
use std::f64::consts::TAU;

/// Samples a second, and so also how many hertz of the band are seen at once.
pub const SAMPLE_RATE: f64 = 192_000.0;
/// The frequency in the middle of what's received, in hertz.
pub const CENTER: f64 = 14_100_000.0;

/// The noise in each of I and Q, about -111 dB in a bin of a 4096-point FFT.
const NOISE: f32 = 1.2e-4;

/// An oscillator that keeps its phase as its frequency changes.
#[derive(Default)]
struct Osc(f64);

impl Osc {
    fn next(&mut self, hz: f64) -> Complex32 {
        self.0 = (self.0 + hz / SAMPLE_RATE).fract();
        let (s, c) = (self.0 * TAU).sin_cos();
        Complex32::new(c as f32, s as f32)
    }
}

/// xorshift64*: noise has to be quick, not unpredictable.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Near enough Gaussian, with a deviation of 1: four uniform numbers added up.
    fn gaussian(&mut self) -> f32 {
        let r = self.next();
        let sum: f32 = (0..4).map(|i| ((r >> (i * 16)) & 0xffff) as f32 / 65536.0).sum();
        (sum - 2.0) * 3f32.sqrt()
    }
}

/// A different, repeatable number for each `n`.
fn hash(n: u64) -> u64 {
    Rng(n.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1).next() >> 32
}

enum Mode {
    /// Morse code: whether the key is down in each dot's length, over and over.
    Cw { keys: Vec<bool>, dot: f64 },
    /// FT8: 79 tones 6.25 Hz apart, in every other 15-second slot.
    Ft8 { odd: bool, seed: u64 },
    /// Radioteletype: two tones 170 Hz apart, 45.45 a second.
    Rtty,
    /// Upper sideband: a buzz at the voice's pitch, shaped into syllables.
    Voice { pitch: f64, seed: u64 },
    /// An ionosonde, sweeping up through the whole band.
    Chirp,
}

struct Station {
    /// Hertz from `CENTER`.
    offset: f64,
    amplitude: f32,
    /// Seconds from one fade to the next.
    fade: f64,
    mode: Mode,
    osc: Osc,
    voice: Osc,
    /// The transmitter's power now, eased so that keying doesn't click.
    level: f32,
}

impl Station {
    fn new(freq: f64, db: f32, fade: f64, mode: Mode) -> Station {
        Station {
            offset: freq - CENTER,
            amplitude: 10f32.powf(db / 20.0),
            fade,
            mode,
            osc: Osc::default(),
            voice: Osc::default(),
            level: 0.0,
        }
    }

    fn next(&mut self, t: f64) -> Complex32 {
        // How far the frequency is from the station's, whether it's sending, and what it's multiplied by.
        let mut shape = Complex32::new(1.0, 0.0);
        let (shift, on) = match &self.mode {
            Mode::Cw { keys, dot } => (0.0, keys[(t / dot) as usize % keys.len()]),
            Mode::Ft8 { odd, seed } => {
                let slot = (t / 15.0) as u64;
                let symbol = ((t % 15.0 - 0.5) / 0.16).floor();
                let tone = hash(seed * 7919 + slot * 101 + symbol.max(0.0) as u64) % 8;
                let on = (slot % 2 == 1) == *odd && (0.0..79.0).contains(&symbol);
                (tone as f64 * 6.25, on)
            }
            Mode::Rtty => (if hash((t * 45.45) as u64) % 2 == 0 { 170.0 } else { 0.0 }, true),
            Mode::Voice { pitch, seed } => {
                let syllable = (t * 4.5) as u64;
                let h = hash(seed + syllable);
                let base = self.voice.next(pitch * (1.0 + 0.12 * (t * 2.1).sin()));
                // Harmonics from 300 to 2700 Hz, loudest near two formants that move with each syllable.
                let formants = [400.0 + (h % 500) as f64, 1100.0 + (h / 512 % 1300) as f64];
                let mut harmonic = base;
                shape = Complex32::default();
                for k in 1..=(2700.0 / pitch) as u32 {
                    let hz = f64::from(k) * pitch;
                    if hz > 300.0 {
                        let near = formants.map(|f| 1.0 / (1.0 + ((hz - f) / 160.0).powi(2)));
                        shape += harmonic * (0.04 + near[0] + 0.6 * near[1]) as f32;
                    }
                    harmonic *= base;
                }
                // Breaths: a syllable in five is silent, and the station listens for 4 seconds in 16.
                (0.0, h % 5 != 0 && (t + *seed as f64) % 16.0 < 12.0)
            }
            Mode::Chirp => {
                let at = t % 14.0;
                (at * 24_000.0 - SAMPLE_RATE / 2.0, at < 8.0)
            }
        };
        self.level += (f32::from(u8::from(on)) - self.level) * 0.004;
        let carrier = self.osc.next(self.offset + shift);
        if self.level < 1e-4 {
            return Complex32::default();
        }
        let fade = 0.7 + 0.3 * (t / self.fade * TAU).sin() as f32;
        carrier * shape * (self.amplitude * self.level * fade)
    }
}

/// The key's state for each dot's length of `text` in Morse code, with a pause after it.
fn morse(text: &str) -> Vec<bool> {
    let mut keys = Vec::new();
    for letter in text.chars() {
        let code = match letter {
            'A' => ".-",
            'C' => "-.-.",
            'D' => "-..",
            'E' => ".",
            'K' => "-.-",
            'N' => "-.",
            'O' => "---",
            'Q' => "--.-",
            'R' => ".-.",
            'S' => "...",
            'T' => "-",
            'U' => "..-",
            'V' => "...-",
            // A word's gap is 7 dots, 3 of which followed the last letter.
            ' ' => {
                keys.extend([false; 4]);
                continue;
            }
            other => panic!("no Morse code for {other:?} here"),
        };
        for mark in code.chars() {
            keys.extend(vec![true; if mark == '-' { 3 } else { 1 }]);
            keys.push(false);
        }
        keys.extend([false; 2]);
    }
    keys.extend([false; 14]);
    keys
}

pub struct Radio {
    stations: Vec<Station>,
    rng: Rng,
    /// Samples read so far: the radio's clock.
    clock: u64,
}

impl Radio {
    pub fn new() -> Radio {
        let cw = |freq, db, fade, wpm: f64, text| {
            Station::new(freq, db, fade, Mode::Cw { keys: morse(text), dot: 1.2 / wpm })
        };
        let mut stations = vec![
            cw(14_012_300.0, -72.0, 11.0, 22.0, "CQ CQ TEST"),
            cw(14_018_900.0, -86.0, 7.0, 28.0, "TEST TEST"),
            cw(14_025_000.0, -62.0, 17.0, 18.0, "CQ CQ DE RUST K"),
            cw(14_031_700.0, -80.0, 9.0, 14.0, "TNU TEST ANT OK"),
            cw(14_042_500.0, -90.0, 13.0, 25.0, "QRQ QRQ"),
            cw(14_100_000.0, -76.0, 21.0, 12.0, "VVV DE RUST"),
            Station::new(14_085_000.0, -70.0, 15.0, Mode::Rtty),
            Station::new(14_150_000.0, -66.0, 12.0, Mode::Voice { pitch: 118.0, seed: 3 }),
            Station::new(14_167_500.0, -76.0, 8.0, Mode::Voice { pitch: 190.0, seed: 11 }),
            Station::new(14_184_000.0, -84.0, 19.0, Mode::Voice { pitch: 140.0, seed: 7 }),
            Station::new(CENTER, -80.0, 5.0, Mode::Chirp),
        ];
        for i in 0..12 {
            let freq = 14_074_300.0 + i as f64 * 215.0 + (hash(i) % 90) as f64;
            let db = -96.0 + (hash(i + 50) % 26) as f32;
            stations.push(Station::new(freq, db, 10.0, Mode::Ft8 { odd: i % 2 == 1, seed: i + 1 }));
        }
        Radio { stations, rng: Rng(0x5D2), clock: 0 }
    }

    /// Fills `out` with the next samples.
    pub fn read(&mut self, out: &mut [Complex32]) {
        for sample in out {
            let t = self.clock as f64 / SAMPLE_RATE;
            self.clock += 1;
            *sample = Complex32::new(self.rng.gaussian(), self.rng.gaussian()) * NOISE;
            for station in &mut self.stations {
                *sample += station.next(t);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn morse_has_standard_timing() {
        let keys: String = morse("ET").iter().map(|&k| if k { '#' } else { '.' }).collect();
        assert_eq!(keys.trim_end_matches('.'), "#...###");
    }

    #[test]
    fn noise_has_unit_deviation_and_no_offset() {
        let mut rng = Rng(1);
        let n = 100_000;
        let xs: Vec<f32> = (0..n).map(|_| rng.gaussian()).collect();
        let mean = xs.iter().sum::<f32>() / n as f32;
        let variance = xs.iter().map(|x| x * x).sum::<f32>() / n as f32;
        assert!(mean.abs() < 0.02, "{mean}");
        assert!((variance - 1.0).abs() < 0.03, "{variance}");
    }
}
