use super::*;
use crate::ui;
use rune::{Env, Key, KeyEvent, Mods, Runtime, WheelEvent};
use sdr_engine::MIN_SPAN;

type Window = Runtime<App>;

/// The app's window, after 2 seconds of the band.
fn start() -> Window {
    let mut window = Runtime::new(App::new(), ui::view, (1200.0, 780.0), Env::new(true, 2.0));
    window.poll = Some(App::poll);
    run(&mut window, 2.0);
    window
}

/// Lets `seconds` go by.
fn run(window: &mut Window, seconds: f64) {
    for _ in 0..(seconds * 20.0).round() as u32 {
        window.frame(1.0 / 20.0);
    }
}

/// Presses the button, checkbox or option called `name`.
fn press(window: &mut Window, role: &str, name: &str) {
    window.click_by_role(role, name);
    window.frame(0.0);
    window.frame(0.0);
}

fn set(window: &mut Window, id: &str, value: &str) {
    window.state.set(id, value);
    window.frame(0.0);
}

/// Where an element is, if it's shown: its left, top, width and height.
fn place(window: &Window, key: &str) -> Option<[f32; 4]> {
    window.presented(key).map(|(rect, _)| rect)
}

/// The elements shown whose keys start with `prefix` and a digit, and where each is.
fn shown(window: &Window, prefix: &str) -> Vec<[f32; 4]> {
    let ours = |key: &str| {
        key.strip_prefix(prefix).is_some_and(|rest| rest.starts_with(|c: char| c == '-' || c.is_ascii_digit()))
    };
    let elements = window.elements().into_iter();
    elements.filter(|element| element.key.as_deref().is_some_and(ours)).map(|element| element.rect).collect()
}

/// Presses the mouse on the scope, `x` and `y` of the way over it, and lets go `dx` points along.
fn drag(window: &mut Window, (x, y): (f32, f32), dx: f32) {
    let [left, top, w, h] = place(window, "scope").unwrap();
    let (x, y) = (left + w * x, top + h * y);
    window.pointer_move(x, y);
    window.pointer_down(x, y);
    window.pointer_move(x + dx, y);
    window.pointer_up(x + dx, y);
    window.frame(0.0);
}

#[test]
fn the_waterfall_goes_at_the_period_set() {
    let mut window = start();
    let rows = window.state.receiver.rows().len();
    assert!((18..=21).contains(&rows), "{rows} rows in 2 s"); // 10 a second
    set(&mut window, "wf-period", "30");
    run(&mut window, 5.0);
    let rows = window.state.receiver.rows().len() - rows;
    assert!((9..=11).contains(&rows), "{rows} rows in 5 s"); // 2 a second
}

#[test]
fn the_waterfall_shows_stations_over_noise_and_black_under_them() {
    let window = start();
    let app = &window.state;
    let ((width, height), picture) = app.waterfall.draw(&app.receiver, &app.settings, app.view);
    let pixel = |x: usize, y: usize| &picture[(y * width + x) * 4..][..4];
    let brightness = |freq: f64| {
        let x = (app.view.x(freq) * width as f64) as usize;
        (x..x + 4).map(|x| pixel(x, 4)[..3].iter().map(|&c| u32::from(c)).sum::<u32>()).max().unwrap()
    };
    let (station, noise) = (brightness(14_084_900.0), brightness(14_130_000.0));
    assert!(station > noise + 60, "{station} and {noise}");
    assert_eq!(pixel(40, height - 40), [0, 0, 0, 255]);
}

#[test]
fn peaks_fall_slowly_behind_the_trace() {
    let mut window = start();
    let over = |window: &Window| {
        let receiver = &window.state.receiver;
        receiver.peaks().iter().zip(receiver.line()).filter(|(peak, line)| **peak > **line + 6.0).count()
    };
    assert!(over(&window) > 20, "{} bins", over(&window));
    window.state.toggle("peaks");
    assert_eq!(over(&window), 0);
}

#[test]
fn a_click_tunes_to_the_frequency_under_it() {
    let mut window = start();
    drag(&mut window, (0.25, 0.7), 0.0);
    let tuned = window.state.receiver.tuned();
    assert!((tuned - 14_052_000.0).abs() < 200.0, "{tuned}");
    assert_eq!(window.state.view, View::ALL);
}

#[test]
fn a_drag_moves_what_is_in_view_and_leaves_the_station() {
    let mut window = start();
    window.state.look(View::around(14_100_000.0, 48_000.0));
    let tuned = window.state.receiver.tuned();
    drag(&mut window, (0.5, 0.7), 300.0); // a quarter of the window
    assert!((window.state.view.freq(0.5) - 14_088_000.0).abs() < 100.0, "{:?}", window.state.view);
    assert_eq!(window.state.receiver.tuned(), tuned);
}

#[test]
fn the_wheel_zooms_about_the_pointer() {
    let mut window = start();
    let [left, top, w, h] = place(&window, "scope").unwrap();
    window.wheel_event(WheelEvent::new(0.0, 300.0).at(left + w * 0.25, top + h * 0.7));
    window.frame(0.0);
    let view = window.state.view;
    assert!(view.span < 90_000.0, "{view:?}");
    assert!((view.freq(0.25) - 14_052_000.0).abs() < 200.0, "{view:?}");
}

#[test]
fn the_zoom_slider_reaches_both_ends() {
    let mut window = start();
    let [left, top, w, h] = place(&window, "zoom").unwrap();
    let y = top + h / 2.0;
    window.pointer_move(left + 6.0, y);
    window.pointer_down(left + 6.0, y);
    window.pointer_move(left + w + 50.0, y);
    window.frame(0.0);
    assert!((window.state.view.span - MIN_SPAN).abs() < 1.0, "{:?}", window.state.view);
    window.pointer_move(left - 50.0, y);
    window.pointer_up(left - 50.0, y);
    window.frame(0.0);
    assert_eq!(window.state.view, View::ALL);
}

#[test]
fn presets_tune_and_set_the_filter() {
    let mut window = start();
    press(&mut window, "button", "FT8");
    let app = &window.state;
    assert_eq!((app.receiver.tuned(), app.view.span), (14_074_000.0, 6_000.0));
    assert_eq!(app.receiver.passband(), (14_074_000.0, 14_077_000.0));
}

#[test]
fn center_brings_the_station_to_the_middle() {
    let mut window = start();
    press(&mut window, "button", "Voice");
    press(&mut window, "button", "Center");
    let app = &window.state;
    assert!((app.view.freq(0.5) - app.receiver.tuned()).abs() < 1.0);
}

#[test]
fn pause_stops_the_waterfall() {
    let mut window = start();
    press(&mut window, "button", "Pause");
    let rows = window.state.receiver.rows().len();
    run(&mut window, 1.0);
    assert_eq!(window.state.receiver.rows().len(), rows);
    set(&mut window, "peak-hold", "5000"); // which mustn't need the band
    press(&mut window, "button", "Resume");
    run(&mut window, 1.0);
    assert!(window.state.receiver.rows().len() > rows);
}

#[test]
fn arrow_keys_tune() {
    let mut window = start();
    drag(&mut window, (0.5, 0.7), 0.0);
    let tuned = window.state.receiver.tuned();
    window.key(KeyEvent { key: Key::Right, mods: Mods::default() });
    window.key(KeyEvent { key: Key::Left, mods: Mods { shift: true, ..Mods::default() } });
    window.frame(0.0);
    assert!((window.state.receiver.tuned() - (tuned - 900.0)).abs() < 1.0);
}

#[test]
fn the_noise_floor_can_hold_the_grid() {
    let mut window = start();
    let levels = |window: &Window| window.state.settings.levels(window.state.receiver.noise());
    let noise = window.state.receiver.noise().unwrap();
    assert!((-116.0..-108.0).contains(&noise), "{noise}");
    let set_to = window.state.settings.grid;
    window.state.toggle("nf-follow");
    let grid = levels(&window);
    assert!((grid.floor - (noise - 5.0)).abs() <= 1.0, "{grid:?} with noise at {noise}");
    assert_eq!(grid.ceiling, set_to.ceiling);
    window.state.toggle("nf-delta");
    let grid = levels(&window);
    assert_eq!(grid.ceiling - grid.floor, set_to.ceiling - set_to.floor);
}

#[test]
fn blobs_and_the_grid_can_be_turned_off() {
    let mut window = start();
    assert_eq!(window.state.panadapter.blobs.0.len(), 3);
    assert!(shown(&window, "db").len() > 5 && !shown(&window, "blob-").is_empty());
    window.state.toggle("blobs");
    window.state.toggle("grid");
    run(&mut window, 0.1);
    assert!(window.state.panadapter.blobs.0.is_empty());
    assert!(shown(&window, "db").is_empty() && shown(&window, "blob-").is_empty());
}

#[test]
fn every_choice_works_live() {
    let mut window = start();
    for id in ["fft", "window", "pan-averaging", "wf-averaging", "pan-detector", "wf-detector", "palette"] {
        for (value, _) in crate::controls::options(id) {
            set(&mut window, id, value);
            run(&mut window, 0.4);
            let app = &window.state;
            assert_eq!(app.controls.choice(id), *value);
            assert_eq!(app.receiver.line().len(), app.settings.receiver.fft);
            assert!(app.receiver.line().iter().all(|db| db.is_finite()), "{id} {value}");
        }
    }
}

#[test]
fn layouts_show_what_they_say() {
    let mut window = start();
    for (name, expected) in [("Panafall", [true, true]), ("Panadapter", [true, false]), ("Waterfall", [false, true])] {
        press(&mut window, "combobox", "Display");
        press(&mut window, "option", name);
        assert_eq!(["panadapter", "fall"].map(|key| place(&window, key).is_some()), expected, "{name}");
        assert!(window.state.picking.is_none());
    }
}

#[test]
fn setup_opens_works_and_closes() {
    let mut window = start();
    press(&mut window, "button", "Setup");
    assert!(place(&window, "panel").is_some());
    press(&mut window, "checkbox", "Fill");
    assert!(!window.state.settings.fill);
    window.click("pan-averaging"); // the waterfall has one too
    window.frame(0.0);
    window.frame(0.0);
    press(&mut window, "option", "None");
    assert_eq!(window.state.controls.choice("pan-averaging"), "none");
    assert!(window.overflow_warnings().is_empty(), "{:?}", window.overflow_warnings());
    press(&mut window, "button", "Setup");
    assert!(place(&window, "panel").is_none());
}

#[test]
fn everything_fits_in_a_small_window() {
    let mut window = Runtime::new(App::new(), ui::view, (820.0, 560.0), Env::new(true, 2.0));
    window.poll = Some(App::poll);
    run(&mut window, 0.5);
    for id in ["go-voice", "layout", "center", "setup"] {
        let [x, y, w, h] = place(&window, id).unwrap();
        assert!(x >= 0.0 && x + w <= 820.0 && y + h <= 560.0 && w > 45.0, "{id} is at {x},{y} and {w} by {h}");
    }
    press(&mut window, "button", "Setup");
    let mut labels: Vec<f32> = shown(&window, "tick-").iter().map(|rect| rect[0]).collect();
    labels.sort_by(f32::total_cmp);
    assert!(labels.len() >= 3, "{labels:?}");
    assert!(labels.windows(2).all(|pair| pair[1] - pair[0] > 60.0), "{labels:?}");
}

#[test]
fn mode_keys_set_the_mode_and_its_filter() {
    let mut window = start();
    press(&mut window, "button", "LSB");
    let app = &window.state;
    assert_eq!(app.controls.choice("mode"), "lsb");
    assert_eq!(app.receiver.passband(), (app.receiver.tuned() - 2700.0, app.receiver.tuned()));
}

/// A file in a folder of its own, that isn't there yet.
fn temporary(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("sdr-waterfall-{}-{name}", std::process::id()));
    _ = std::fs::remove_dir_all(&folder);
    folder.join("settings.txt")
}

#[test]
fn settings_come_back_in_the_next_run() {
    let file = temporary("kept");
    let mut window = start();
    window.state.keep_in(file.clone());
    press(&mut window, "button", "FT8");
    for (id, value) in [("wf-period", "12"), ("palette", "fire"), ("layout", "waterfall"), ("peaks", "off")] {
        set(&mut window, id, value);
    }
    assert!(!file.exists(), "saved before the changes were over");
    run(&mut window, 1.0);

    let mut next = App::new();
    next.keep_in(file.clone());
    assert_eq!(next.state(), window.state.state());
    assert_eq!((next.receiver.tuned(), next.view), (14_074_000.0, window.state.view));
    assert_eq!((next.settings.receiver.period, next.settings.show_peaks), (0.2, false));
    assert_eq!(next.receiver.passband(), (14_074_000.0, 14_077_000.0));
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}

#[test]
fn closing_saves_at_once() {
    let file = temporary("closed");
    let mut app = App::new();
    app.keep_in(file.clone());
    app.set("wf-period", "12");
    app.save(true);
    assert!(std::fs::read_to_string(&file).unwrap().contains("wf-period 12\n"));
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}

#[test]
fn the_old_default_fill_gives_way_once() {
    let file = temporary("fill");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    for (text, gradient) in [("pan-gradient on\n", false), ("look 2\npan-gradient on\n", true)] {
        std::fs::write(&file, text).unwrap();
        let mut app = App::new();
        app.keep_in(file.clone());
        assert_eq!(app.settings.gradient, gradient);
    }
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}

#[test]
fn a_damaged_file_does_no_harm() {
    let mut app = App::new();
    let before = app.state();
    app.restore("tuned NaN\nspan inf\nfft 7\npalette mauve\nwf-period x\ntuned\nnothing 3\n\u{0}\n");
    assert_eq!(app.state(), before);
    app.restore("tuned 1e30\nlow -5\nspan 0\nwf-period 9000\n");
    app.advance(0.0);
    app.advance(0.2);
    assert_eq!(app.receiver.tuned(), View::ALL.freq(1.0));
    assert_eq!(app.view, View { low: View::ALL.low, span: MIN_SPAN });
    assert_eq!(app.settings.receiver.period, 1.0);
}

#[test]
fn reset_restores_the_controls_and_keeps_the_station() {
    let mut app = App::new();
    app.go(&ui::PRESETS[2]);
    app.set("fft", "8192");
    app.toggle("nf-follow");
    app.reset();
    assert_eq!(app.controls, Controls::default());
    assert_eq!((app.settings.receiver.fft, app.settings.follow_noise), (4096, None));
    assert_eq!(app.receiver.tuned(), 14_074_000.0);
}

#[test]
fn sharing_is_off_until_asked_and_its_code_is_kept() {
    let file = temporary("shared");
    let mut app = App::new();
    app.port = 0;
    app.keep_in(file.clone());
    assert!(app.feed.is_none() && app.code.is_none());
    app.toggle("share");
    let code = app.feed().expect("listening").code;
    app.toggle("share");
    assert!(app.feed.is_none());
    app.save(true);
    let mut next = App::new();
    next.port = 0;
    next.keep_in(file.clone());
    next.toggle("share");
    assert_eq!(next.feed().map(|feed| feed.code), Some(code));
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}

#[test]
fn settings_from_0_3_0_load() {
    let mut app = App::new();
    app.restore("look 2\ntuned 14074000\nlow 14071000\nspan 6000\npalette fire\nwf-period 12\n");
    assert_eq!((app.receiver.tuned(), app.controls.choice("palette")), (14_074_000.0, "fire"));
    assert!(!app.settings.share && app.feed.is_none() && app.code.is_none());
}

#[test]
fn a_watch_tunes_through_the_app() {
    let mut app = App::new();
    app.port = 0;
    app.look(View::around(14_100_000.0, 6_000.0));
    app.toggle("share");
    let feed = app.feed().expect("listening");
    let (port, code) = (feed.port, feed.code);
    let reply = crate::feed::tests::ask(port, &crate::feed::tests::post("freq=14074000", code));
    assert!(reply.starts_with("HTTP/1.1 204"), "{reply}");
    app.advance(0.0);
    assert_eq!(app.receiver.tuned(), 14_074_000.0);
    assert!((0.0..=1.0).contains(&app.view.x(14_074_000.0)));
}

#[test]
fn setup_shows_what_to_type_into_the_watch() {
    let mut window = start();
    window.state.port = 0;
    press(&mut window, "button", "Setup");
    set(&mut window, "share", "on"); // it's at the foot of the panel, scrolled out of sight
    let feed = window.state.feed().expect("listening");
    assert!(!feed.addresses.is_empty());
    assert!(window.overflow_warnings().is_empty(), "{:?}", window.overflow_warnings());
}
