//! What components are made of: buttons, sliders, checkboxes and pickers.

use super::theme::{CREAM, FADED, FILAMENT, LEGEND, PLATE, PLATE_DEEP, PLATE_LIT, SEAM, clear, din, rgb, rgba};
use crate::app::App;
use crate::controls;
use rune::{Align, Cursor, Drag, El, Key, KeyEvent, Shadow, Shape, Side, col, el, row, text};

const CORNER: f32 = 3.0;
const THUMB: [f32; 2] = [10.0, 18.0];

/// Text in the panel's color.
pub fn legend(words: &str) -> El {
    text(words).font(din(14.0)).color(rgb(LEGEND)).nowrap()
}

fn shadow(y: f32, blur: f32, hex: u32, alpha: f32, inset: bool) -> Shadow {
    Shadow { x: 0.0, y, blur, spread: 0.0, color: rgba(hex, alpha), inset }
}

/// A key on the faceplate, raised, or pushed in and lit. Its corners are as in a strip of them.
fn key(id: &str, lit: bool, corners: [f32; 4], face: El) -> El {
    let (top, bottom) = if lit { (0x0d_0d0e, 0x1a_1b1d) } else { (0x43_464a, 0x29_2b2e) };
    let shadows = if lit {
        [shadow(2.0, 4.0, 0x00_0000, 0.5, true), shadow(1.0, 0.0, 0xff_ffff, 0.12, false)]
    } else {
        [shadow(1.0, 0.0, 0xff_ffff, 0.2, true), shadow(1.0, 2.0, 0x00_0000, 0.35, false)]
    };
    let [first, second] = shadows;
    row()
        .key(id)
        .h(32.0)
        .px(13.0)
        .center()
        .corners(corners)
        .gradient(rgb(top), rgb(bottom))
        .border(1.0, rgb(SEAM))
        .box_shadow(first)
        .box_shadow(second)
        .hover_brightness(1.2)
        .press_brightness(0.8)
        .focus_ring(2.0, 1.0, rgb(FILAMENT))
        .focusable(true)
        .cursor(Cursor::Pointer)
        .child(face)
}

fn face(words: &str, lit: bool) -> El {
    let face = legend(words).inert();
    if lit { face.color(rgb(FILAMENT)).text_shadow(0.0, 0.0, 9.0, rgba(0xff_a046, 0.6)) } else { face }
}

pub fn button(id: &str, words: &str, lit: bool, press: impl Fn(&mut App) + 'static) -> El {
    key(id, lit, [CORNER; 4], face(words, lit)).role("button").label(words).on_press(press)
}

/// Keys side by side, as one strip: each one's name, what it says, whether it's lit and what it does.
pub fn strip<F: Fn(&mut App) + 'static>(label: &str, keys: Vec<(&'static str, &'static str, bool, F)>) -> El {
    let last = keys.len() - 1;
    row().role("group").label(label).children(keys.into_iter().enumerate().map(|(i, (id, words, lit, press))| {
        let round = |at| if i == at { CORNER } else { 0.0 };
        let (left, right) = (round(0), round(last));
        key(id, lit, [left, right, right, left], face(words, lit)).role("button").label(words).on_press(press)
    }))
}

/// A slider that's `part` of the way along, from 0 to 1, and as wide as there's room for.
pub fn slider(id: &str, label: &str, part: f64, step: f64, slide: impl Fn(&mut App, f64) + Clone + 'static) -> El {
    let part = part.clamp(0.0, 1.0) as f32;
    let (drag, key) = (slide.clone(), slide);
    let track = |hex| el().h(4.0).radius(2.0).fill(rgb(hex));
    let thumb = el()
        .size(THUMB[0], THUMB[1])
        .radius(2.0)
        .linear_gradient(90_f32.to_radians(), [(0.0, rgb(0xd8_cbb0)), (0.45, rgb(0xff_f6e0)), (1.0, rgb(0xb9_aa8c))])
        .box_shadow(shadow(1.0, 3.0, 0x00_0000, 0.6, false));
    row()
        .key(id)
        .role("slider")
        .label(label)
        .range_value(f64::from(part) * 100.0, 0.0, 100.0)
        .grow(1.0)
        .h(20.0)
        .items_center()
        .radius(2.0)
        .focus_ring(2.0, 1.0, rgb(FILAMENT))
        .focusable(true)
        .cursor(Cursor::Pointer)
        .on_drag(move |app: &mut App, at: &mut Drag, _| {
            let room = (at.w - THUMB[0]).max(1.0);
            drag(app, f64::from(((at.x - THUMB[0] / 2.0) / room).clamp(0.0, 1.0)));
        })
        .on_step(move |app: &mut App, steps, _| key(app, (f64::from(part) + step * f64::from(steps)).clamp(0.0, 1.0)))
        // The thumb's between two parts of the track that share what's left of it.
        .child(track(0xc9_a56a).grow(part.max(1e-4)).inert())
        .child(thumb.inert())
        .child(track(SEAM).grow((1.0 - part).max(1e-4)).inert())
}

/// The slider of the control `id`.
pub fn control_slider(app: &App, id: &'static str, label: &str, (min, max, step): (f32, f32, f32)) -> El {
    let part = |value: f32| f64::from((value - min) / (max - min));
    slider(id, label, part(app.controls.number(id)), f64::from(step / (max - min)), move |app, part| {
        app.set(id, &(f64::from(min) + part * f64::from(max - min)).to_string());
    })
}

pub fn checkbox(app: &App, id: &'static str, label: &str) -> El {
    let on = app.controls.on(id);
    let mut square = el().size(16.0, 16.0).radius(2.0).inert();
    square = if on {
        let tick = vec![[3.5, 8.5], [6.7, 11.6], [12.5, 4.8]];
        square.fill(rgb(FILAMENT)).shape(Shape::new().stroke(tick, 2.0, rgb(0x2b_1c10)))
    } else {
        square.fill(rgb(SEAM)).border(1.0, rgb(0x5a_5d61))
    };
    row()
        .key(id)
        .role("checkbox")
        .label(label)
        .checked(on)
        .gap(10.0)
        .items_center()
        .radius(2.0)
        .focus_ring(2.0, 2.0, rgb(FILAMENT))
        .focusable(true)
        .cursor(Cursor::Pointer)
        .on_press(move |app: &mut App| app.toggle(id))
        .child(square)
        .child(legend(label).inert())
}

/// A key that shows what the choice `id` is set to, and its options when it's pressed.
pub fn picker(app: &App, id: &'static str, label: &str) -> El {
    let set = app.controls.choice(id);
    let name = controls::options(id).iter().find(|option| option.0 == set).map_or("", |option| option.1);
    let arrow = Shape::new().stroke(vec![[1.0, 3.0], [4.5, 6.5], [8.0, 3.0]], 1.5, rgb(LEGEND));
    let face = row()
        .grow(1.0)
        .gap(8.0)
        .items_center()
        .justify_between()
        .inert()
        .child(legend(name))
        .child(el().size(9.0, 9.0).shape(arrow));
    key(id, false, [CORNER; 4], face)
        .role("combobox")
        .label(label)
        .a11y_value(name)
        .expanded(app.picking == Some(id))
        .on_press(move |app: &mut App| app.picking = Some(id))
        .on_key(move |app: &mut App, event: &KeyEvent, _| pick_next(app, id, event))
}

/// Up and down go through a choice's options.
fn pick_next(app: &mut App, id: &'static str, event: &KeyEvent) -> bool {
    let options = controls::options(id);
    let at = options.iter().position(|option| option.0 == app.controls.choice(id)).unwrap_or(0);
    let next = match event.key {
        Key::Up => at.saturating_sub(1),
        Key::Down => (at + 1).min(options.len() - 1),
        _ => return false,
    };
    app.set(id, options[next].0);
    true
}

/// The options of the choice `id`, over the rest of the window.
pub fn options(app: &App, id: &'static str) -> El {
    let set = app.controls.choice(id);
    let option = |&(value, name): &(&'static str, &'static str)| {
        let chosen = value == set;
        row()
            .key(format!("{id}-{value}"))
            .role("option")
            .label(name)
            .a11y_selected(chosen)
            .px(10.0)
            .h(28.0)
            .items_center()
            .radius(2.0)
            .fill(if chosen { rgb(PLATE_LIT) } else { clear(PLATE_LIT) })
            .hover_fill(rgb(if chosen { PLATE_LIT } else { PLATE }))
            .cursor(Cursor::Pointer)
            .on_press(move |app: &mut App| {
                app.set(id, value);
                app.picking = None;
            })
            .child(legend(name).color(rgb(if chosen { CREAM } else { LEGEND })).inert())
    };
    col()
        .key("options")
        .role("listbox")
        .min_w(110.0)
        .padding(4.0)
        .radius(CORNER)
        .fill(rgb(PLATE_DEEP))
        .border(1.0, rgb(SEAM))
        .box_shadow(shadow(6.0, 18.0, 0x00_0000, 0.5, false))
        .focusable(true)
        .on_key(move |app: &mut App, event: &KeyEvent, _| match event.key {
            Key::Enter => app.picking.take().is_some(),
            _ => pick_next(app, id, event),
        })
        .modal(true, |app: &mut App| app.picking = None)
        .anchored(id, Side::Bottom, Align::Start, 4.0)
        .children(controls::options(id).iter().map(option))
}

/// Text beside a control, in a quieter color.
pub fn faded(words: &str) -> El {
    legend(words).color(rgb(FADED))
}
