//! The scope: the panadapter and the waterfall, the frequencies between them, and a cursor over them both.

use super::theme::{CREAM, FILAMENT, din, rgb, rgba};
use super::{dotted, panadapter, waterfall};
use crate::app::App;
use rune::{Align, Cursor, Drag, El, Key, KeyEvent, Phase, WheelEvent, col, el, row, text};
use sdr_engine::View;

/// The axis's height.
const AXIS: f32 = 26.0;
/// Pixels a press moves before it's a drag rather than a click.
const SLOP: f32 = 4.0;
/// How wide the box of a label is that's centered on a place.
pub const LABEL: f32 = 80.0;

/// How tall the panadapter and the waterfall are, in a scope this tall.
pub fn heights(app: &App) -> (f32, f32) {
    let room = (app.scope[1] - AXIS).max(2.0);
    match app.controls.choice("layout") {
        "panadapter" => (room, 0.0),
        "waterfall" => (0.0, room),
        _ => (room * 0.52, room * 0.48),
    }
}

/// The frequencies there's room to label.
pub fn ticks(view: View, width: f32) -> Vec<f64> {
    view.ticks(f64::from(width / 75.0).min(10.0)).collect()
}

/// `text` in the middle of a box that's centered on `x`.
pub fn centered(label: El, x: f32) -> El {
    label.w(LABEL).align(Align::Center).absolute(x - LABEL / 2.0, 0.0).inert()
}

pub fn view(app: &App, still: bool) -> El {
    let (above, below) = heights(app);
    let mut scope = col()
        .key("scope")
        .role("img")
        .label("Panadapter and waterfall")
        .grow(1.0)
        .min_w(0.0)
        .clip_soft(0.0)
        .fill(rgb(0x00_0000))
        .cursor(Cursor::Crosshair)
        .focusable(true)
        .focus_ring(2.0, -2.0, rgb(FILAMENT))
        .on_layout(|app: &mut App, [_, _, w, h]| app.scope = [w.max(1.0), h.max(1.0)])
        .on_drag(|app: &mut App, at: &mut Drag, _| drag(app, at))
        .on_wheel(|app: &mut App, wheel: WheelEvent, _| zoom(app, wheel))
        .on_pointer_move_local(|app: &mut App, at, _| app.pointer = Some([at.x, at.y]))
        .on_hover_change(|app: &mut App, over, _| {
            if !over {
                app.pointer = None;
            }
        })
        .on_key(|app: &mut App, event: &KeyEvent, _| {
            let step = if event.mods.shift { 1000.0 } else { 100.0 };
            match event.key {
                Key::Left => app.step(-step),
                Key::Right => app.step(step),
                _ => return false,
            }
            true
        });
    if above > 0.0 {
        scope = scope.child(panadapter::view(app, above, still));
    }
    scope = scope.child(axis(app));
    if below > 0.0 {
        scope = scope.child(waterfall::view(app, below));
    }
    if let Some(at) = app.pointer {
        scope = scope.child(cursor(app, at));
    }
    scope
}

fn axis(app: &App) -> El {
    let tick = |freq: f64| {
        let label = text(format!("{:.1}", freq / 1e3)).key(format!("tick-{freq:.0}")).font(din(13.0));
        centered(label, app.view.x(freq) as f32 * app.scope[0]).mt(5.0).color(rgb(0xf3_d9b4))
    };
    row()
        .key("axis")
        .w_full()
        .h(AXIS)
        .fill(rgb(0x12_0c08))
        .inert()
        .children(ticks(app.view, app.scope[0]).into_iter().map(tick))
}

/// The tuned line and the filter.
pub fn marks(app: &App, filter: bool, marker: bool) -> Vec<El> {
    let width = app.scope[0];
    let x = |freq: f64| app.view.x(freq) as f32 * width;
    let (low, high) = app.receiver.passband();
    let bar = |key: &str, left: f32, wide: f32| {
        el().key(key).pin(Some(left), Some(0.0), None, Some(0.0)).w(wide).inert().a11y_hidden()
    };
    let mut marks = Vec::new();
    if filter {
        marks.push(bar("passband", x(low), x(high) - x(low)).fill(rgba(0xff_ba78, 0.17)));
    }
    if marker {
        marks.push(bar("marker", x(app.receiver.tuned()), 1.0).fill(rgba(0xff_f6e2, 0.8)));
    }
    marks
}

/// A line under the pointer, with the frequency there, and the level or how long ago it was.
fn cursor(app: &App, [x, y]: [f32; 2]) -> El {
    let (width, (above, below)) = (app.scope[0], heights(app));
    let freq = dotted(app.view.freq(f64::from(x / width)));
    let words = if y < above {
        let levels = app.settings.levels(app.receiver.noise());
        format!("{freq}   {:.0} dBm", levels.ceiling - y / above * (levels.ceiling - levels.floor))
    } else if y >= above + AXIS {
        format!("{freq}   {:.0} s ago", waterfall::age(&app.settings, (y - above - AXIS) / below))
    } else {
        freq
    };
    let label = row()
        .key("cursor-text")
        .px(9.0)
        .py(4.0)
        .radius(3.0)
        .fill(rgba(0x12_0b06, 0.88))
        .child(text(words).font(din(13.0)).color(rgb(CREAM)).nowrap());
    let flip = x > width * 0.8;
    el().key("cursor")
        .pin(Some(x), Some(0.0), None, Some(0.0))
        .w(1.0)
        .fill(rgba(0xff_f3d6, 0.5))
        .inert()
        .child(label.pin((!flip).then_some(10.0), Some(14.0), flip.then_some(10.0), None))
}

/// A click tunes, and a drag moves what's in view.
fn drag(app: &mut App, at: &mut Drag) {
    app.pointer = Some([at.x, at.y]);
    if at.phase == Phase::Down {
        app.dragged_from = app.view;
        at.data = 0.0;
        return;
    }
    if at.dx.abs() > SLOP {
        at.data = 1.0;
    }
    let from = app.dragged_from;
    if at.data > 0.0 {
        app.look(View::around(from.freq(0.5) - f64::from(at.dx / at.w.max(1.0)) * from.span, from.span));
    } else if at.phase == Phase::Up {
        app.tune(app.view.freq(f64::from(at.x / at.w.max(1.0)).clamp(0.0, 1.0)));
    }
}

/// Zooms about the pointer, or pans when scrolled sideways.
fn zoom(app: &mut App, wheel: WheelEvent) -> bool {
    let width = app.scope[0];
    let at = f64::from(wheel.x / width).clamp(0.0, 1.0);
    let view = app.view.zoom((-f64::from(wheel.dy) * 0.003).exp(), at);
    app.look(View::around(view.freq(0.5 - f64::from(wheel.dx / width)), view.span));
    true
}
