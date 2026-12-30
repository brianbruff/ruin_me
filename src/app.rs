//! The app: gives the radio's samples to the receiver, what it hears to the window's components, and what the user
//! does back to them both.

use crate::store::{self, Store};
use crate::ui::{Settings, Ui, controls};
use ruin::{Document, EventCursor, EventKind, Key, NodeId};
use sdr_engine::{Complex32, Radio, Receiver, SAMPLE_RATE, View};
use std::path::PathBuf;

/// Frames of the panadapter a second. Fast displays ask for more, but there aren't the spectra to fill them.
const FPS: f64 = 60.0;
/// Pixels a press moves before it's a drag rather than a click.
const SLOP: f32 = 4.0;

struct Press {
    x: f32,
    view: View,
    moved: bool,
}

pub struct App {
    ui: Ui,
    settings: Settings,
    /// The controls as the page had them.
    defaults: String,
    store: Option<Store>,

    radio: Radio,
    samples: Vec<Complex32>,
    receiver: Receiver,
    view: View,
    paused: bool,

    events: EventCursor,
    press: Option<Press>,
    /// When the last frame was, and when the panadapter was last drawn.
    last: Option<f64>,
    drawn: f64,
    /// Whether what's in view changed, or there's a new row, so that everything has to be drawn again.
    stale: bool,
}

impl App {
    /// The app and its page, or what's wrong with that.
    pub fn new() -> Result<(Document, App), String> {
        let (mut doc, ui) = Ui::new()?;
        doc.set_event_log(true);
        let settings = Settings::read(&mut doc)?;
        let app = App {
            ui,
            defaults: controls(&doc),
            store: None,
            radio: Radio::new(),
            samples: Vec::new(),
            receiver: Receiver::new(settings.receiver.clone()),
            view: View::ALL,
            paused: false,
            events: EventCursor::default(),
            press: None,
            last: None,
            drawn: f64::MIN,
            stale: true,
            settings,
        };
        app.draw(&mut doc);
        Ok((doc, app))
    }

    /// Runs the app up to `time`, in seconds: once a frame, before the page's update.
    pub fn frame(&mut self, doc: &mut Document, time: f64) {
        for event in self.events.read(doc).to_vec() {
            self.hear(doc, event.node, event.kind);
        }
        // As many samples as a radio would have had ready since the last frame, but no more than it'd keep.
        let passed = (time - self.last.replace(time).unwrap_or(time)).clamp(0.0, 0.25);
        let count = if self.paused { 0 } else { (passed * SAMPLE_RATE) as usize };
        self.samples.resize(count, Complex32::default());
        self.radio.read(&mut self.samples);
        self.stale |= self.receiver.push(&self.samples);
        let heard = count as f32 / SAMPLE_RATE as f32;
        self.ui.panadapter.advance(&self.receiver, &self.settings, self.view, passed as f32, heard);

        if std::mem::take(&mut self.stale) {
            self.draw(doc);
        } else if passed > 0.0 && time >= self.drawn + 0.9 / FPS {
            self.drawn = time;
            self.draw_panadapter(doc);
        }
        if !self.receiver.line().is_empty() {
            self.ui.meter.draw(doc, self.receiver.signal(), time);
        }
        self.follow_pointer(doc);
        self.save(doc, false);
    }

    fn draw(&self, doc: &mut Document) {
        let ui = &self.ui;
        let layout = ui.bench.layout(doc);
        doc.set_class(ui.panadapter.node, "off", layout == "waterfall");
        doc.set_class(ui.waterfall.node, "off", layout == "panadapter");
        ui.scope.draw(doc, self.view);
        ui.waterfall.draw(doc, &self.receiver, &self.settings, self.view);
        ui.panadapter.mark(doc, &self.receiver, self.view);
        ui.dial.draw(doc, self.receiver.tuned());
        ui.bench.draw(doc, self.view);
        self.draw_panadapter(doc);
    }

    fn draw_panadapter(&self, doc: &mut Document) {
        let ticks = self.ui.scope.ticks(doc, self.view);
        self.ui.panadapter.draw(doc, &self.receiver, &self.settings, self.view, &ticks);
    }

    /// Shows what's under the pointer: the frequency, and the level or how long ago.
    fn follow_pointer(&self, doc: &mut Document) {
        let ui = &self.ui;
        let at = ui.scope.pointer(doc).map(|at| {
            let level = ui.panadapter.reading(doc, &self.receiver, &self.settings, at);
            (at.0, level.or_else(|| ui.waterfall.reading(doc, &self.settings, at)).unwrap_or_default())
        });
        ui.scope.point(doc, self.view, at);
    }

    /// Takes in what the user did.
    fn hear(&mut self, doc: &mut Document, node: NodeId, kind: EventKind) {
        let on_scope = node == self.ui.scope.node;
        match kind {
            EventKind::Activated => self.click(doc, node),
            EventKind::Edited if node == self.ui.bench.zoom || node == self.ui.bench.pan => {
                self.view = self.ui.bench.slide(doc, node, self.view);
                self.stale = true;
            }
            EventKind::Edited => self.configure(doc),
            EventKind::Press { x, .. } if on_scope => {
                self.press = Some(Press { x, view: self.view, moved: false });
            }
            EventKind::Drag { x, .. } => {
                let width = self.ui.scope.width(doc);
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
                    self.tune(self.view.freq(self.ui.scope.across(doc, press.x)));
                }
            }
            EventKind::Wheel { x, dx, dy, .. } if on_scope => {
                let pan = f64::from(dx / self.ui.scope.width(doc));
                let view = self.view.zoom((f64::from(dy) * 0.003).exp(), self.ui.scope.across(doc, x));
                self.look(doc, View::around(view.freq(0.5 + pan), view.span));
            }
            EventKind::Key { key, shift } if on_scope => {
                let step = if shift { 1000.0 } else { 100.0 };
                match key {
                    Key::Left => self.tune(self.receiver.tuned() - step),
                    Key::Right => self.tune(self.receiver.tuned() + step),
                    _ => return,
                }
                // Keep what's tuned in view.
                if !(0.0..=1.0).contains(&self.view.x(self.receiver.tuned())) {
                    self.look(doc, View::around(self.receiver.tuned(), self.view.span));
                }
            }
            _ => {}
        }
    }

    fn click(&mut self, doc: &mut Document, node: NodeId) {
        let ui = &self.ui;
        if node == ui.bench.pause {
            self.paused = !self.paused;
            doc.set_text(node, if self.paused { "Resume" } else { "Pause" });
        } else if node == ui.bench.setup {
            let open = doc.attr(node, "aria-expanded") != Some("true");
            doc.set_attr(node, "aria-expanded", Some(if open { "true" } else { "false" }));
            doc.set_class(ui.setup.node, "off", !open);
        } else if node == ui.setup.reset {
            let defaults = self.defaults.clone();
            self.restore(doc, &defaults);
        } else if node == ui.bench.center {
            self.look(doc, View::around(self.receiver.tuned(), self.view.span));
        } else if let Some(preset) = ui.bench.preset(node) {
            ui.dial.set(doc, preset.mode, preset.filter);
            self.tune(preset.tuned);
            self.look(doc, preset.view());
            self.configure(doc);
        } else if ui.dial.press(doc, node) {
            self.configure(doc);
        }
    }

    fn tune(&mut self, freq: f64) {
        self.receiver.tune(freq);
        self.stale = true;
    }

    fn look(&mut self, doc: &mut Document, view: View) {
        self.view = view;
        self.ui.bench.follow(doc, view);
        self.stale = true;
    }

    /// Takes in what the page's controls are set to.
    fn configure(&mut self, doc: &mut Document) {
        match Settings::read(doc) {
            Ok(settings) => self.settings = settings,
            Err(problem) => return eprintln!("{problem}"),
        }
        self.receiver.configure(self.settings.receiver.clone());
        if !self.settings.show_peaks {
            self.receiver.clear_peaks();
        }
        self.ui.dial.light(doc);
        self.stale = true;
    }

    /// Keeps settings in `file` from now on, and takes up those that are there.
    pub fn keep_in(&mut self, doc: &mut Document, file: PathBuf) {
        match store::load(&file) {
            // Files from 0.1.0 have its default, a fill in the waterfall's colors, chosen or not.
            Ok(text) if !text.contains("look 2\n") => self.restore(doc, &text.replace("pan-gradient on\n", "")),
            Ok(text) => self.restore(doc, &text),
            // It's there but can't be read: leave it be.
            Err(problem) => return eprintln!("{}: {problem}", file.display()),
        }
        self.store = Some(Store::new(file, self.state(doc)));
    }

    /// Saves settings that changed: a little after they last did, or `now`.
    pub fn save(&mut self, doc: &Document, now: bool) {
        let state = self.state(doc);
        if let Some(store) = &mut self.store {
            store.keep(state, self.last.unwrap_or(0.0), now);
        }
    }

    /// Everything that's kept, as text.
    fn state(&self, doc: &Document) -> String {
        let View { low, span } = self.view;
        format!("look 2\ntuned {}\nlow {low}\nspan {span}\n{}", self.receiver.tuned(), controls(doc))
    }

    /// Sets what `text` has. Names and values that mean nothing, as from another version, change nothing.
    fn restore(&mut self, doc: &mut Document, text: &str) {
        let View { mut low, mut span } = self.view;
        for (name, value) in store::pairs(text) {
            let number = value.parse::<f64>().ok().filter(|n| n.is_finite());
            match (name, number) {
                ("tuned", Some(n)) => self.tune(n),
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
}

#[cfg(test)]
mod tests;
