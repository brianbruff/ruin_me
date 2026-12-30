//! The receiver: turns samples into the panadapter's trace, the waterfall's rows and the level in the filter.

use crate::spectrum::{Analyzer, window};
use crate::trace::{Averaging, NoiseFloor, Peaks, Smoother, decibels};
use crate::view::View;
use crate::{CENTER, Complex32, SAMPLE_RATE};
use std::collections::VecDeque;

/// Rows of the waterfall that are kept.
pub const HISTORY: usize = 480;
/// Seconds the S-meter averages over.
const METER: f32 = 0.4;

/// What kind of station is listened to, which says where the filter is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// Above the frequency tuned: USB and digital.
    Upper,
    /// Below it: LSB.
    Lower,
    /// Both sides of it: Morse and AM.
    Both,
}

impl Mode {
    pub fn named(name: &str) -> Mode {
        match name {
            "lsb" => Mode::Lower,
            "cw" | "am" => Mode::Both,
            _ => Mode::Upper,
        }
    }

    /// The edges of a filter `width` hertz wide, from the frequency tuned.
    fn edges(self, width: f64) -> (f64, f64) {
        match self {
            Mode::Upper => (0.0, width),
            Mode::Lower => (-width, 0.0),
            Mode::Both => (-width / 2.0, width / 2.0),
        }
    }
}

/// How spectra are averaged, and over how many seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Smoothing {
    pub averaging: Averaging,
    pub time: f32,
}

/// How the receiver is set. Times are in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// Samples in each FFT.
    pub fft: usize,
    /// The name of the window that fades them in and out.
    pub window: String,
    pub panadapter: Smoothing,
    pub waterfall: Smoothing,
    pub peak_hold: f32,
    /// Decibels a second that peaks drop after they're held.
    pub peak_drop: f32,
    /// Seconds from one row of the waterfall to the next.
    pub period: f32,
    /// Take the waterfall's weakest level from the noise floor, not the weakest bin.
    pub agc_from_noise: bool,
    pub mode: Mode,
    /// The filter's width, in hertz.
    pub filter: f64,
}

impl Default for Config {
    fn default() -> Config {
        let smoothing = Smoothing { averaging: Averaging::LogRecursive, time: 0.12 };
        Config {
            fft: 4096,
            window: "blackman-harris-4".to_string(),
            panadapter: smoothing,
            waterfall: smoothing,
            peak_hold: 0.1,
            peak_drop: 6.0,
            period: 0.1,
            agc_from_noise: true,
            mode: Mode::Both,
            filter: 500.0,
        }
    }
}

/// A line of the waterfall.
pub struct Row {
    /// Decibels for each bin.
    pub db: Vec<f32>,
    /// What the AGC had as the weakest level then: lines keep the colors they came with.
    pub low: f32,
}

pub struct Receiver {
    config: Config,
    tuned: f64,
    analyzer: Analyzer,
    pan: Smoother,
    fall: Smoother,
    line: Vec<f32>,
    peaks: Peaks,
    noise: NoiseFloor,
    /// The weakest level in the waterfall lately, for its AGC.
    weakest: Option<f32>,
    /// The power the filter lets through, averaged as an S-meter's needle is.
    signal: f32,
    /// Seconds until the waterfall's next row.
    due: f32,
    rows: VecDeque<Row>,
    /// Rows made since the start, which numbers them.
    made: u64,
}

impl Receiver {
    pub fn new(config: Config) -> Receiver {
        Receiver {
            tuned: CENTER,
            analyzer: Analyzer::new(config.fft, window(&config.window, config.fft)),
            pan: Smoother::default(),
            fall: Smoother::default(),
            line: Vec::new(),
            peaks: Peaks::default(),
            noise: NoiseFloor::default(),
            weakest: None,
            signal: 0.0,
            due: 0.0,
            rows: VecDeque::with_capacity(HISTORY),
            made: 0,
            config,
        }
    }

    pub fn configure(&mut self, config: Config) {
        if (config.fft, &config.window) != (self.config.fft, &self.config.window) {
            self.analyzer = Analyzer::new(config.fft, window(&config.window, config.fft));
            // Noise is as much weaker in each bin as the bins are narrower.
            self.noise.reset();
            self.weakest = None;
        }
        if config.peak_hold != self.config.peak_hold {
            self.clear_peaks();
        }
        self.config = config;
    }

    /// Takes in samples. Returns whether they completed a row of the waterfall.
    pub fn push(&mut self, samples: &[Complex32]) -> bool {
        let dt = self.analyzer.step() as f32 / SAMPLE_RATE as f32;
        let config = &self.config;
        // The filter's bins. Power rather than the trace's decibels, whose average is low for stations that come and go.
        let (low, high) = self.passband();
        let bin = |freq: f64| {
            (((freq - View::ALL.low) / SAMPLE_RATE * config.fft as f64).round() as usize).min(config.fft - 1)
        };
        let filter = bin(low)..=bin(high);
        let bandwidth = self.analyzer.noise_bandwidth();
        let mut new_row = false;
        self.analyzer.push(samples, |power| {
            let heard = power[filter.clone()].iter().sum::<f32>() / bandwidth;
            self.signal += (heard - self.signal) * (1.0 - (-dt / METER).exp());

            self.pan.push(power, dt, config.panadapter.averaging, config.panadapter.time);
            self.pan.read(&mut self.line);
            self.peaks.push(&self.line, dt, config.peak_hold, config.peak_drop);
            self.noise.push(&self.line, dt);

            self.fall.push(power, dt, config.waterfall.averaging, config.waterfall.time);
            self.due -= dt;
            if self.due <= 0.0 {
                self.due = (self.due + config.period).max(0.0);
                let mut db = Vec::new();
                self.fall.read(&mut db);
                let lowest = db.iter().copied().fold(f32::MAX, f32::min);
                let weakest = self.weakest.get_or_insert(lowest);
                *weakest += (lowest - *weakest) * 0.2;
                let low = self.noise.db.filter(|_| config.agc_from_noise).unwrap_or(*weakest);
                self.rows.truncate(HISTORY - 1);
                self.rows.push_front(Row { db, low });
                self.made += 1;
                new_row = true;
            }
        });
        new_row
    }

    /// Tunes to `freq`, or as near to it as the band's edges let it be.
    pub fn tune(&mut self, freq: f64) {
        self.tuned = freq.clamp(View::ALL.freq(0.0), View::ALL.freq(1.0));
    }

    pub fn tuned(&self) -> f64 {
        self.tuned
    }

    /// The frequencies the filter lets through.
    pub fn passband(&self) -> (f64, f64) {
        let (low, high) = self.config.mode.edges(self.config.filter);
        (self.tuned + low, self.tuned + high)
    }

    /// The panadapter's averaged trace, in decibels for each bin. It's empty until the first FFT is done.
    pub fn line(&self) -> &[f32] {
        &self.line
    }

    /// The highest each bin of the trace has been lately.
    pub fn peaks(&self) -> &[f32] {
        &self.peaks.db
    }

    /// Lets go of the peaks, down to the trace.
    pub fn clear_peaks(&mut self) {
        self.peaks = Peaks::from(&self.line);
    }

    /// The noise's level, in decibels.
    pub fn noise(&self) -> Option<f32> {
        self.noise.db
    }

    /// The level of what the filter lets through, in decibels.
    pub fn signal(&self) -> f32 {
        decibels(self.signal)
    }

    /// How many rows there have been: the number of the newest.
    pub fn made(&self) -> u64 {
        self.made
    }

    /// The waterfall, newest row first.
    pub fn rows(&self) -> &VecDeque<Row> {
        &self.rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::radio::Radio;

    /// `receiver`, after `seconds` more of `radio`.
    fn listen(receiver: &mut Receiver, radio: &mut Radio, seconds: f64) {
        let mut samples = vec![Complex32::default(); (seconds * SAMPLE_RATE) as usize];
        radio.read(&mut samples);
        receiver.push(&samples);
    }

    #[test]
    fn filters_are_on_their_modes_side() {
        assert_eq!(Mode::named("usb").edges(2700.0), (0.0, 2700.0));
        assert_eq!(Mode::named("lsb").edges(2700.0), (-2700.0, 0.0));
        assert_eq!(Mode::named("cw").edges(500.0), (-250.0, 250.0));
    }

    #[test]
    fn tuning_stops_at_the_bands_edges() {
        let mut receiver = Receiver::new(Config::default());
        receiver.tune(1e30);
        assert_eq!(receiver.tuned(), View::ALL.freq(1.0));
        receiver.tune(0.0);
        assert_eq!(receiver.tuned(), View::ALL.freq(0.0));
    }

    #[test]
    fn the_meter_hears_only_the_filter() {
        let (mut receiver, mut radio) = (Receiver::new(Config::default()), Radio::new());
        receiver.tune(14_085_000.0);
        listen(&mut receiver, &mut radio, 2.0);
        let station = receiver.signal();
        assert!((-76.0..-66.0).contains(&station), "{station} dBm"); // sent at -70, and fading
        receiver.tune(14_130_000.0);
        listen(&mut receiver, &mut radio, 3.0);
        let nothing = receiver.signal();
        assert!(nothing < station - 20.0, "{nothing} dBm");
    }

    #[test]
    fn rows_come_at_the_period_set() {
        let (mut receiver, mut radio) = (Receiver::new(Config { period: 0.5, ..Config::default() }), Radio::new());
        listen(&mut receiver, &mut radio, 5.0);
        let rows = receiver.rows().len();
        assert!((9..=11).contains(&rows), "{rows} rows in 5 s");
        assert_eq!(receiver.made(), rows as u64);
    }

    #[test]
    fn there_are_peaks_for_every_bin_after_any_change() {
        let (mut receiver, mut radio) = (Receiver::new(Config::default()), Radio::new());
        listen(&mut receiver, &mut radio, 0.5);
        receiver.configure(Config { peak_hold: 5.0, ..Config::default() });
        assert_eq!(receiver.peaks().len(), receiver.line().len());
        receiver.configure(Config { fft: 1024, ..Config::default() });
        listen(&mut receiver, &mut radio, 0.5);
        assert_eq!((receiver.peaks().len(), receiver.line().len()), (1024, 1024));
    }
}
