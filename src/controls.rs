//! Everything there is to set: what the Setup panel shows, what's saved, and what the app reads its settings from.

use crate::store;
use crate::ui::{Levels, Palette};
use sdr_engine::{Averaging, Config, Detector, Holding, Mode, Smoothing};
use std::collections::BTreeMap;

/// Frames a second the waterfall's period is counted in, as in Thetis.
const FPS: f32 = 60.0;

/// A choice's values, each with what it's called.
pub type Options = &'static [(&'static str, &'static str)];

/// What a control is, and what it starts at.
#[derive(Clone, Copy)]
pub enum Kind {
    Check(bool),
    Slider { min: f32, max: f32, step: f32, start: f32, unit: &'static str },
    Choice(Options, &'static str),
}

pub struct Control {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: Kind,
}

const fn check(id: &'static str, label: &'static str, on: bool) -> Control {
    Control { id, label, kind: Kind::Check(on) }
}

const fn choice(id: &'static str, label: &'static str, options: Options, start: &'static str) -> Control {
    Control { id, label, kind: Kind::Choice(options, start) }
}

/// A slider from `min` to `max`.
const fn slider(
    id: &'static str,
    label: &'static str,
    (min, max, step): (f32, f32, f32),
    start: f32,
    unit: &'static str,
) -> Control {
    Control { id, label, kind: Kind::Slider { min, max, step, start, unit } }
}

const DETECTORS: Options =
    &[("peak", "Peak"), ("rosenfell", "Rosenfell"), ("average", "Average"), ("sample", "Sample"), ("rms", "RMS")];
const AVERAGINGS: Options =
    &[("none", "None"), ("recursive", "Recursive"), ("window", "Time window"), ("log", "Log recursive")];
const PALETTES: Options = &[
    ("enhanced", "Enhanced"),
    ("spectran", "Spectran"),
    ("gray", "Black and white"),
    ("sea", "Sea"),
    ("fire", "Fire"),
    ("green", "Green"),
];
const SIZES: Options =
    &[("1024", "1024"), ("2048", "2048"), ("4096", "4096"), ("8192", "8192"), ("16384", "16384"), ("32768", "32768")];
const WINDOWS: Options = &[
    ("rectangular", "Rectangular"),
    ("blackman-harris-4", "Blackman-Harris 4T"),
    ("hann", "Hann"),
    ("flat-top", "Flat-top"),
    ("hamming", "Hamming"),
    ("kaiser", "Kaiser"),
    ("blackman-harris-7", "Blackman-Harris 7T"),
];
const FILTERS: Options = &[
    ("250", "250 Hz"),
    ("500", "500 Hz"),
    ("1000", "1 kHz"),
    ("1800", "1.8 kHz"),
    ("2400", "2.4 kHz"),
    ("2700", "2.7 kHz"),
    ("3000", "3 kHz"),
    ("6000", "6 kHz"),
];
const MODES: Options = &[("lsb", "LSB"), ("usb", "USB"), ("cw", "CW"), ("am", "AM"), ("digu", "DIGU")];
const LAYOUTS: Options = &[("panafall", "Panafall"), ("panadapter", "Panadapter"), ("waterfall", "Waterfall")];

/// The Setup panel's sections.
pub const SETUP: [(&str, &[Control]); 7] = [
    (
        "Panadapter",
        &[
            choice("pan-detector", "Detector", DETECTORS, "peak"),
            choice("pan-averaging", "Averaging", AVERAGINGS, "log"),
            slider("pan-time", "Time", (0.0, 1000.0, 10.0), 120.0, " ms"),
            slider("line-width", "Line width", (0.5, 5.0, 0.5), 1.0, " px"),
            check("pan-fill", "Fill", true),
            check("pan-gradient", "Color by level", false),
        ],
    ),
    (
        "Active peak hold",
        &[
            check("peaks", "Show peaks", true),
            check("peak-fill", "Fill to the peaks", false),
            slider("peak-hold", "Hold", (0.0, 10_000.0, 100.0), 100.0, " ms"),
            slider("peak-drop", "Drop", (0.0, 60.0, 1.0), 6.0, " dB/s"),
        ],
    ),
    (
        "Peak blobs",
        &[
            check("blobs", "Show blobs", true),
            check("blob-filter", "Only inside the filter", false),
            slider("blob-count", "Most", (1.0, 20.0, 1.0), 3.0, ""),
            check("blob-held", "Hold", true),
            slider("blob-hold", "Hold for", (500.0, 5000.0, 100.0), 2000.0, " ms"),
            check("blob-falls", "Drop after the hold", true),
            slider("blob-drop", "Drop", (0.0, 60.0, 1.0), 6.0, " dB/s"),
        ],
    ),
    (
        "Waterfall",
        &[
            slider("wf-period", "Update every", (1.0, 60.0, 1.0), 6.0, " frames"),
            choice("wf-detector", "Detector", DETECTORS.split_at(4).0, "peak"),
            choice("wf-averaging", "Averaging", AVERAGINGS, "log"),
            slider("wf-time", "Time", (0.0, 1000.0, 10.0), 120.0, " ms"),
            choice("palette", "Colors", PALETTES, "enhanced"),
            check("wf-agc", "AGC for the low level", true),
            check("wf-noise", "AGC from the noise floor", true),
            slider("wf-offset", "AGC offset", (-60.0, 60.0, 1.0), 0.0, " dB"),
            slider("wf-high", "High level", (-100.0, -20.0, 1.0), -60.0, " dBm"),
            slider("wf-low", "Low level", (-150.0, -80.0, 1.0), -120.0, " dBm"),
            check("wf-as-grid", "Use the grid's levels", false),
            check("wf-filter", "Show filter", true),
            check("wf-marker", "Show tuned line", true),
        ],
    ),
    (
        "Grid and noise floor",
        &[
            check("grid", "Show grid", true),
            slider("grid-max", "Top", (-100.0, 0.0, 5.0), -45.0, " dBm"),
            slider("grid-min", "Bottom", (-160.0, -90.0, 5.0), -125.0, " dBm"),
            slider("grid-step", "Step", (2.0, 20.0, 1.0), 10.0, " dB"),
            check("nf", "Show noise floor", true),
            check("nf-follow", "Bottom follows noise floor", false),
            slider("nf-offset", "Below it by", (0.0, 30.0, 1.0), 5.0, " dB"),
            check("nf-delta", "Move the top with it", false),
        ],
    ),
    ("FFT", &[choice("fft", "Size", SIZES, "4096"), choice("window", "Window", WINDOWS, "blackman-harris-4")]),
    ("Apple Watch", &[check("share", "Share with Apple Watch", false)]),
];

/// Those on the faceplate.
pub const FACEPLATE: [Control; 3] = [
    choice("mode", "Mode", MODES, "cw"),
    choice("filter", "Filter", FILTERS, "500"),
    choice("layout", "Display", LAYOUTS, "panafall"),
];

fn all() -> impl Iterator<Item = &'static Control> {
    SETUP.iter().flat_map(|section| section.1).chain(&FACEPLATE)
}

fn control(id: &str) -> Option<&'static Control> {
    all().find(|control| control.id == id)
}

/// The values a choice has, or none for other controls.
pub fn options(id: &str) -> Options {
    match control(id) {
        Some(Control { kind: Kind::Choice(options, _), .. }) => options,
        _ => &[],
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Value {
    On(bool),
    Number(f32),
    Choice(&'static str),
}

/// What every control is set to.
#[derive(Clone, Debug, PartialEq)]
pub struct Controls(BTreeMap<&'static str, Value>);

impl Default for Controls {
    fn default() -> Controls {
        let start = |control: &Control| match control.kind {
            Kind::Check(on) => Value::On(on),
            Kind::Slider { start, .. } => Value::Number(start),
            Kind::Choice(_, start) => Value::Choice(start),
        };
        Controls(all().map(|control| (control.id, start(control))).collect())
    }
}

impl Controls {
    pub fn on(&self, id: &str) -> bool {
        self.0.get(id) == Some(&Value::On(true))
    }

    /// A slider's number, or that of a choice of numbers.
    pub fn number(&self, id: &str) -> f32 {
        match self.0.get(id) {
            Some(Value::Number(number)) => *number,
            Some(Value::Choice(value)) => value.parse().unwrap_or(0.0),
            _ => 0.0,
        }
    }

    pub fn choice(&self, id: &str) -> &'static str {
        if let Some(Value::Choice(value)) = self.0.get(id) { value } else { "" }
    }

    /// Sets a control from text, as in the settings file. Names and values that mean nothing, as from another version,
    /// change nothing.
    pub fn set(&mut self, id: &str, text: &str) {
        let Some(control) = control(id) else { return };
        let value = match control.kind {
            Kind::Check(_) => Value::On(text == "on"),
            Kind::Slider { min, max, step, .. } => {
                let Some(number) = text.parse::<f32>().ok().filter(|n| n.is_finite()) else { return };
                Value::Number((min + ((number - min) / step).round() * step).clamp(min, max))
            }
            Kind::Choice(options, _) => {
                let Some(option) = options.iter().find(|option| option.0 == text) else { return };
                Value::Choice(option.0)
            }
        };
        self.0.insert(control.id, value);
    }

    pub fn toggle(&mut self, id: &str) {
        let text = if self.on(id) { "off" } else { "on" };
        self.set(id, text);
    }

    /// A line for each control.
    pub fn save(&self) -> String {
        let text = |value: &Value| match value {
            Value::On(on) => String::from(if *on { "on" } else { "off" }),
            Value::Number(number) => number.to_string(),
            Value::Choice(value) => String::from(*value),
        };
        self.0.iter().map(|(id, value)| format!("{id} {}\n", text(value))).collect()
    }

    pub fn load(&mut self, text: &str) {
        for (id, value) in store::pairs(text) {
            self.set(id, value);
        }
    }
}

/// How the receiver's set, and how what it hears is shown.
pub struct Settings {
    pub receiver: Config,

    pub pan_detector: Detector,
    pub fill: bool,
    /// Fill with the palette's colors by level.
    pub gradient: bool,
    pub thickness: f32,

    pub show_grid: bool,
    pub grid: Levels,
    pub grid_step: f32,
    pub show_noise: bool,
    /// Keep the grid's floor this far under the noise floor.
    pub follow_noise: Option<f32>,
    /// And its ceiling as far above that as it was set.
    pub keep_range: bool,

    pub show_peaks: bool,
    pub fill_peaks: bool,
    pub show_blobs: bool,
    pub blobs_in_filter: bool,
    pub blobs: Holding,

    pub fall_detector: Detector,
    pub agc: bool,
    pub agc_offset: f32,
    /// Between the grid's levels, whatever the rest says.
    pub fall_as_grid: bool,
    pub fall: Levels,
    pub palette: Palette,
    pub filter_on_fall: bool,
    pub marker_on_fall: bool,

    /// Serve the waterfall to a watch on the local network.
    pub share: bool,
}

impl Settings {
    pub fn read(controls: &Controls) -> Settings {
        let (on, number, choice) = (|id| controls.on(id), |id| controls.number(id), |id| controls.choice(id));
        let ms = |id| number(id) / 1e3;
        let smoothing = |averaging, time| Smoothing { averaging: Averaging::named(choice(averaging)), time: ms(time) };
        Settings {
            receiver: Config {
                fft: number("fft") as usize,
                window: choice("window").to_string(),
                panadapter: smoothing("pan-averaging", "pan-time"),
                waterfall: smoothing("wf-averaging", "wf-time"),
                peak_hold: ms("peak-hold"),
                peak_drop: number("peak-drop"),
                period: number("wf-period") / FPS,
                agc_from_noise: on("wf-noise"),
                mode: Mode::named(choice("mode")),
                filter: f64::from(number("filter")),
            },

            pan_detector: Detector::named(choice("pan-detector")),
            fill: on("pan-fill"),
            gradient: on("pan-gradient"),
            thickness: number("line-width"),

            show_grid: on("grid"),
            grid: Levels { floor: number("grid-min"), ceiling: number("grid-max") },
            grid_step: number("grid-step"),
            show_noise: on("nf"),
            follow_noise: on("nf-follow").then(|| number("nf-offset")),
            keep_range: on("nf-delta"),

            show_peaks: on("peaks"),
            fill_peaks: on("peak-fill"),
            show_blobs: on("blobs"),
            blobs_in_filter: on("blob-filter"),
            blobs: Holding {
                count: number("blob-count") as usize,
                hold: if on("blob-held") { ms("blob-hold") } else { 0.0 },
                drop: on("blob-falls").then(|| number("blob-drop")),
            },

            fall_detector: Detector::named(choice("wf-detector")),
            agc: on("wf-agc"),
            agc_offset: number("wf-offset"),
            fall_as_grid: on("wf-as-grid"),
            fall: Levels { floor: number("wf-low"), ceiling: number("wf-high") },
            palette: Palette::named(choice("palette")),
            filter_on_fall: on("wf-filter"),
            marker_on_fall: on("wf-marker"),
            share: on("share"),
        }
    }

    /// The levels a waterfall row is colored between, where `low` is what the AGC had as it came.
    pub fn fall_levels(&self, noise: Option<f32>, low: f32) -> Levels {
        if self.fall_as_grid {
            self.levels(noise)
        } else if self.agc {
            Levels { floor: low - self.agc_offset, ceiling: self.fall.ceiling }
        } else {
            self.fall
        }
    }

    /// The levels at the panadapter's bottom and top, with the noise floor at `noise`.
    pub fn levels(&self, noise: Option<f32>) -> Levels {
        let (Some(under), Some(noise)) = (self.follow_noise, noise) else { return self.grid };
        // By whole decibels, so that it isn't always creeping.
        let floor = (noise - under).round();
        let ceiling = if self.keep_range { floor + self.grid.ceiling - self.grid.floor } else { self.grid.ceiling };
        Levels { floor, ceiling }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_control_has_its_own_name_and_a_start_it_can_be_set_to() {
        let controls = Controls::default();
        assert_eq!(controls.0.len(), all().count());
        let mut again = Controls::default();
        again.load(&controls.save());
        assert_eq!(again, controls);
    }

    #[test]
    fn values_that_mean_nothing_change_nothing() {
        let mut controls = Controls::default();
        controls.load("fft 7\npalette mauve\nwf-period x\nwf-time NaN\nnothing 3\n");
        assert_eq!(controls, Controls::default());
        controls.set("wf-period", "9000");
        assert_eq!(controls.number("wf-period"), 60.0);
    }
}
