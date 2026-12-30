//! The bench: where on the band to look, and how.

use super::{find, write};
use ruin::{Document, NodeId};
use sdr_engine::{MIN_SPAN, SAMPLE_RATE, View};

/// A part of the band to go to. Frequencies are in hertz.
pub struct Preset {
    key: &'static str,
    pub tuned: f64,
    /// The middle of what it shows, and how much.
    center: f64,
    span: f64,
    pub mode: &'static str,
    pub filter: &'static str,
}

impl Preset {
    pub fn view(&self) -> View {
        View::around(self.center, self.span)
    }
}

#[rustfmt::skip]
const PRESETS: [Preset; 5] = [
    Preset { key: "go-all", tuned: 14_100_000.0, center: 14_100_000.0, span: SAMPLE_RATE, mode: "cw", filter: "500" },
    Preset { key: "go-cw", tuned: 14_025_000.0, center: 14_027_000.0, span: 40_000.0, mode: "cw", filter: "500" },
    Preset { key: "go-ft8", tuned: 14_074_000.0, center: 14_075_500.0, span: 6_000.0, mode: "digu", filter: "3000" },
    Preset { key: "go-rtty", tuned: 14_085_000.0, center: 14_085_000.0, span: 6_000.0, mode: "digu", filter: "500" },
    Preset { key: "go-voice", tuned: 14_150_000.0, center: 14_160_000.0, span: 40_000.0, mode: "usb", filter: "2700" },
];

pub struct Bench {
    presets: Vec<NodeId>,
    pub pause: NodeId,
    pub setup: NodeId,
    pub center: NodeId,
    pub zoom: NodeId,
    pub pan: NodeId,
    span: NodeId,
    layout: NodeId,
}

impl Bench {
    pub fn find(doc: &Document) -> Result<Bench, String> {
        Ok(Bench {
            presets: PRESETS.iter().map(|p| find(doc, p.key)).collect::<Result<_, _>>()?,
            pause: find(doc, "pause")?,
            setup: find(doc, "setup")?,
            center: find(doc, "center")?,
            zoom: find(doc, "zoom")?,
            pan: find(doc, "pan")?,
            span: find(doc, "span")?,
            layout: find(doc, "layout")?,
        })
    }

    pub fn draw(&self, doc: &mut Document, view: View) {
        write(doc, self.span, &format!("{:.1} kHz", view.span / 1e3));
    }

    /// The preset that the button `node` goes to, if it's one.
    pub fn preset(&self, node: NodeId) -> Option<&'static Preset> {
        self.presets.iter().position(|&button| button == node).map(|i| &PRESETS[i])
    }

    /// `panafall`, or the one display that's shown.
    pub fn layout(&self, doc: &Document) -> String {
        doc.value(self.layout).unwrap_or_default().to_string()
    }

    /// The view that the slider `node`, zoom or pan, moves `view` to.
    pub fn slide(&self, doc: &Document, node: NodeId, view: View) -> View {
        let value = doc.value(node).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) / 100.0;
        if node == self.zoom {
            View::around(view.freq(0.5), SAMPLE_RATE * (MIN_SPAN / SAMPLE_RATE).powf(value))
        } else {
            View::around(View::ALL.low + view.span / 2.0 + value * (SAMPLE_RATE - view.span), view.span)
        }
    }

    /// Moves both sliders to where `view` is.
    pub fn follow(&self, doc: &mut Document, view: View) {
        let zoom = (view.span / SAMPLE_RATE).ln() / (MIN_SPAN / SAMPLE_RATE).ln();
        let room = SAMPLE_RATE - view.span;
        let pan = if room > 1.0 { (view.low - View::ALL.low) / room } else { 0.5 };
        for (node, value) in [(self.zoom, zoom), (self.pan, pan)] {
            doc.set_value(node, &format!("{:.1}", value * 100.0));
        }
    }
}
