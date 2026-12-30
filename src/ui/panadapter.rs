//! The panadapter: the trace over its picture, with its levels, the noise floor and the strongest stations.

use super::embers::Embers;
use super::graph::Graph;
use super::theme::{clear, din, rgb, rgba};
use super::{scope, show};
use crate::app::App;
use crate::controls::Settings;
use rune::{BlendMode, El, Image, ImageCache, Pixels, Waker, el, text};
use sdr_engine::{Blobs, Detector, Receiver, View};
use std::f64::consts::TAU;

/// The graph's size, stretched to fit the window.
const SIZE: (usize, usize) = (1400, 340);
/// The most levels to label.
const LABELS: usize = 12;
/// The picture's width for its height.
const SHAPE: f32 = 2.079;

pub struct Panadapter {
    /// The picture, once it's decoded.
    summit: Option<Image>,
    graph: Pixels,
    pub blobs: Blobs,
    embers: Embers,
}

impl Panadapter {
    pub fn new() -> Panadapter {
        Panadapter { summit: None, graph: Pixels::new(), blobs: Blobs::default(), embers: Embers::new() }
    }

    /// Decodes the picture on another thread, which calls `waker` when it's done.
    pub fn load(&mut self, waker: Waker) {
        self.summit = Some(ImageCache::new(waker).load(&include_bytes!("summit.jpg")[..]));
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

    /// Draws the graph and the embers behind it, for a panadapter that's this large.
    pub fn paint(&self, receiver: &Receiver, settings: &Settings, view: View, [width, height]: [f32; 2]) {
        if receiver.line().is_empty() {
            return;
        }
        let peaks = settings.show_peaks.then(|| columns(receiver.peaks(), view, settings.pan_detector));
        let upright = || scope::ticks(view, width).into_iter().map(|freq| view.x(freq)).collect();
        let mut picture = Graph {
            line: &columns(receiver.line(), view, settings.pan_detector),
            peaks: peaks.as_deref(),
            noise: receiver.noise().filter(|_| settings.show_noise),
            levels: settings.levels(receiver.noise()),
            grid: settings.show_grid.then(|| (settings.grid_step, upright())),
            palette: &settings.palette,
            fill: settings.fill,
            gradient: settings.gradient,
            fill_peaks: settings.fill_peaks,
            thickness: settings.thickness,
        }
        .draw(SIZE.1);
        self.embers.draw(&mut picture, SIZE.0, (width / SIZE.0 as f32, height.max(1.0) / SIZE.1 as f32));
        show(&self.graph, SIZE, picture);
    }
}

pub fn view(app: &App, height: f32, still: bool) -> El {
    let (settings, receiver) = (&app.settings, &app.receiver);
    let levels = settings.levels(receiver.noise());
    let down = |db: f32| (1.0 - levels.level(db)) * height;
    let quiet = |words: String| text(words).font(din(12.0)).color(rgba(0xff_f0d6, 0.62)).nowrap().inert();

    let mut panadapter = el()
        .key("panadapter")
        .w_full()
        .h(height)
        .clip_soft(0.0)
        .fill(rgb(0x14_0a05))
        .inert()
        .child(scene(app, height, still))
        .children(scope::marks(app, true, false))
        .child(el().key("graph").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).pixels(&app.panadapter.graph));
    if settings.show_grid {
        // Every line's level, or fewer, where there are more than there's room for.
        let every = levels.steps(settings.grid_step).count().div_ceil(LABELS).max(1);
        let label = |db: f32| quiet(format!("{db:.0}")).key(format!("db{db:.0}")).absolute(14.0, down(db) - 8.0);
        panadapter = panadapter.children(levels.steps(settings.grid_step).step_by(every).map(label));
    }
    if let Some(noise) = receiver.noise().filter(|_| settings.show_noise) {
        let label = quiet(format!("Noise {noise:.0} dBm")).key("noise");
        panadapter = panadapter.child(label.pin(None, Some(down(noise) + 4.0), Some(14.0), None));
    }
    panadapter = panadapter.children(scope::marks(app, false, true));
    for (i, blob) in app.panadapter.blobs.0.iter().enumerate() {
        let across = app.view.x(blob.freq);
        if (0.0..=1.0).contains(&across) {
            let (x, y) = (across as f32 * app.scope[0], down(blob.db));
            let label = text(format!("{:.0}", blob.db)).key(format!("blob-{i}")).font(din(13.0)).color(rgb(0xff_f6e2));
            let label = label.text_shadow(0.0, 1.0, 3.0, rgba(0x14_0a04, 0.9));
            let dot = el().key(format!("dot-{i}")).size(4.0, 4.0).radius(2.0).fill(rgb(0xff_f6e2)).inert();
            panadapter = panadapter.child(scope::centered(label, x).mt(y - 23.0)).child(dot.absolute(x - 2.0, y - 2.0));
        }
    }
    panadapter
}

/// The picture covers the panadapter, whatever its shape, with the figure always in it. Its sun glows and fades, and
/// it's dimmed so that the trace stands out from it.
fn scene(app: &App, height: f32, still: bool) -> El {
    let width = app.scope[0].max(height * SHAPE);
    let tall = width / SHAPE;
    let light = if still { 0.5 } else { 0.5 - 0.5 * (app.time.unwrap_or(0.0) * TAU / 7.0).cos() } as f32;
    let glow = [
        (0.0, rgba(0xff_e296, 0.95)),
        (0.23, rgba(0xff_a032, 0.5)),
        (0.59, rgba(0xff_7814, 0.18)),
        (0.96, clear(0xff_7814)),
    ];
    let sun = el()
        .key("sun")
        .absolute(width * 0.694, tall * 0.066)
        .size(width * 0.34, width * 0.34)
        .radial_gradient([0.5, 0.5], width * 0.17, glow)
        .blend_mode(BlendMode::Screen)
        .opacity(0.35 + 0.6 * light)
        .scale(0.9 + 0.25 * light);
    let dim = el()
        .key("dim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .gradient(rgba(0x12_0802, 0.22), rgba(0x12_0802, 0.40));
    let mut scene = el().key("scene").absolute(app.scope[0] - width, (height - tall) * 0.24).size(width, tall);
    if let Some(summit) = &app.panadapter.summit {
        scene = scene.pixels(summit.pixels());
    }
    scene.child(sun).child(dim)
}

/// The part of `row` in view, as wide as the graph.
fn columns(row: &[f32], view: View, detector: Detector) -> Vec<f32> {
    let mut columns = vec![0.0; SIZE.0];
    view.columns(row, detector, &mut columns);
    columns
}
