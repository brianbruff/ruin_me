//! What the Setup panel sets, read from its controls.

use crate::blobs::Holding;
use crate::trace::Averaging;
use crate::view::{Detector, Levels, Palette};
use ruin::{Document, NodeId};

/// Frames a second the waterfall's period is counted in, as in Thetis.
pub const FPS: f32 = 60.0;

/// The page's sliders, each with the unit written after its value in the element `<id>-v`.
const SLIDERS: [(&str, &str); 16] = [
    ("grid-max", " dBm"),
    ("grid-min", " dBm"),
    ("grid-step", " dB"),
    ("nf-offset", " dB"),
    ("pan-time", " ms"),
    ("line-width", " px"),
    ("peak-hold", " ms"),
    ("peak-drop", " dB/s"),
    ("blob-count", ""),
    ("blob-hold", " ms"),
    ("blob-drop", " dB/s"),
    ("wf-period", " frames"),
    ("wf-time", " ms"),
    ("wf-high", " dBm"),
    ("wf-low", " dBm"),
    ("wf-offset", " dB"),
];

pub struct Settings {
    pub fft: usize,
    pub window: String,

    pub pan_detector: Detector,
    pub pan_averaging: Averaging,
    /// In seconds, as all times here are.
    pub pan_time: f32,
    pub fill: bool,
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
    pub peak_hold: f32,
    pub peak_drop: f32,
    pub show_blobs: bool,
    pub blobs_in_filter: bool,
    pub blobs: Holding,

    pub fall_detector: Detector,
    pub fall_averaging: Averaging,
    pub fall_time: f32,
    /// Seconds from one row to the next.
    pub period: f32,
    pub agc: bool,
    pub agc_from_noise: bool,
    pub agc_offset: f32,
    /// Between the grid's levels, whatever the rest says.
    pub fall_as_grid: bool,
    pub fall: Levels,
    pub palette: Palette,
    pub filter_on_fall: bool,
    pub marker_on_fall: bool,

    pub mode: Mode,
    pub filter: f64,
}

impl Settings {
    /// Reads the page's controls, and writes the sliders' values out beside them. An error names what's missing.
    pub fn read(doc: &mut Document) -> Result<Settings, String> {
        for (id, unit) in SLIDERS {
            if let (Ok(slider), Some(text)) = (find(doc, id), doc.element_by_id(&format!("{id}-v"))) {
                let value = doc.value(slider).unwrap_or_default().to_string();
                doc.set_text(text, &format!("{value}{unit}"));
            }
        }
        let doc = &*doc;
        let text = |id: &str| find(doc, id).map(|node| doc.value(node).unwrap_or_default().to_string());
        let on = |id: &str| find(doc, id).map(|node| doc.checked(node) == Some(true));
        let number = |id: &str| text(id)?.parse::<f32>().map_err(|e| format!("#{id}: {e}"));
        let ms = |id: &str| number(id).map(|n| n / 1e3);
        Ok(Settings {
            fft: number("fft")? as usize,
            window: text("window")?,

            pan_detector: Detector::named(&text("pan-detector")?),
            pan_averaging: averaging(&text("pan-averaging")?),
            pan_time: ms("pan-time")?,
            fill: on("pan-fill")?,
            gradient: on("pan-gradient")?,
            thickness: number("line-width")?,

            show_grid: on("grid")?,
            grid: Levels { floor: number("grid-min")?, ceiling: number("grid-max")? },
            grid_step: number("grid-step")?,
            show_noise: on("nf")?,
            follow_noise: if on("nf-follow")? { Some(number("nf-offset")?) } else { None },
            keep_range: on("nf-delta")?,

            show_peaks: on("peaks")?,
            fill_peaks: on("peak-fill")?,
            peak_hold: ms("peak-hold")?,
            peak_drop: number("peak-drop")?,
            show_blobs: on("blobs")?,
            blobs_in_filter: on("blob-filter")?,
            blobs: Holding {
                count: number("blob-count")? as usize,
                hold: if on("blob-held")? { ms("blob-hold")? } else { 0.0 },
                drop: if on("blob-falls")? { Some(number("blob-drop")?) } else { None },
            },

            fall_detector: Detector::named(&text("wf-detector")?),
            fall_averaging: averaging(&text("wf-averaging")?),
            fall_time: ms("wf-time")?,
            period: number("wf-period")? / FPS,
            agc: on("wf-agc")?,
            agc_from_noise: on("wf-noise")?,
            agc_offset: number("wf-offset")?,
            fall_as_grid: on("wf-as-grid")?,
            fall: Levels { floor: number("wf-low")?, ceiling: number("wf-high")? },
            palette: Palette::named(&text("palette")?),
            filter_on_fall: on("wf-filter")?,
            marker_on_fall: on("wf-marker")?,

            mode: Mode::named(&text("mode")?),
            filter: f64::from(number("filter")?),
        })
    }
}

pub fn find(doc: &Document, id: &str) -> Result<NodeId, String> {
    doc.element_by_id(id).ok_or_else(|| format!("the page has no #{id}"))
}

fn averaging(name: &str) -> Averaging {
    match name {
        "none" => Averaging::None,
        "recursive" => Averaging::Recursive,
        "window" => Averaging::Window,
        _ => Averaging::LogRecursive,
    }
}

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
    fn named(name: &str) -> Mode {
        match name {
            "lsb" => Mode::Lower,
            "cw" | "am" => Mode::Both,
            _ => Mode::Upper,
        }
    }

    /// The edges of a filter `width` hertz wide, from the frequency tuned.
    pub fn edges(self, width: f64) -> (f64, f64) {
        match self {
            Mode::Upper => (0.0, width),
            Mode::Lower => (-width, 0.0),
            Mode::Both => (-width / 2.0, width / 2.0),
        }
    }
}

/// A level as an S-meter shows it on HF: S9 is -73 dBm, and each S-unit 6 dB.
pub fn s_units(dbm: f32) -> String {
    let over = dbm + 73.0;
    if over >= 5.0 {
        format!("S9+{:.0}", (over / 10.0).round().max(1.0) * 10.0)
    } else {
        format!("S{:.0}", (9.0 + over / 6.0).round().clamp(0.0, 9.0))
    }
}

/// How far the S-meter's needle turns for a level, in degrees from upright. Its scale has S0 to S9 on a little more
/// than half, and the 60 dB over S9 on the rest, as in the page.
pub fn needle(dbm: f32) -> f32 {
    let over = dbm + 73.0;
    let part = if over <= 0.0 { 0.56 * (1.0 + over / 54.0) } else { 0.56 + 0.44 * over / 60.0 };
    // It rests a little under the scale, and stops a little past it.
    (part * 82.0 - 41.0).clamp(-43.0, 43.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s_units_are_the_usual_ones() {
        let shown = [-127.0, -121.0, -79.0, -73.0, -63.0, -53.0].map(s_units);
        assert_eq!(shown, ["S0", "S1", "S8", "S9", "S9+10", "S9+20"]);
    }

    #[test]
    fn the_needle_points_at_its_scale() {
        assert_eq!([-127.0, -13.0].map(needle), [-41.0, 41.0]);
        assert!((needle(-73.0) - 4.92).abs() < 0.01);
        assert_eq!([-200.0, 20.0].map(needle), [-43.0, 43.0]);
    }

    #[test]
    fn filters_are_on_their_modes_side() {
        assert_eq!(Mode::named("usb").edges(2700.0), (0.0, 2700.0));
        assert_eq!(Mode::named("lsb").edges(2700.0), (-2700.0, 0.0));
        assert_eq!(Mode::named("cw").edges(500.0), (-250.0, 250.0));
    }
}
