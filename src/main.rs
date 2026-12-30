//! A software-defined radio's waterfall, drawn by Rune: the 20 m amateur band, made up, through a real FFT, with
//! the display options of OpenHPSDR Thetis.

mod app;
mod controls;
mod feed;
mod store;
mod ui;

use app::App;
use rune::{AppSpec, CloseResponse};

fn main() {
    let spec = AppSpec {
        min_size: Some((820.0, 600.0)),
        setup: Some(|app: &mut App, waker| app.panadapter.load(waker)),
        poll: Some(App::poll),
        scenes: app::SCENES,
        ..AppSpec::new("SDR waterfall", (1280.0, 820.0), App::open, ui::view)
    };
    rune::App::new(spec)
        .ambient_fps(60.0)
        .standard_menus()
        .on_close_request(|app, _| {
            app.save(true);
            CloseResponse::Close
        })
        .on_quit(|app, _| app.save(true))
        .run();
}
