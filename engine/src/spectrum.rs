//! Samples to spectra: overlapping, windowed FFTs.

use crate::Complex32;
use rustfft::{Fft, FftPlanner};
use std::f64::consts::TAU;
use std::sync::Arc;

/// The most samples from one FFT to the next: enough of them a second for a smooth trace, however long each is.
const MAX_STEP: usize = 2048;

/// What fades each FFT's samples in and out: how far a strong station smears, against how sharp stations are.
pub fn window(name: &str, size: usize) -> Vec<f32> {
    let cosines = |terms: &[f64]| -> Vec<f32> {
        let at = |i: usize| -> f64 {
            let x = TAU * i as f64 / size as f64;
            terms.iter().enumerate().map(|(k, a)| if k % 2 == 0 { *a } else { -a } * (k as f64 * x).cos()).sum()
        };
        (0..size).map(|i| at(i) as f32).collect()
    };
    match name {
        "rectangular" => vec![1.0; size],
        "hann" => cosines(&[0.5, 0.5]),
        "hamming" => cosines(&[0.54, 0.46]),
        "flat-top" => cosines(&[0.215_578_95, 0.416_631_58, 0.277_263_158, 0.083_578_947, 0.006_947_368]),
        "kaiser" => {
            // The zeroth-order Bessel function, by its series.
            let bessel = |x: f64| {
                let (mut sum, mut term) = (1.0, 1.0);
                for k in 1..60 {
                    term *= (x / 2.0 / f64::from(k)).powi(2);
                    sum += term;
                }
                sum
            };
            let beta = 14.0;
            let at = |i: usize| 2.0 * i as f64 / size as f64 - 1.0;
            (0..size).map(|i| (bessel(beta * (1.0 - at(i).powi(2)).sqrt()) / bessel(beta)) as f32).collect()
        }
        "blackman-harris-7" => cosines(&[
            0.271_051_400_7,
            0.433_297_939_2,
            0.218_122_999_5,
            0.065_925_446_4,
            0.010_811_742_1,
            0.000_776_584_8,
            0.000_013_887_2,
        ]),
        _ => cosines(&[0.358_75, 0.488_29, 0.141_28, 0.011_68]), // Blackman-Harris, 4 terms
    }
}

pub struct Analyzer {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    /// Makes a steady tone of amplitude 1 have a power of 1.
    scale: f32,
    pending: Vec<Complex32>,
    work: Vec<Complex32>,
    scratch: Vec<Complex32>,
    power: Vec<f32>,
}

impl Analyzer {
    pub fn new(size: usize, window: Vec<f32>) -> Analyzer {
        assert_eq!(window.len(), size);
        let fft = FftPlanner::new().plan_fft_forward(size);
        let gain: f32 = window.iter().sum();
        Analyzer {
            scale: 1.0 / (gain * gain),
            scratch: vec![Complex32::default(); fft.get_inplace_scratch_len()],
            work: vec![Complex32::default(); size],
            power: vec![0.0; size],
            pending: Vec::new(),
            window,
            fft,
        }
    }

    /// Samples from one spectrum to the next. Each overlaps half of the last or more.
    pub fn step(&self) -> usize {
        (self.window.len() / 2).min(MAX_STEP)
    }

    /// How many bins' worth of noise each bin hears.
    pub fn noise_bandwidth(&self) -> f32 {
        self.window.iter().map(|w| w * w).sum::<f32>() * self.scale * self.window.len() as f32
    }

    /// Takes in samples, and gives `spectrum` each one they complete: the power in each bin, lowest frequency first.
    pub fn push(&mut self, samples: &[Complex32], mut spectrum: impl FnMut(&[f32])) {
        self.pending.extend_from_slice(samples);
        let size = self.window.len();
        let mut start = 0;
        while start + size <= self.pending.len() {
            for ((w, s), k) in self.work.iter_mut().zip(&self.pending[start..]).zip(&self.window) {
                *w = s * k;
            }
            self.fft.process_with_scratch(&mut self.work, &mut self.scratch);
            // An FFT's second half is the negative frequencies, which go first here.
            let (positive, negative) = self.work.split_at(size / 2);
            for (power, bin) in self.power.iter_mut().zip(negative.iter().chain(positive)) {
                *power = bin.norm_sqr() * self.scale;
            }
            spectrum(&self.power);
            start += self.step();
        }
        self.pending.drain(..start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::radio::Radio;
    use crate::trace::decibels;
    use crate::{CENTER, SAMPLE_RATE};

    const SIZE: usize = 4096;
    const WINDOWS: [&str; 7] =
        ["rectangular", "blackman-harris-4", "hann", "flat-top", "hamming", "kaiser", "blackman-harris-7"];

    fn analyzer(name: &str) -> Analyzer {
        Analyzer::new(SIZE, window(name, SIZE))
    }

    fn tone(bins: f64, len: usize) -> Vec<Complex32> {
        (0..len).map(|i| Complex32::from_polar(1.0, (TAU * (bins * i as f64 / SIZE as f64).fract()) as f32)).collect()
    }

    fn peak(row: &[f32]) -> (usize, f32) {
        row.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
    }

    #[test]
    fn a_full_scale_tone_has_a_power_of_1_in_its_bin_with_any_window() {
        for name in WINDOWS {
            for bins in [-1000, 0, 700] {
                let mut rows = Vec::new();
                analyzer(name).push(&tone(f64::from(bins), SIZE), |r| rows.push(r.to_vec()));
                let (bin, power) = peak(&rows[0]);
                assert_eq!(bin as i32, SIZE as i32 / 2 + bins, "{name}");
                assert!((power - 1.0).abs() < 0.02, "{power} with {name}");
            }
        }
    }

    #[test]
    fn windows_have_their_known_noise_bandwidths() {
        for (name, bins) in
            [("rectangular", 1.0), ("hann", 1.5), ("hamming", 1.36), ("blackman-harris-4", 2.0), ("flat-top", 3.77)]
        {
            let found = analyzer(name).noise_bandwidth();
            assert!((found - bins).abs() < 0.02, "{found} for {name}");
        }
    }

    #[test]
    fn spectra_do_not_depend_on_how_samples_are_split() {
        let samples = tone(33.3, SIZE * 6);
        let (mut whole, mut parts) = (Vec::new(), Vec::new());
        analyzer("hann").push(&samples, |r| whole.push(r.to_vec()));
        let mut analyzer = analyzer("hann");
        for part in samples.chunks(777) {
            analyzer.push(part, |r| parts.push(r.to_vec()));
        }
        assert_eq!(whole.len(), 11);
        assert_eq!(whole, parts);
    }

    #[test]
    fn the_radio_has_teletype_well_over_the_noise() {
        let mut samples = vec![Complex32::default(); SAMPLE_RATE as usize / 5];
        Radio::new().read(&mut samples);
        let mut rows = Vec::new();
        analyzer("hann").push(&samples, |r| rows.push(r.iter().copied().map(decibels).collect::<Vec<f32>>()));
        let row: Vec<f32> = (0..SIZE).map(|i| rows.iter().map(|r| r[i]).sum::<f32>() / rows.len() as f32).collect();
        let bin = |hz: f64| ((hz - CENTER) / SAMPLE_RATE * SIZE as f64 + SIZE as f64 / 2.0) as usize;
        let (_, station) = peak(&row[bin(14_084_900.0)..bin(14_085_300.0)]);
        let mut sorted = row.clone();
        sorted.sort_by(f32::total_cmp);
        let noise = sorted[SIZE / 2];
        assert!((-116.0..-111.0).contains(&noise), "noise at {noise} dB");
        assert!(station > noise + 25.0, "station at {station} dB");
    }
}
