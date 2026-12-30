//! The app behind `ui/waterfall.html`: hears its controls, and draws the panadapter and waterfall into it.

use crate::blobs::Blobs;
use crate::carbon;
use crate::embers::Embers;
use crate::radio::{Radio, SAMPLE_RATE};
use crate::settings::{FPS, Settings, find, needle, s_units};
use crate::spectrum::{Analyzer, window};
use crate::store;
use crate::trace::{NoiseFloor, Peaks, Smoother, decibels};
use crate::view::{Detector, Graph, Levels, MIN_SPAN, View, waterfall};
use ruin::image::Image;
use ruin::{Document, EventCursor, EventKind, Key, NodeId, Rect};
use rustfft::num_complex::Complex32;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;

/// The pictures' sizes, stretched to fit the page.
const WATERFALL: (usize, usize) = (1200, 480);
const GRAPH: (usize, usize) = (1400, 340);
/// Seconds the S-meter averages over.
const METER: f32 = 0.4;
/// Seconds after the last change that settings are saved: once for a drag, not for each step of it.
const SAVE_AFTER: f64 = 0.5;
/// Pixels a press moves before it's a drag rather than a click.
const SLOP: f32 = 4.0;

/// The buttons that go to part of the band: what each tunes to, the middle of what it shows and how much, in hertz,
/// and the mode and filter it listens with.
const PRESETS: [(&str, f64, f64, f64, &str, &str); 5] = [
    ("go-all", 14_100_000.0, 14_100_000.0, SAMPLE_RATE, "cw", "500"),
    ("go-cw", 14_025_000.0, 14_027_000.0, 40_000.0, "cw", "500"),
    ("go-ft8", 14_074_000.0, 14_075_500.0, 6_000.0, "digu", "3000"),
    ("go-rtty", 14_085_000.0, 14_085_000.0, 6_000.0, "digu", "500"),
    ("go-voice", 14_150_000.0, 14_160_000.0, 40_000.0, "usb", "2700"),
];

/// The mode keys, and the value of `#mode` that each stands for.
const MODES: [(&str, &str); 5] =
    [("key-lsb", "lsb"), ("key-usb", "usb"), ("key-cw", "cw"), ("key-am", "am"), ("key-digu", "digu")];

/// The elements the app changes.
struct Nodes {
    scope: NodeId,
    panadapter: NodeId,
    fall: NodeId,
    marker: NodeId,
    fall_marker: NodeId,
    filter: NodeId,
    fall_filter: NodeId,
    noise: NodeId,
    noise_text: NodeId,
    cursor: NodeId,
    cursor_text: NodeId,
    ticks: Vec<NodeId>,
    levels: Vec<NodeId>,
    blobs: Vec<NodeId>,
    tuned: NodeId,
    signal: NodeId,
    needle: NodeId,
    span: NodeId,
    setup: NodeId,
    panel: NodeId,
    pause: NodeId,
    center: NodeId,
    reset: NodeId,
    layout: NodeId,
    mode: NodeId,
    filter_width: NodeId,
    zoom: NodeId,
    pan: NodeId,
    presets: Vec<NodeId>,
    modes: Vec<NodeId>,
}

impl Nodes {
    fn find(doc: &Document) -> Result<Nodes, String> {
        let id = |id: &str| find(doc, id);
        let all = |name: &str, count: usize| (0..count).map(|i| id(&format!("{name}{i}"))).collect::<Result<Vec<_>, _>>();
        Ok(Nodes {
            scope: id("scope")?,
            panadapter: id("panadapter")?,
            fall: id("fall")?,
            marker: id("marker")?,
            fall_marker: id("fall-marker")?,
            filter: id("passband")?,
            fall_filter: id("fall-passband")?,
            noise: id("noise")?,
            noise_text: id("noise-text")?,
            cursor: id("cursor")?,
            cursor_text: id("cursor-text")?,
            ticks: all("tick", 12)?,
            levels: all("db", 12)?,
            blobs: all("blob-", 20)?,
            tuned: id("tuned")?,
            signal: id("signal")?,
            needle: id("needle")?,
            span: id("span")?,
            setup: id("setup")?,
            panel: id("panel")?,
            pause: id("pause")?,
            center: id("center")?,
            reset: id("reset")?,
            layout: id("layout")?,
            mode: id("mode")?,
            filter_width: id("filter")?,
            zoom: id("zoom")?,
            pan: id("pan")?,
            modes: MODES.iter().map(|m| id(m.0)).collect::<Result<_, _>>()?,
            presets: PRESETS.iter().map(|p| id(p.0)).collect::<Result<_, _>>()?,
        })
    }
}

struct Press {
    x: f32,
    view: View,
    moved: bool,
}

/// A line of the waterfall.
struct Row {
    /// Decibels for each bin.
    db: Vec<f32>,
    /// What the AGC had as the weakest level then: lines keep the colors they came with.
    low: f32,
}

pub struct App {
    nodes: Nodes,
    settings: Settings,
    events: EventCursor,

    radio: Radio,
    samples: Vec<Complex32>,
    analyzer: Analyzer,
    pan: Smoother,
    fall: Smoother,
    /// The panadapter's averaged trace, in decibels for each bin.
    line: Vec<f32>,
    peaks: Peaks,
    noise: NoiseFloor,
    /// The weakest level in the waterfall lately, for its AGC.
    weakest: Option<f32>,
    blobs: Blobs,
    embers: Embers,
    /// The power the filter lets through, averaged as an S-meter's needle is.
    signal: f32,
    /// Seconds until the waterfall's next row.
    due: f32,
    /// Newest first.
    rows: VecDeque<Row>,

    view: View,
    tuned: f64,
    paused: bool,
    press: Option<Press>,
    last: Option<f64>,
    /// When the signal's level was last written out: any more often and it can't be read.
    metered: f64,
    /// Where settings are kept, if they are.
    file: Option<PathBuf>,
    /// What's in the file, what was set when last looked at, and when that last changed.
    saved: String,
    current: String,
    changed: f64,
    /// The page's controls as it came.
    defaults: String,
    /// When the panadapter was last drawn.
    drawn: f64,
    /// Whether what's in view changed, or there's a new row, so that everything has to be drawn again.
    stale: bool,
}

impl App {
    /// The app for `doc`, or what the page is missing.
    pub fn new(doc: &mut Document) -> Result<App, String> {
        doc.set_event_log(true);
        let settings = Settings::read(doc)?;
        let mut app = App {
            nodes: Nodes::find(doc)?,
            events: EventCursor::default(),
            radio: Radio::new(),
            samples: Vec::new(),
            analyzer: Analyzer::new(settings.fft, window(&settings.window, settings.fft)),
            pan: Smoother::default(),
            fall: Smoother::default(),
            line: Vec::new(),
            peaks: Peaks::default(),
            noise: NoiseFloor::default(),
            weakest: None,
            blobs: Blobs::default(),
            embers: Embers::new(),
            signal: 0.0,
            due: 0.0,
            rows: VecDeque::with_capacity(WATERFALL.1),
            view: View::ALL,
            tuned: 14_100_000.0,
            paused: false,
            press: None,
            last: None,
            metered: f64::MIN,
            file: None,
            saved: String::new(),
            current: String::new(),
            changed: 0.0,
            defaults: controls(doc),
            drawn: f64::MIN,
            stale: true,
            settings,
        };
        let summit = Image::decode(include_bytes!("../ui/summit.jpg")).map_err(|e| e.to_string())?;
        show(doc, "app://carbon", (carbon::TILE, carbon::TILE), carbon::tile());
        doc.set_image("app://summit", Arc::new(summit));
        app.draw(doc);
        Ok(app)
    }

    /// Keeps settings in `file` from now on, and takes up those that are there.
    pub fn keep_in(&mut self, doc: &mut Document, file: PathBuf) {
        match store::load(&file) {
            // Files from before the picture have the old default, a fill in the waterfall's colors, chosen or not.
            Ok(text) if !text.contains("look 2\n") => self.restore(doc, &text.replace("pan-gradient on\n", "")),
            Ok(text) => self.restore(doc, &text),
            // It's there but can't be read: leave it be.
            Err(problem) => return eprintln!("{}: {problem}", file.display()),
        }
        self.saved = self.state(doc);
        self.current = self.saved.clone();
        self.file = Some(file);
    }

    /// Everything that's kept, as text.
    fn state(&self, doc: &Document) -> String {
        format!("look 2\ntuned {}\nlow {}\nspan {}\n{}", self.tuned, self.view.low, self.view.span, controls(doc))
    }

    /// Sets what `text` has. Names and values that mean nothing, as from another version, change nothing.
    fn restore(&mut self, doc: &mut Document, text: &str) {
        let (mut low, mut span) = (self.view.low, self.view.span);
        for (name, value) in store::pairs(text) {
            let number = value.parse::<f64>().ok().filter(|n| n.is_finite());
            match (name, number) {
                ("tuned", Some(n)) => self.tuned = n.clamp(View::ALL.freq(0.0), View::ALL.freq(1.0)),
                ("low", Some(n)) => low = n,
                ("span", Some(n)) => span = n,
                _ => {
                    let Some(node) = doc.element_by_id(name) else { continue };
                    if doc.checked(node).is_some() {
                        doc.set_checked(node, value == "on");
                    } else if doc.range(node).is_none() || number.is_some() {
                        doc.set_value(node, value);
                    }
                }
            }
        }
        self.look(doc, View::around(low + span / 2.0, span));
        self.configure(doc);
    }

    /// Saves settings that changed: a little after they last did, or `now`.
    pub fn save(&mut self, doc: &Document, now: bool) {
        let Some(file) = &self.file else { return };
        let time = self.last.unwrap_or(0.0);
        let state = self.state(doc);
        if state != self.current {
            self.current = state;
            self.changed = time;
        }
        if self.current != self.saved && (now || time >= self.changed + SAVE_AFTER) {
            if let Err(problem) = store::save(file, &self.current) {
                eprintln!("{}: {problem}", file.display());
            }
            // Even if it failed: it's tried again at the next change, not at every frame.
            self.saved.clone_from(&self.current);
        }
    }

    /// Runs the app up to `time`, in seconds: once a frame, before the page's update.
    pub fn frame(&mut self, doc: &mut Document, time: f64) {
        for event in self.events.read(doc).to_vec() {
            self.hear(doc, event.node, event.kind);
        }
        // As many samples as a radio would have had ready since the last frame, but no more than it'd keep.
        let passed = (time - self.last.replace(time).unwrap_or(time)).clamp(0.0, 0.25);
        let samples = if self.paused { 0 } else { (passed * SAMPLE_RATE) as usize };
        self.receive(samples);
        self.embers.drift(passed as f32);
        self.follow_blobs(samples as f32 / SAMPLE_RATE as f32);
        if std::mem::take(&mut self.stale) {
            self.draw(doc);
        } else if passed > 0.0 && time >= self.drawn + 0.9 / f64::from(FPS) {
            // Fast displays ask for more frames than there are spectra to show.
            self.drawn = time;
            self.draw_panadapter(doc);
        }
        if !self.line.is_empty() {
            let dbm = decibels(self.signal);
            // Around the pivot that the page's needle is drawn from.
            doc.set_attr(self.nodes.needle, "transform", Some(&format!("rotate({:.1} 110 162)", needle(dbm))));
            if time >= self.metered + 0.25 {
                self.metered = time;
                write(doc, self.nodes.signal, &format!("{}\n{dbm:.0} dBm", s_units(dbm)));
            }
        }
        self.follow_pointer(doc);
        self.save(doc, false);
    }

    /// Takes in the radio's next `count` samples.
    fn receive(&mut self, count: usize) {
        self.samples.resize(count, Complex32::default());
        self.radio.read(&mut self.samples);
        let dt = self.analyzer.step() as f32 / SAMPLE_RATE as f32;
        let s = &self.settings;
        // The filter's bins. Power rather than the trace's decibels, whose average is low for stations that come and go.
        let (low, high) = self.passband();
        let bin = |freq: f64| (((freq - View::ALL.low) / SAMPLE_RATE * s.fft as f64).round() as usize).min(s.fft - 1);
        let filter = bin(low)..=bin(high);
        let bandwidth = self.analyzer.noise_bandwidth();
        self.analyzer.push(&self.samples, |power| {
            let heard = power[filter.clone()].iter().sum::<f32>() / bandwidth;
            self.signal += (heard - self.signal) * (1.0 - (-dt / METER).exp());

            self.pan.push(power, dt, s.pan_averaging, s.pan_time);
            self.pan.read(&mut self.line);
            self.peaks.push(&self.line, dt, s.peak_hold, s.peak_drop);
            self.noise.push(&self.line, dt);

            self.fall.push(power, dt, s.fall_averaging, s.fall_time);
            self.due -= dt;
            if self.due <= 0.0 {
                self.due = (self.due + s.period).max(0.0);
                let mut db = Vec::new();
                self.fall.read(&mut db);
                let lowest = db.iter().copied().fold(f32::MAX, f32::min);
                let weakest = self.weakest.get_or_insert(lowest);
                *weakest += (lowest - *weakest) * 0.2;
                let low = self.noise.db.filter(|_| s.agc_from_noise).unwrap_or(*weakest);
                self.rows.truncate(WATERFALL.1 - 1);
                self.rows.push_front(Row { db, low });
                self.stale = true;
            }
        });
    }

    fn hear(&mut self, doc: &mut Document, node: NodeId, kind: EventKind) {
        let on_scope = node == self.nodes.scope;
        match kind {
            EventKind::Activated if node == self.nodes.pause => {
                self.paused = !self.paused;
                write(doc, node, if self.paused { "Resume" } else { "Pause" });
            }
            EventKind::Activated if node == self.nodes.setup => {
                let open = doc.attr(node, "aria-expanded") != Some("true");
                doc.set_attr(node, "aria-expanded", Some(if open { "true" } else { "false" }));
                doc.set_class(self.nodes.panel, "off", !open);
            }
            EventKind::Activated if node == self.nodes.reset => {
                let defaults = self.defaults.clone();
                self.restore(doc, &defaults);
            }
            EventKind::Activated if node == self.nodes.center => self.look(doc, View::around(self.tuned, self.view.span)),
            EventKind::Activated => {
                if let Some(i) = self.nodes.presets.iter().position(|&n| n == node) {
                    let (_, tuned, center, span, mode, filter) = PRESETS[i];
                    self.tuned = tuned;
                    doc.set_value(self.nodes.mode, mode);
                    doc.set_value(self.nodes.filter_width, filter);
                    self.look(doc, View::around(center, span));
                    self.configure(doc);
                } else if let Some(i) = self.nodes.modes.iter().position(|&n| n == node) {
                    doc.set_value(self.nodes.mode, MODES[i].1);
                    self.hear(doc, self.nodes.mode, EventKind::Edited);
                }
            }
            EventKind::Edited if node == self.nodes.zoom || node == self.nodes.pan => {
                let value = |node| doc.value(node).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) / 100.0;
                self.view = if node == self.nodes.zoom {
                    View::around(self.view.freq(0.5), SAMPLE_RATE * (MIN_SPAN / SAMPLE_RATE).powf(value(node)))
                } else {
                    let span = self.view.span;
                    View::around(View::ALL.low + span / 2.0 + value(node) * (SAMPLE_RATE - span), span)
                };
                self.stale = true;
            }
            EventKind::Edited => {
                if node == self.nodes.mode {
                    let width = match doc.value(node) {
                        Some("cw") => "500",
                        Some("am") => "6000",
                        Some("digu") => "3000",
                        _ => "2700",
                    };
                    doc.set_value(self.nodes.filter_width, width);
                }
                self.configure(doc);
            }
            EventKind::Press { x, .. } if on_scope => {
                self.press = Some(Press { x, view: self.view, moved: false });
            }
            EventKind::Drag { x, .. } => {
                let width = self.rect(doc, self.nodes.scope).w;
                let Some(press) = &mut self.press else { return };
                press.moved |= (x - press.x).abs() > SLOP;
                if press.moved {
                    let by = f64::from((press.x - x) / width) * press.view.span;
                    let view = View::around(press.view.freq(0.5) + by, press.view.span);
                    self.look(doc, view);
                }
            }
            EventKind::Release => {
                if let Some(press) = self.press.take().filter(|p| !p.moved) {
                    self.tuned = self.view.freq(self.across(doc, press.x));
                    self.stale = true;
                }
            }
            EventKind::Wheel { x, dx, dy, .. } if on_scope => {
                let pan = f64::from(dx / self.rect(doc, self.nodes.scope).w);
                let view = self.view.zoom((f64::from(dy) * 0.003).exp(), self.across(doc, x));
                self.look(doc, View::around(view.freq(0.5 + pan), view.span));
            }
            EventKind::Key { key, shift } if on_scope => {
                let step = if shift { 1000.0 } else { 100.0 };
                match key {
                    Key::Left => self.tuned -= step,
                    Key::Right => self.tuned += step,
                    _ => return,
                }
                self.tuned = self.tuned.clamp(View::ALL.freq(0.0), View::ALL.freq(1.0));
                // Keep what's tuned in view.
                if !(0.0..=1.0).contains(&self.view.x(self.tuned)) {
                    self.look(doc, View::around(self.tuned, self.view.span));
                }
                self.stale = true;
            }
            _ => {}
        }
    }

    /// Shows `view`, and moves the zoom and pan sliders to where it is.
    fn look(&mut self, doc: &mut Document, view: View) {
        self.view = view;
        self.stale = true;
        let zoom = (view.span / SAMPLE_RATE).ln() / (MIN_SPAN / SAMPLE_RATE).ln();
        let room = SAMPLE_RATE - view.span;
        let pan = if room > 1.0 { (view.low - View::ALL.low) / room } else { 0.5 };
        for (node, value) in [(self.nodes.zoom, zoom), (self.nodes.pan, pan)] {
            doc.set_value(node, &format!("{:.1}", value * 100.0));
        }
    }

    /// Takes in what the page's controls are set to.
    fn configure(&mut self, doc: &mut Document) {
        let settings = match Settings::read(doc) {
            Ok(settings) => settings,
            Err(problem) => return eprintln!("{problem}"),
        };
        if (settings.fft, &settings.window) != (self.settings.fft, &self.settings.window) {
            self.analyzer = Analyzer::new(settings.fft, window(&settings.window, settings.fft));
            // Noise is as much weaker in each bin as the bins are narrower.
            self.noise.reset();
            self.weakest = None;
        }
        if settings.peak_hold != self.settings.peak_hold || !settings.show_peaks {
            self.peaks = Peaks::default();
        }
        self.settings = settings;
        let mode = doc.value(self.nodes.mode).unwrap_or_default().to_string();
        for (&key, (_, value)) in self.nodes.modes.iter().zip(MODES) {
            doc.set_attr(key, "aria-pressed", Some(if value == mode { "true" } else { "false" }));
        }
        self.stale = true;
    }

    fn rect(&self, doc: &Document, node: NodeId) -> Rect {
        let mut rect = doc.element_rect(node).unwrap_or_default();
        rect.w = rect.w.max(1.0);
        rect
    }

    /// How many frequencies there's room to label.
    fn most_ticks(&self, doc: &Document) -> f64 {
        f64::from(self.rect(doc, self.nodes.scope).w / 75.0).min(10.0)
    }

    /// How far across the scope the page's `x` is, from 0 to 1.
    fn across(&self, doc: &Document, x: f32) -> f64 {
        let scope = self.rect(doc, self.nodes.scope);
        f64::from((x - scope.x) / scope.w).clamp(0.0, 1.0)
    }

    /// The levels at the panadapter's bottom and top.
    fn grid(&self) -> Levels {
        let s = &self.settings;
        let (Some(under), Some(noise)) = (s.follow_noise, self.noise.db) else { return s.grid };
        // By whole decibels, so that it isn't always creeping.
        let floor = (noise - under).round();
        let ceiling = if s.keep_range { floor + s.grid.ceiling - s.grid.floor } else { s.grid.ceiling };
        Levels { floor, ceiling }
    }

    /// The frequencies the filter lets through.
    fn passband(&self) -> (f64, f64) {
        let (low, high) = self.settings.mode.edges(self.settings.filter);
        (self.tuned + low, self.tuned + high)
    }

    fn follow_blobs(&mut self, dt: f32) {
        if dt == 0.0 || self.line.is_empty() {
            return;
        }
        if !self.settings.show_blobs {
            self.blobs.0.clear();
            return;
        }
        let (view, passband) = (self.view, self.passband());
        let freq = |x: usize| view.freq((x as f64 + 0.5) / GRAPH.0 as f64);
        let mut columns = vec![0.0; GRAPH.0];
        view.columns(&self.line, Detector::Peak, &mut columns);
        if self.settings.blobs_in_filter {
            for (x, db) in columns.iter_mut().enumerate() {
                if !(passband.0..=passband.1).contains(&freq(x)) {
                    *db = f32::MIN / 2.0;
                }
            }
        }
        self.blobs.push(&columns, freq, dt, self.settings.blobs);
    }

    fn draw(&mut self, doc: &mut Document) {
        let (view, s, n) = (self.view, &self.settings, &self.nodes);
        let grid = self.grid();
        let rows = self.rows.iter().map(|row| {
            let levels = match () {
                () if s.fall_as_grid => grid,
                () if s.agc => Levels { floor: row.low - s.agc_offset, ceiling: s.fall.ceiling },
                () => s.fall,
            };
            (&row.db[..], levels)
        });
        show(doc, "app://waterfall", WATERFALL, waterfall(rows, view, s.fall_detector, &s.palette, WATERFALL));

        let layout = doc.value(n.layout).unwrap_or_default().to_string();
        doc.set_class(n.panadapter, "off", layout == "waterfall");
        doc.set_class(n.fall, "off", layout == "panadapter");

        let mut ticks = view.ticks(self.most_ticks(doc));
        for &node in &n.ticks {
            let tick = ticks.next();
            doc.set_class(node, "off", tick.is_none());
            if let Some(freq) = tick {
                write(doc, node, &format!("{:.1}", freq / 1e3));
                place(doc, node, &[("left", view.x(freq))]);
            }
        }
        let x = view.x(self.tuned);
        let (low, high) = self.passband();
        let passband = [("left", view.x(low)), ("width", (high - low) / view.span)];
        for (marker, filter, on, filtered) in [
            (n.marker, n.filter, true, true),
            (n.fall_marker, n.fall_filter, s.marker_on_fall, s.filter_on_fall),
        ] {
            doc.set_class(marker, "off", !on);
            place(doc, marker, &[("left", x)]);
            doc.set_class(filter, "off", !filtered);
            place(doc, filter, &passband);
        }
        write(doc, n.tuned, &dotted(self.tuned));
        write(doc, n.span, &format!("{:.1} kHz", view.span / 1e3));
        self.draw_panadapter(doc);
    }

    fn draw_panadapter(&self, doc: &mut Document) {
        if self.line.is_empty() {
            return;
        }
        let (view, s, n) = (self.view, &self.settings, &self.nodes);
        let levels = self.grid();
        let columns = |row: &[f32]| {
            let mut columns = vec![0.0; GRAPH.0];
            view.columns(row, s.pan_detector, &mut columns);
            columns
        };
        let peaks = s.show_peaks.then(|| columns(&self.peaks.db));
        let mut picture = Graph {
            line: &columns(&self.line),
            peaks: peaks.as_deref(),
            noise: self.noise.db.filter(|_| s.show_noise),
            levels,
            grid: s.show_grid.then(|| (s.grid_step, view.ticks(self.most_ticks(doc)).map(|f| view.x(f)).collect())),
            palette: &s.palette,
            fill: s.fill,
            gradient: s.gradient,
            fill_peaks: s.fill_peaks,
            thickness: s.thickness,
        }
        .draw(GRAPH.1);
        let shown = self.rect(doc, n.panadapter);
        self.embers.draw(&mut picture, GRAPH.0, (shown.w / GRAPH.0 as f32, shown.h.max(1.0) / GRAPH.1 as f32));
        show(doc, "app://graph", GRAPH, picture);

        // How far down a level is, from 0 to 1.
        let down = |db: f32| f64::from(1.0 - levels.level(db));
        // Every other line's level, or fewer, where there are more than there are labels.
        let lines = levels.steps(s.grid_step).count();
        let every = lines.div_ceil(n.levels.len()).max(1);
        let mut steps = levels.steps(s.grid_step).step_by(every).filter(|_| s.show_grid);
        for &node in &n.levels {
            let step = steps.next();
            doc.set_class(node, "off", step.is_none());
            if let Some(db) = step {
                write(doc, node, &format!("{db:.0}"));
                place(doc, node, &[("top", down(db))]);
            }
        }
        let noise = self.noise.db.filter(|_| s.show_noise);
        doc.set_class(n.noise, "off", noise.is_none());
        if let Some(db) = noise {
            write(doc, n.noise_text, &format!("Noise {db:.0} dBm"));
            place(doc, n.noise, &[("top", down(db))]);
        }
        for (i, &node) in n.blobs.iter().enumerate() {
            let blob = self.blobs.0.get(i).filter(|b| (0.0..=1.0).contains(&view.x(b.freq)));
            doc.set_class(node, "off", blob.is_none());
            if let Some(blob) = blob {
                write(doc, node, &format!("{:.0}", blob.db));
                place(doc, node, &[("left", view.x(blob.freq)), ("top", down(blob.db))]);
            }
        }
    }

    /// Shows what's under the pointer, while it's over the scope: the frequency, and the level or how long ago.
    fn follow_pointer(&self, doc: &mut Document) {
        let n = &self.nodes;
        let inside = |r: Rect, x: f32, y: f32| (r.x..r.x + r.w).contains(&x) && (r.y..r.y + r.h).contains(&y);
        let scope = self.rect(doc, n.scope);
        let over = doc.pointer(ruin::User::FIRST).filter(|p| inside(scope, p.x, p.y));
        doc.set_class(n.cursor, "off", over.is_none());
        let Some(pointer) = over else { return };
        let x = self.across(doc, pointer.x);
        place(doc, n.cursor, &[("left", x)]);
        doc.set_class(n.cursor, "flip", x > 0.8);
        let mut text = dotted(self.view.freq(x));
        let (graph, fall) = (self.rect(doc, n.panadapter), self.rect(doc, n.fall));
        if inside(graph, pointer.x, pointer.y) {
            let Levels { floor, ceiling } = self.grid();
            text += &format!("   {:.0} dBm", ceiling - (pointer.y - graph.y) / graph.h * (ceiling - floor));
        } else if inside(fall, pointer.x, pointer.y) {
            let rows = (pointer.y - fall.y) / fall.h * WATERFALL.1 as f32;
            text += &format!("   {:.0} s ago", rows * self.settings.period);
        }
        write(doc, n.cursor_text, &text);
    }
}

/// What each of the page's controls is set to, a line for each. Zoom and pan aren't there: they follow the view.
fn controls(doc: &Document) -> String {
    let tree = doc.tree();
    let line = |node: NodeId| {
        let id = doc.attr(node, "id").filter(|id| !["zoom", "pan"].contains(id))?;
        let value = match doc.checked(node) {
            Some(on) => if on { "on" } else { "off" },
            None => doc.value(node)?,
        };
        Some(format!("{id} {value}\n"))
    };
    tree.descendants(tree.root()).filter_map(line).collect()
}

/// Replaces the text of `node`, which has to have some in the page: `Document::set_text` adds none to an empty element.
fn write(doc: &mut Document, node: NodeId, text: &str) {
    debug_assert!(doc.tree().children(node).next().is_some(), "an element with no text to replace");
    doc.set_text(node, text);
}

/// Sets properties of `node`'s place, each as a part of the box it's in.
fn place(doc: &mut Document, node: NodeId, parts: &[(&str, f64)]) {
    let style: String = parts.iter().map(|(name, part)| format!("{name}: {:.3}%;", part * 100.0)).collect();
    doc.set_attr(node, "style", Some(&style));
}

fn show(doc: &mut Document, src: &str, (width, height): (usize, usize), pixels: Vec<u8>) {
    let image = Image::from_rgba8(width as u32, height as u32, pixels).expect("4 bytes for each pixel");
    doc.set_image(src, Arc::new(image));
}

/// `14074000.0` as `14.074.000`, as radios show it.
fn dotted(freq: f64) -> String {
    let hz = freq.round() as u64;
    format!("{}.{:03}.{:03}", hz / 1_000_000, hz / 1000 % 1000, hz % 1000)
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
