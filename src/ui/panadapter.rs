//! The panadapter: the trace over its picture, with its levels, the noise floor and the strongest stations.

use super::embers::Embers;
use super::graph::Graph;
use super::{Settings, fill, find, inside, labels, place, rect, show, write};
use ruin::image::Image;
use ruin::{Document, NodeId};
use sdr_engine::{Blobs, Detector, Receiver, View};
use std::sync::Arc;

/// The graph's size, stretched to fit the page.
const SIZE: (usize, usize) = (1400, 340);

pub struct Panadapter {
    pub node: NodeId,
    marker: NodeId,
    filter: NodeId,
    levels: Vec<NodeId>,
    noise: NodeId,
    noise_text: NodeId,
    labels: Vec<NodeId>,
    pub blobs: Blobs,
    embers: Embers,
}

impl Panadapter {
    pub fn find(doc: &mut Document) -> Result<Panadapter, String> {
        let summit = Image::decode(include_bytes!("summit.jpg")).map_err(|e| e.to_string())?;
        doc.set_image("app://summit", Arc::new(summit));
        Ok(Panadapter {
            node: find(doc, "panadapter")?,
            marker: find(doc, "marker")?,
            filter: find(doc, "passband")?,
            levels: labels(doc, "levels", "db", 12)?,
            noise: find(doc, "noise")?,
            noise_text: find(doc, "noise-text")?,
            labels: labels(doc, "blobs-shown", "blob", 20)?,
            blobs: Blobs::default(),
            embers: Embers::new(),
        })
    }

    /// Lets `passed` seconds go by, of which the radio was heard for `heard`.
    pub fn advance(&mut self, receiver: &Receiver, settings: &Settings, view: View, passed: f32, heard: f32) {
        self.embers.drift(passed);
        if heard == 0.0 || receiver.line().is_empty() {
            return;
        }
        if !settings.show_blobs {
            self.blobs.0.clear();
            return;
        }
        let (low, high) = receiver.passband();
        let freq = |x: usize| view.freq((x as f64 + 0.5) / SIZE.0 as f64);
        let mut columns = columns(receiver.line(), view, Detector::Peak);
        if settings.blobs_in_filter {
            for (x, db) in columns.iter_mut().enumerate() {
                if !(low..=high).contains(&freq(x)) {
                    *db = f32::MIN / 2.0;
                }
            }
        }
        self.blobs.push(&columns, freq, heard, settings.blobs);
    }

    /// Draws what changes from frame to frame. `ticks` are the frequencies that have a line.
    pub fn draw(&self, doc: &mut Document, receiver: &Receiver, settings: &Settings, view: View, ticks: &[f64]) {
        if receiver.line().is_empty() {
            return;
        }
        let levels = settings.levels(receiver.noise());
        let noise = receiver.noise().filter(|_| settings.show_noise);
        let peaks = settings.show_peaks.then(|| columns(receiver.peaks(), view, settings.pan_detector));
        let mut picture = Graph {
            line: &columns(receiver.line(), view, settings.pan_detector),
            peaks: peaks.as_deref(),
            noise,
            levels,
            grid: settings.show_grid.then(|| (settings.grid_step, ticks.iter().map(|&f| view.x(f)).collect())),
            palette: &settings.palette,
            fill: settings.fill,
            gradient: settings.gradient,
            fill_peaks: settings.fill_peaks,
            thickness: settings.thickness,
        }
        .draw(SIZE.1);
        let shown = rect(doc, self.node);
        self.embers.draw(&mut picture, SIZE.0, (shown.w / SIZE.0 as f32, shown.h.max(1.0) / SIZE.1 as f32));
        show(doc, "app://graph", SIZE, picture);

        // How far down a level is, from 0 to 1.
        let down = |db: f32| f64::from(1.0 - levels.level(db));
        // Every other line's level, or fewer, where there are more than there are labels.
        let every = levels.steps(settings.grid_step).count().div_ceil(self.levels.len()).max(1);
        let steps = levels.steps(settings.grid_step).step_by(every).filter(|_| settings.show_grid);
        fill(doc, &self.levels, steps, |doc, label, db| {
            write(doc, label, &format!("{db:.0}"));
            place(doc, label, &[("top", down(db))]);
        });
        fill(doc, &[self.noise], noise, |doc, node, db| {
            write(doc, self.noise_text, &format!("Noise {db:.0} dBm"));
            place(doc, node, &[("top", down(db))]);
        });
        let blobs = self.blobs.0.iter().filter(|b| (0.0..=1.0).contains(&view.x(b.freq)));
        fill(doc, &self.labels, blobs, |doc, label, blob| {
            write(doc, label, &format!("{:.0}", blob.db));
            place(doc, label, &[("left", view.x(blob.freq)), ("top", down(blob.db))]);
        });
    }

    /// Moves the tuned line and the filter.
    pub fn mark(&self, doc: &mut Document, receiver: &Receiver, view: View) {
        mark(doc, receiver, view, self.marker, self.filter);
    }

    /// The level at a place on the page, if it's in the panadapter.
    pub fn reading(
        &self,
        doc: &Document,
        receiver: &Receiver,
        settings: &Settings,
        (x, y): (f32, f32),
    ) -> Option<String> {
        let shown = rect(doc, self.node);
        let levels = settings.levels(receiver.noise());
        let db = levels.ceiling - (y - shown.y) / shown.h * (levels.ceiling - levels.floor);
        inside(shown, x, y).then(|| format!("{db:.0} dBm"))
    }
}

/// The part of `row` in view, as wide as the graph.
fn columns(row: &[f32], view: View, detector: Detector) -> Vec<f32> {
    let mut columns = vec![0.0; SIZE.0];
    view.columns(row, detector, &mut columns);
    columns
}

/// Puts `marker` where the receiver's tuned, and `filter` over what it lets through.
pub fn mark(doc: &mut Document, receiver: &Receiver, view: View, marker: NodeId, filter: NodeId) {
    let (low, high) = receiver.passband();
    place(doc, marker, &[("left", view.x(receiver.tuned()))]);
    place(doc, filter, &[("left", view.x(low)), ("width", (high - low) / view.span)]);
}
