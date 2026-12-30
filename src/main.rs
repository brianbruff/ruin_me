//! A software-defined radio's waterfall, drawn by Ruin: the 20 m amateur band, made up, through a real FFT, with
//! the display options of OpenHPSDR Thetis.

mod app;
mod store;
mod ui;

use ruin::window::{AppInput, FrameFn, Options, run_app};

fn main() -> Result<(), String> {
    let (mut doc, mut app) = app::App::new()?;
    for problem in doc.diagnostics() {
        eprintln!("{}: {}", problem.code, problem.message);
    }
    if let Some(file) = store::path() {
        app.keep_in(&mut doc, file);
    }
    let options = Options {
        size: (1280.0, 820.0),
        min_size: Some((820.0, 600.0)),
        system_fonts: true,
        // The close button asks the app, which saves and then closes. Otherwise the window goes without another frame.
        confirm_close: true,
        // Ruin 0.220.1 can hang as it closes on a Mac with threads of its own: the window's thread waits for the one
        // that draws, which waits for the window's.
        threads: false,
        ..Options::default()
    };
    run_app(
        "SDR waterfall",
        doc,
        options,
        Box::new(|_, _| -> FrameFn {
            Box::new(move |doc, frame| {
                app.frame(doc, frame.time());
                if frame.input().contains(&AppInput::CloseRequested) {
                    app.save(doc, true);
                    frame.close();
                }
            })
        }),
    )
}
