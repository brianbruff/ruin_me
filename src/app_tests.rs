use super::*;
use ruin::Role;
use ruin::test::Page;

/// The app's page, after 2 seconds of the band.
fn start() -> (Page, App) {
    let mut page = Page::from_document(crate::page()).with_size(1200.0, 780.0);
    let problems = page.document().diagnostics();
    assert!(problems.is_empty(), "{problems:?}");
    let mut app = App::new(page.document_mut()).unwrap();
    run(&mut page, &mut app, 2.0);
    (page, app)
}

/// Lets `seconds` go by.
fn run(page: &mut Page, app: &mut App, seconds: f64) {
    let from = app.last.unwrap_or(0.0);
    for i in 0..=(seconds * 20.0).round() as u32 {
        app.frame(page.document_mut(), from + f64::from(i) / 20.0);
    }
    page.settle();
}

/// Gives the app what the page heard. A test's page updates after each input, which empties the log that `App::frame`
/// reads, but keeps the events for its test.
fn step(page: &mut Page, app: &mut App) {
    for event in page.take_events() {
        app.hear(page.document_mut(), event.node, event.kind);
    }
    let time = app.last.unwrap();
    app.frame(page.document_mut(), time);
    page.settle();
}

fn node(page: &Page, id: &str) -> NodeId {
    page.document().element_by_id(id).unwrap()
}

/// Sets a control as if the user had.
fn set(page: &mut Page, app: &mut App, id: &str, value: &str) {
    let control = node(page, id);
    assert!(page.document_mut().set_value(control, value), "#{id} was {value} already, or can't be");
    app.hear(page.document_mut(), control, EventKind::Edited);
    step(page, app);
}

/// Checks a checkbox, or unchecks it.
fn toggle(page: &mut Page, app: &mut App, id: &str) {
    page.document_mut().set_class(app.nodes.panel, "off", false);
    page.settle();
    page.focus(node(page, id));
    page.press(" ");
    step(page, app);
}

/// How many pixels of an element pass `test`.
fn count(page: &mut Page, id: &str, test: impl Fn([u8; 4]) -> bool) -> usize {
    let r = page.document().element_rect(node(page, id)).unwrap();
    let image = page.render();
    let (xs, ys) = (r.x as u32..(r.x + r.w) as u32, r.y as u32..(r.y + r.h) as u32);
    ys.flat_map(|y| xs.clone().map(move |x| (x, y))).filter(|&(x, y)| test(image.pixel(x, y))).count()
}

/// Draws the page to look at: `SNAPSHOT=folder cargo test snapshot -- --ignored`.
#[test]
#[ignore]
fn snapshot() {
    let folder = PathBuf::from(std::env::var("SNAPSHOT").expect("SNAPSHOT is where the pictures go"));
    let shots = [("wide", 1280.0, 820.0, false), ("setup", 1280.0, 820.0, true), ("small", 820.0, 600.0, false)];
    for (name, width, height, setup) in shots {
        let (mut page, mut app) = start();
        page.document_mut().set_system_fonts(true);
        page.resize(width, height);
        if setup {
            page.click(page.get(Role::Button, "Voice"));
            step(&mut page, &mut app);
            page.click(page.get(Role::Button, "Setup"));
            step(&mut page, &mut app);
        }
        run(&mut page, &mut app, 22.0);
        let image = page.render();
        let (w, h) = (width as u32, height as u32);
        let mut file = format!("P6 {w} {h} 255\n").into_bytes();
        file.extend((0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| {
            let [r, g, b, _] = image.pixel(x, y);
            [r, g, b]
        }));
        std::fs::write(folder.join(name).with_extension("ppm"), file).unwrap();
    }
}

#[test]
fn the_waterfall_shows_stations_over_noise() {
    let (mut page, app) = start();
    assert!((19..=21).contains(&app.rows.len()), "{} rows", app.rows.len()); // 10 a second
    let image = page.render();
    let fall = page.document().element_rect(app.nodes.fall).unwrap();
    let brightness = |freq: f64| {
        let x = fall.x + fall.w * app.view.x(freq) as f32;
        let sum = |i| image.pixel(x as u32 + i, fall.y as u32 + 4)[..3].iter().map(|&c| u32::from(c)).sum::<u32>();
        (0..4).map(sum).max().unwrap()
    };
    let (station, noise) = (brightness(14_084_900.0), brightness(14_130_000.0));
    assert!(station > noise + 60, "{station} and {noise}");
}

#[test]
fn the_waterfall_goes_at_the_period_set() {
    let (mut page, mut app) = start();
    set(&mut page, &mut app, "wf-period", "30");
    let before = app.rows.len();
    run(&mut page, &mut app, 5.0);
    let rows = app.rows.len() - before;
    assert!((9..=11).contains(&rows), "{rows} rows in 5 s"); // 2 a second
}

#[test]
fn labels_have_text() {
    let (mut page, mut app) = start();
    let light = |p: [u8; 4]| p[1] > 100;
    for id in ["tick4", "db3", "noise"] {
        assert!(count(&mut page, id, light) > 10, "#{id}");
    }
    page.hover(app.nodes.scope);
    step(&mut page, &mut app);
    assert!(count(&mut page, "cursor-text", light) > 10);
}

#[test]
fn a_click_tunes_to_the_frequency_under_it() {
    let (mut page, mut app) = start();
    let scope = page.document().element_rect(app.nodes.scope).unwrap();
    page.click_at(scope.x + scope.w * 0.25, scope.y + scope.h * 0.7);
    step(&mut page, &mut app);
    assert!((app.tuned - 14_052_000.0).abs() < 200.0, "{}", app.tuned);
    assert_eq!(app.view, View::ALL);
}

#[test]
fn the_wheel_zooms_about_the_pointer_and_moves_the_sliders() {
    let (mut page, mut app) = start();
    let scope = page.document().element_rect(app.nodes.scope).unwrap();
    page.click_at(scope.x + scope.w * 0.25, scope.y + scope.h * 0.7);
    page.wheel(0.0, -300.0);
    step(&mut page, &mut app);
    assert!(app.view.span < 90_000.0, "{:?}", app.view);
    assert!((app.view.freq(0.25) - 14_052_000.0).abs() < 200.0, "{:?}", app.view);
    let zoom: f64 = page.document().value(app.nodes.zoom).unwrap().parse().unwrap();
    assert!((zoom - 21.6).abs() < 0.2, "{zoom}"); // e^-0.9 of the band, in the 64 times it can be zoomed
}

#[test]
fn the_zoom_and_pan_sliders_reach_both_ends() {
    let (mut page, mut app) = start();
    set(&mut page, &mut app, "zoom", "100");
    assert!((app.view.span - MIN_SPAN).abs() < 1.0, "{:?}", app.view);
    set(&mut page, &mut app, "pan", "0");
    assert!((app.view.low - View::ALL.low).abs() < 1.0);
    set(&mut page, &mut app, "pan", "100");
    assert!((app.view.freq(1.0) - View::ALL.freq(1.0)).abs() < 1.0);
    page.click(page.get(Role::Button, "Center"));
    step(&mut page, &mut app);
    assert!((app.view.freq(0.5) - app.tuned).abs() < 1.0);
}

#[test]
fn presets_tune_and_set_the_filter() {
    let (mut page, mut app) = start();
    page.click(page.get(Role::Button, "FT8"));
    step(&mut page, &mut app);
    assert_eq!((app.tuned, app.view.span), (14_074_000.0, 6_000.0));
    assert_eq!(app.passband(), (14_074_000.0, 14_077_000.0));
}

#[test]
fn pause_stops_the_waterfall() {
    let (mut page, mut app) = start();
    page.click(page.get(Role::Button, "Pause"));
    step(&mut page, &mut app);
    let rows = app.rows.len();
    run(&mut page, &mut app, 1.0);
    assert_eq!(app.rows.len(), rows);
    page.click(page.get(Role::Button, "Resume"));
    step(&mut page, &mut app);
    run(&mut page, &mut app, 1.0);
    assert!(app.rows.len() > rows);
}

#[test]
fn arrow_keys_tune() {
    let (mut page, mut app) = start();
    page.focus(app.nodes.scope);
    page.press("ArrowRight");
    step(&mut page, &mut app);
    assert_eq!(app.tuned, 14_100_100.0);
}

#[test]
fn the_meter_hears_only_the_filter() {
    let (mut page, mut app) = start();
    page.click(page.get(Role::Button, "Teletype"));
    step(&mut page, &mut app);
    run(&mut page, &mut app, 2.0);
    let station = decibels(app.signal);
    assert!((-76.0..-66.0).contains(&station), "{station} dBm"); // sent at -70, and fading
    app.tuned = 14_130_000.0;
    run(&mut page, &mut app, 3.0);
    let nothing = decibels(app.signal);
    assert!(nothing < station - 20.0, "{nothing} dBm");
}

#[test]
fn the_noise_floor_can_hold_the_grid() {
    let (mut page, mut app) = start();
    let noise = app.noise.db.unwrap();
    assert!((-116.0..-108.0).contains(&noise), "{noise}");
    let set_to = app.settings.grid;
    toggle(&mut page, &mut app, "nf-follow");
    let grid = app.grid();
    assert!((grid.floor - (noise - 5.0)).abs() <= 1.0, "{grid:?} with noise at {noise}");
    assert_eq!(grid.ceiling, set_to.ceiling);
    toggle(&mut page, &mut app, "nf-delta");
    assert_eq!(app.grid().ceiling - app.grid().floor, set_to.ceiling - set_to.floor);
}

#[test]
fn peaks_blobs_and_the_grid_can_be_turned_off() {
    let (mut page, mut app) = start();
    page.click(page.get(Role::Button, "Setup"));
    step(&mut page, &mut app);
    let blobs = app.blobs.0.len();
    page.click(page.get(Role::Button, "Pause")); // so that only the peaks change
    step(&mut page, &mut app);
    let with = page.render();
    toggle(&mut page, &mut app, "peaks");
    let without = page.render();
    let r = page.document().element_rect(app.nodes.panadapter).unwrap();
    let places = (0..r.h as u32).flat_map(|y| (0..r.w as u32).map(move |x| (x, y)));
    let changed = places.filter(|&(x, y)| with.pixel(x, y) != without.pixel(x, y)).count();
    assert!(changed > 500, "{changed} pixels are peaks");
    page.click(page.get(Role::Button, "Resume"));
    step(&mut page, &mut app);

    assert_eq!(blobs, 3);
    toggle(&mut page, &mut app, "blobs");
    run(&mut page, &mut app, 0.1);
    assert!(app.blobs.0.is_empty());

    assert!(page.document().element_rect(node(&page, "db3")).is_some());
    toggle(&mut page, &mut app, "grid");
    assert!(page.document().element_rect(node(&page, "db3")).is_none());
}

#[test]
fn every_fft_size_window_and_averaging_works_live() {
    let (mut page, mut app) = start();
    for (id, values) in [
        ("fft", &["1024", "32768"][..]),
        ("window", &["rectangular", "hann", "flat-top", "hamming", "kaiser", "blackman-harris-7"]),
        ("pan-averaging", &["none", "recursive", "window"]),
        ("wf-averaging", &["none", "recursive", "window"]),
        ("pan-detector", &["rosenfell", "average", "sample", "rms"]),
        ("palette", &["spectran", "gray", "sea", "fire", "green"]),
    ] {
        for value in values {
            set(&mut page, &mut app, id, value);
            run(&mut page, &mut app, 0.4);
            assert_eq!(app.line.len(), app.settings.fft);
            assert!(app.line.iter().all(|db| db.is_finite()), "{id} {value}");
        }
    }
}

#[test]
fn layouts_show_what_they_say() {
    let (mut page, mut app) = start();
    let shown = |page: &Page, app: &App| {
        [app.nodes.panadapter, app.nodes.fall].map(|n| page.document().element_rect(n).is_some_and(|r| r.h > 1.0))
    };
    assert_eq!(shown(&page, &app), [true, true]);
    set(&mut page, &mut app, "layout", "panadapter");
    assert_eq!(shown(&page, &app), [true, false]);
    set(&mut page, &mut app, "layout", "waterfall");
    assert_eq!(shown(&page, &app), [false, true]);
}

#[test]
fn setup_opens_and_closes() {
    let (mut page, mut app) = start();
    let open = |page: &Page, app: &App| page.document().element_rect(app.nodes.panel).is_some();
    for expected in [true, false] {
        page.click(page.get(Role::Button, "Setup"));
        step(&mut page, &mut app);
        assert_eq!(open(&page, &app), expected);
    }
}

#[test]
fn frequencies_read_as_on_a_radio() {
    assert_eq!(dotted(14_074_000.4), "14.074.000");
    assert_eq!(dotted(7_005_020.0), "7.005.020");
}

#[test]
fn every_control_is_reachable_in_a_small_window() {
    let (mut page, _app) = start();
    page.resize(820.0, 560.0);
    for id in ["go-voice", "layout", "center", "setup"] {
        let r = page.document().element_rect(node(&page, id)).unwrap();
        assert!(r.x >= 0.0 && r.x + r.w <= 820.0 && r.y + r.h <= 560.0 && r.w > 45.0, "#{id} is at {r:?}");
    }
}

#[test]
fn frequency_labels_keep_apart_when_there_is_little_room() {
    let (mut page, mut app) = start();
    page.resize(820.0, 560.0);
    page.click(page.get(Role::Button, "Setup"));
    step(&mut page, &mut app);
    app.stale = true; // as the next row makes it, now that the display's narrower
    step(&mut page, &mut app);
    let labels: Vec<f32> =
        app.nodes.ticks.iter().filter_map(|&n| page.document().element_rect(n)).map(|r| r.x).collect();
    assert!(labels.len() >= 3, "{labels:?}");
    assert!(labels.windows(2).all(|w| w[1] - w[0] > 60.0), "{labels:?}");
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
    let (mut page, mut app) = start();
    app.keep_in(page.document_mut(), file.clone());
    page.click(page.get(Role::Button, "FT8"));
    step(&mut page, &mut app);
    set(&mut page, &mut app, "wf-period", "12");
    set(&mut page, &mut app, "palette", "fire");
    set(&mut page, &mut app, "layout", "waterfall");
    toggle(&mut page, &mut app, "peaks");
    assert!(!file.exists(), "saved before the changes were over");
    run(&mut page, &mut app, 1.0);

    let (mut next_page, mut next) = start();
    next.keep_in(next_page.document_mut(), file.clone());
    assert_eq!(next.state(next_page.document()), app.state(page.document()));
    assert_eq!((next.tuned, next.view), (14_074_000.0, app.view));
    assert_eq!((next.settings.period, next.settings.show_peaks), (0.2, false));
    assert_eq!(next.passband(), (14_074_000.0, 14_077_000.0));
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}

#[test]
fn closing_saves_at_once() {
    let file = temporary("closed");
    let (mut page, mut app) = start();
    app.keep_in(page.document_mut(), file.clone());
    set(&mut page, &mut app, "wf-period", "12");
    app.save(page.document(), true);
    assert!(std::fs::read_to_string(&file).unwrap().contains("wf-period 12\n"));
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}

#[test]
fn mode_keys_set_the_mode_and_show_it() {
    let (mut page, mut app) = start();
    page.click(page.get(Role::Button, "LSB"));
    step(&mut page, &mut app);
    assert_eq!(app.passband(), (app.tuned - 2700.0, app.tuned));
    let pressed = |page: &Page, id| page.document().attr(node(page, id), "aria-pressed") == Some("true");
    assert!(pressed(&page, "key-lsb") && !pressed(&page, "key-cw"));
    page.click(page.get(Role::Button, "FT8"));
    step(&mut page, &mut app);
    assert!(pressed(&page, "key-digu") && !pressed(&page, "key-lsb"));
}

#[test]
fn the_old_default_fill_gives_way_once() {
    let file = temporary("fill");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    for (text, gradient) in [("pan-gradient on\n", false), ("look 2\npan-gradient on\n", true)] {
        std::fs::write(&file, text).unwrap();
        let (mut page, mut app) = start();
        app.keep_in(page.document_mut(), file.clone());
        assert_eq!(app.settings.gradient, gradient);
    }
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}

#[test]
fn an_empty_waterfall_is_black() {
    let (mut page, _app) = start();
    let r = page.document().element_rect(node(&page, "fall")).unwrap();
    let image = page.render();
    assert_eq!(image.pixel((r.x + 40.0) as u32, (r.y + r.h - 40.0) as u32), [0, 0, 0, 255]);
}

#[test]
fn a_damaged_file_does_no_harm() {
    let (mut page, mut app) = start();
    let before = app.state(page.document());
    app.restore(page.document_mut(), "tuned NaN\nspan inf\nfft 7\npalette mauve\nwf-period x\ntuned\nnothing 3\n\u{0}\n");
    assert_eq!(app.state(page.document()), before);
    app.restore(page.document_mut(), "tuned 1e30\nlow -5\nspan 0\nwf-period 9000\n");
    run(&mut page, &mut app, 0.2);
    assert_eq!(app.tuned, View::ALL.freq(1.0));
    assert_eq!(app.view, View { low: View::ALL.low, span: MIN_SPAN });
    assert_eq!(app.settings.period, 1.0);
}

#[test]
fn reset_restores_the_controls_and_keeps_the_station() {
    let (mut page, mut app) = start();
    page.click(page.get(Role::Button, "FT8"));
    step(&mut page, &mut app);
    set(&mut page, &mut app, "fft", "8192");
    toggle(&mut page, &mut app, "nf-follow");
    app.hear(page.document_mut(), app.nodes.reset, EventKind::Activated);
    assert_eq!(controls(page.document()), app.defaults);
    assert_eq!((app.settings.fft, app.settings.follow_noise), (4096, None));
    assert_eq!(app.tuned, 14_074_000.0);
}
