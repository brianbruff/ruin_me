//! The Setup panel, and what it and the other controls are set to.

use super::color::{Levels, Palette};
use super::find;
use ruin::{Document, NodeId};
use sdr_engine::{Averaging, Config, Detector, Holding, Mode, Smoothing};

/// Frames a second the waterfall's period is counted in, as in Thetis.
const FPS: f32 = 60.0;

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

pub struct Setup {
    pub node: NodeId,
    pub reset: NodeId,
}

impl Setup {
    pub fn find(doc: &Document) -> Result<Setup, String> {
        Ok(Setup { node: find(doc, "panel")?, reset: find(doc, "reset")? })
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
        let smoothing = |averaging: &str, time: &str| -> Result<Smoothing, String> {
            Ok(Smoothing { averaging: Averaging::named(&text(averaging)?), time: ms(time)? })
        };
        Ok(Settings {
            receiver: Config {
                fft: number("fft")? as usize,
                window: text("window")?,
                panadapter: smoothing("pan-averaging", "pan-time")?,
                waterfall: smoothing("wf-averaging", "wf-time")?,
                peak_hold: ms("peak-hold")?,
                peak_drop: number("peak-drop")?,
                period: number("wf-period")? / FPS,
                agc_from_noise: on("wf-noise")?,
                mode: Mode::named(&text("mode")?),
                filter: f64::from(number("filter")?),
            },

            pan_detector: Detector::named(&text("pan-detector")?),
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
            show_blobs: on("blobs")?,
            blobs_in_filter: on("blob-filter")?,
            blobs: Holding {
                count: number("blob-count")? as usize,
                hold: if on("blob-held")? { ms("blob-hold")? } else { 0.0 },
                drop: if on("blob-falls")? { Some(number("blob-drop")?) } else { None },
            },

            fall_detector: Detector::named(&text("wf-detector")?),
            agc: on("wf-agc")?,
            agc_offset: number("wf-offset")?,
            fall_as_grid: on("wf-as-grid")?,
            fall: Levels { floor: number("wf-low")?, ceiling: number("wf-high")? },
            palette: Palette::named(&text("palette")?),
            filter_on_fall: on("wf-filter")?,
            marker_on_fall: on("wf-marker")?,
        })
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

/// What each of the page's controls is set to, a line for each. Zoom and pan aren't there: they follow the view.
pub fn controls(doc: &Document) -> String {
    let tree = doc.tree();
    let line = |node: NodeId| {
        let id = doc.attr(node, "id").filter(|id| !["zoom", "pan"].contains(id))?;
        let value = match doc.checked(node) {
            Some(on) => {
                if on {
                    "on"
                } else {
                    "off"
                }
            }
            None => doc.value(node)?,
        };
        Some(format!("{id} {value}\n"))
    };
    tree.descendants(tree.root()).filter_map(line).collect()
}
