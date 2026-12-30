//! The app: gives the radio's samples to the receiver, what it hears to the pictures, and what the user does back to
//! them both. `ui` draws the window from what's here.

use crate::controls::{Controls, Settings};
use crate::feed::{self, Feed};
use crate::store::{self, Store};
use crate::ui::{Panadapter, Preset, Waterfall};
use rune::Tx;
use sdr_engine::{Complex32, Radio, Receiver, SAMPLE_RATE, View};
use std::path::PathBuf;
use std::time::Duration;

/// Frames of the panadapter a second. Fast displays ask for more, but there aren't the spectra to fill them.
const FPS: f64 = 60.0;
/// Seconds from one figure on the S-meter to the next: any more often and they can't be read.
const FIGURES_EVERY: f64 = 0.25;

pub struct App {
    pub controls: Controls,
    pub settings: Settings,
    store: Option<Store>,

    radio: Radio,
    samples: Vec<Complex32>,
    pub receiver: Receiver,
    pub view: View,
    pub paused: bool,

    /// The watch's feed while sharing is on, or why it couldn't start.
    pub feed: Option<Result<Feed, String>>,
    pub port: u16,
    /// The pairing code, made the first time sharing is turned on and kept from then on.
    code: Option<u32>,

    pub panadapter: Panadapter,
    pub waterfall: Waterfall,
    /// The level that the S-meter's figures show, and when it was read.
    pub figures: (f32, f64),

    pub setup_open: bool,
    /// The choice whose options are showing.
    pub picking: Option<&'static str>,
    /// How large the scope is, and where the pointer is on it.
    pub scope: [f32; 2],
    pub pointer: Option<[f32; 2]>,
    /// What was in view as a drag of the scope began.
    pub dragged_from: View,

    /// When the last frame was, and when the panadapter was last drawn.
    pub time: Option<f64>,
    drawn: f64,
    /// Whether what's in view changed, or there's a new row, so that everything has to be drawn again.
    stale: bool,
}

/// A state to draw, and what takes the app there.
type Scene = (&'static str, fn(&mut App));

/// States to draw without a window, as in `cargo run -- --snap picture.png --scene setup --at 20`.
pub const SCENES: &[Scene] = &[
    ("setup", |app| {
        app.go(&crate::ui::PRESETS[4]);
        app.setup_open = true;
    }),
    ("peaks", |app| {
        app.go(&crate::ui::PRESETS[4]);
        app.set("peak-fill", "on");
    }),
];

impl App {
    pub fn new() -> App {
        let controls = Controls::default();
        let settings = Settings::read(&controls);
        App {
            controls,
            store: None,
            radio: Radio::new(),
            samples: Vec::new(),
            receiver: Receiver::new(settings.receiver.clone()),
            settings,
            view: View::ALL,
            paused: false,
            feed: None,
            port: feed::PORT,
            code: None,
            panadapter: Panadapter::new(),
            waterfall: Waterfall::new(),
            figures: (-127.0, f64::MIN),
            setup_open: false,
            picking: None,
            scope: [1280.0, 660.0],
            pointer: None,
            dragged_from: View::ALL,
            time: None,
            drawn: f64::MIN,
            stale: true,
        }
    }

    /// The app as this user left it.
    pub fn open() -> App {
        let mut app = App::new();
        // Pictures are of the app as it comes.
        if !std::env::args().any(|arg| arg == "--snap")
            && let Some(file) = store::path()
        {
            app.keep_in(file);
        }
        app
    }

    /// Runs the app up to `time`, in seconds: once a frame, before the window's drawn. True if that has to be.
    pub fn poll(&mut self, time: f64, tx: &mut Tx) -> bool {
        // The band's never still. And everything goes where it's put, at once.
        tx.wake_after(Duration::ZERO);
        tx.instant();
        self.advance(time)
    }

    pub fn advance(&mut self, time: f64) -> bool {
        // Only the newest of what the watch asked for since the last frame.
        if let Some(freq) = self.feed().and_then(|feed| feed.tunes.try_iter().last()) {
            self.step(freq - self.receiver.tuned());
        }
        // As many samples as a radio would have had ready since the last frame, but no more than it'd keep.
        let passed = (time - self.time.replace(time).unwrap_or(time)).clamp(0.0, 0.25);
        let count = if self.paused { 0 } else { (passed * SAMPLE_RATE) as usize };
        self.samples.resize(count, Complex32::default());
        self.radio.read(&mut self.samples);
        self.stale |= self.receiver.push(&self.samples);
        let heard = count as f32 / SAMPLE_RATE as f32;
        self.panadapter.advance(&self.receiver, &self.settings, self.view, passed as f32, heard);
        self.save(false);
        self.share();

        let stale = std::mem::take(&mut self.stale);
        if stale {
            self.waterfall.paint(&self.receiver, &self.settings, self.view);
        }
        if !stale && (passed == 0.0 || time < self.drawn + 0.9 / FPS) {
            return false;
        }
        self.drawn = time;
        self.panadapter.paint(&self.receiver, &self.settings, self.view, crate::ui::panadapter_size(self));
        if time >= self.figures.1 + FIGURES_EVERY {
            self.figures = (self.receiver.signal(), time);
        }
        true
    }

    fn feed(&self) -> Option<&Feed> {
        self.feed.as_ref()?.as_ref().ok()
    }

    /// Hands the feed what there is to see now.
    fn share(&self) {
        if let Some(feed) = self.feed() {
            feed.publish(&self.receiver, &self.settings);
        }
    }

    pub fn tune(&mut self, freq: f64) {
        self.receiver.tune(freq);
        self.stale = true;
    }

    /// Tunes up or down by `by`, and keeps what's tuned in view.
    pub fn step(&mut self, by: f64) {
        self.tune(self.receiver.tuned() + by);
        if !(0.0..=1.0).contains(&self.view.x(self.receiver.tuned())) {
            self.center();
        }
    }

    pub fn look(&mut self, view: View) {
        self.view = view;
        self.stale = true;
    }

    pub fn center(&mut self) {
        self.look(View::around(self.receiver.tuned(), self.view.span));
    }

    pub fn go(&mut self, preset: &Preset) {
        self.controls.set("mode", preset.mode);
        self.controls.set("filter", preset.filter);
        self.configure();
        self.tune(preset.tuned);
        self.look(preset.view());
    }

    /// Sets a control, from text as in the settings file.
    pub fn set(&mut self, id: &str, text: &str) {
        self.controls.set(id, text);
        self.configure();
    }

    pub fn toggle(&mut self, id: &str) {
        self.controls.toggle(id);
        self.configure();
    }

    pub fn reset(&mut self) {
        self.controls = Controls::default();
        self.configure();
    }

    /// Takes in what the controls are set to.
    fn configure(&mut self) {
        self.settings = Settings::read(&self.controls);
        self.receiver.configure(self.settings.receiver.clone());
        if !self.settings.show_peaks {
            self.receiver.clear_peaks();
        }
        self.stale = true;

        if !self.settings.share {
            self.feed = None;
        } else if self.feed.is_none() {
            let code = *self.code.get_or_insert_with(feed::new_code);
            self.feed = Some(Feed::start(self.port, code).map_err(|problem| problem.to_string()));
            self.share();
        }
    }

    /// Keeps settings in `file` from now on, and takes up those that are there.
    pub fn keep_in(&mut self, file: PathBuf) {
        match store::load(&file) {
            // Files from 0.1.0 have its default, a fill in the waterfall's colors, chosen or not.
            Ok(text) if !text.contains("look 2\n") => self.restore(&text.replace("pan-gradient on\n", "")),
            Ok(text) => self.restore(&text),
            // It's there but can't be read: leave it be.
            Err(problem) => return eprintln!("{}: {problem}", file.display()),
        }
        self.store = Some(Store::new(file, self.state()));
    }

    /// Saves settings that changed: a little after they last did, or `now`.
    pub fn save(&mut self, now: bool) {
        if self.store.is_some() {
            let state = self.state();
            let time = self.time.unwrap_or(0.0);
            self.store.iter_mut().for_each(|store| store.keep(state.clone(), time, now));
        }
    }

    /// Everything that's kept, as text.
    fn state(&self) -> String {
        let View { low, span } = self.view;
        let code = self.code.map(|code| format!("code {code}\n")).unwrap_or_default();
        format!("look 2\ntuned {}\nlow {low}\nspan {span}\n{code}{}", self.receiver.tuned(), self.controls.save())
    }

    /// Sets what `text` has. Names and values that mean nothing, as from another version, change nothing.
    fn restore(&mut self, text: &str) {
        let View { mut low, mut span } = self.view;
        for (name, value) in store::pairs(text) {
            let Some(number) = value.parse::<f64>().ok().filter(|n| n.is_finite()) else { continue };
            match name {
                "tuned" => self.tune(number),
                "low" => low = number,
                "span" => span = number,
                "code" if (10_000_000.0..1e8).contains(&number) => self.code = Some(number as u32),
                _ => {}
            }
        }
        self.look(View::around(low + span / 2.0, span));
        self.controls.load(text);
        self.configure();
    }
}

#[cfg(test)]
mod tests;
