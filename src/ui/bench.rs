//! The bench: where on the band to look, and how.

use super::parts::{button, faded, legend, picker, slider, strip};
use crate::app::App;
use rune::{Align, El, col, el, row};
use sdr_engine::{MIN_SPAN, SAMPLE_RATE, View};

/// A part of the band to go to. Frequencies are in hertz.
pub struct Preset {
    key: &'static str,
    name: &'static str,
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
pub const PRESETS: [Preset; 5] = [
    Preset { key: "go-all", name: "Whole band", tuned: 14_100_000.0, center: 14_100_000.0, span: SAMPLE_RATE, mode: "cw", filter: "500" },
    Preset { key: "go-cw", name: "Morse", tuned: 14_025_000.0, center: 14_027_000.0, span: 40_000.0, mode: "cw", filter: "500" },
    Preset { key: "go-ft8", name: "FT8", tuned: 14_074_000.0, center: 14_075_500.0, span: 6_000.0, mode: "digu", filter: "3000" },
    Preset { key: "go-rtty", name: "Teletype", tuned: 14_085_000.0, center: 14_085_000.0, span: 6_000.0, mode: "digu", filter: "500" },
    Preset { key: "go-voice", name: "Voice", tuned: 14_150_000.0, center: 14_160_000.0, span: 40_000.0, mode: "usb", filter: "2700" },
];

pub fn view(app: &App) -> El {
    let presets = PRESETS.iter().map(|preset| (preset.key, preset.name, false, |app: &mut App| app.go(preset)));
    let pause = if app.paused { "Resume" } else { "Pause" };
    let places = row()
        .gap(14.0)
        .items_center()
        .child(strip("Go to", presets.collect()))
        .child(el().grow(1.0))
        .child(button("pause", pause, false, |app| app.paused = !app.paused).w(80.0))
        .child(
            button("setup", "Setup", app.setup_open, |app| app.setup_open = !app.setup_open).expanded(app.setup_open),
        );

    let labeled = |words: &str, slider: El| row().grow(1.0).gap(10.0).items_center().child(legend(words)).child(slider);
    let (zoom, pan) = sliders(app.view);
    let looks = row()
        .gap(14.0)
        .items_center()
        .child(labeled("Zoom", slider("zoom", "Zoom", zoom, 0.01, |app, part| app.look(zoomed(app.view, part)))))
        .child(faded(&format!("{:.1} kHz", app.view.span / 1e3)).key("span").w(68.0).align(Align::End))
        .child(labeled("Pan", slider("pan", "Pan", pan, 0.01, |app, part| app.look(panned(app.view, part)))))
        .child(button("center", "Center", false, App::center))
        .child(picker(app, "layout", "Display").w(122.0));
    col().key("bench").grow(1.0).min_w(520.0).gap(16.0).child(places).child(looks)
}

/// Where the zoom and pan sliders are for `view`, from 0 to 1.
fn sliders(view: View) -> (f64, f64) {
    let zoom = (view.span / SAMPLE_RATE).ln() / (MIN_SPAN / SAMPLE_RATE).ln();
    let room = SAMPLE_RATE - view.span;
    (zoom, if room > 1.0 { (view.low - View::ALL.low) / room } else { 0.5 })
}

fn zoomed(view: View, part: f64) -> View {
    View::around(view.freq(0.5), SAMPLE_RATE * (MIN_SPAN / SAMPLE_RATE).powf(part))
}

fn panned(view: View, part: f64) -> View {
    View::around(View::ALL.low + view.span / 2.0 + part * (SAMPLE_RATE - view.span), view.span)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zoom_and_pan_sliders_reach_both_ends() {
        let view = zoomed(View::ALL, 1.0);
        assert!((view.span - MIN_SPAN).abs() < 1.0, "{view:?}");
        assert!((panned(view, 0.0).low - View::ALL.low).abs() < 1.0);
        assert!((panned(view, 1.0).freq(1.0) - View::ALL.freq(1.0)).abs() < 1.0);
        let (zoom, pan) = sliders(panned(view, 0.25));
        assert!((zoom - 1.0).abs() < 1e-6 && (pan - 0.25).abs() < 1e-6, "{zoom} {pan}");
    }
}
