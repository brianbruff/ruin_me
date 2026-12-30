//! The S-meter: a lit dial with a needle.

use super::theme::{SEAM, din, rgb, rgba};
use crate::app::App;
use rune::{Align, Color, El, LineCap, Path, Shadow, Shape, el, text};

const SIZE: [f32; 2] = [206.0, 116.0];
/// What the needle turns about, under the face, and how far from it the scale is.
const PIVOT: [f32; 2] = [103.0, 151.6];
const RADIUS: f32 = 110.4;

/// The scale's marks: a level, and what it's called.
const MARKS: [(f32, &str); 16] = [
    (-127.0, ""),
    (-121.0, "1"),
    (-115.0, ""),
    (-109.0, "3"),
    (-103.0, ""),
    (-97.0, "5"),
    (-91.0, ""),
    (-85.0, "7"),
    (-79.0, ""),
    (-73.0, "9"),
    (-63.0, ""),
    (-53.0, "+20"),
    (-43.0, ""),
    (-33.0, "+40"),
    (-23.0, ""),
    (-13.0, "+60"),
];

/// The scale's black up to S9, and red over it.
fn ink(dbm: f32) -> Color {
    rgb(if dbm <= -73.0 { 0x2b_2228 } else { 0xb3_302c })
}

/// The place `radius` from the pivot that the needle points at for a level.
fn at(dbm: f32, radius: f32) -> [f32; 2] {
    let (sin, cos) = angle(dbm).to_radians().sin_cos();
    [PIVOT[0] + radius * sin, PIVOT[1] - radius * cos]
}

pub fn view(app: &App) -> El {
    let layer = || el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    let needle = Shape::new().stroke(vec![PIVOT, [PIVOT[0], 35.6]], 1.5, rgb(0x23_1a1c));
    let hub = Path::from_svg("M75 116A30 22.5 0 0 1 131 116Z");
    let lamp = [(0.0, rgb(0xff_f6da)), (0.55, rgb(0xf6_dfa9)), (1.0, rgb(0xdc_b273))];
    let face = el()
        .size(SIZE[0], SIZE[1])
        .clip_rounded(7.0)
        .radius(7.0)
        .radial_gradient([0.5, 0.08], [SIZE[0] * 0.95, SIZE[1] * 0.95], lamp)
        .shape(scale())
        .children(MARKS.iter().filter(|mark| !mark.1.is_empty()).map(|&(dbm, name)| {
            let [x, y] = at(dbm, RADIUS + 18.0);
            label(name, ink(dbm)).w(36.0).align(Align::Center).absolute(x - 18.0, y - 7.0)
        }))
        .child(label("S", ink(-73.0)).absolute(15.0, 94.0))
        .child(label("dB", ink(0.0)).pin(None, Some(94.0), Some(15.0), None))
        .child(
            layer()
                .key("needle")
                .shape(needle)
                .origin(PIVOT[0] / SIZE[0], PIVOT[1] / SIZE[1])
                .rotate(angle(app.receiver.signal()).to_radians()),
        )
        .child(layer().key("hub").shape(Shape::new().fill_path(&hub, rgb(0x23_1f2b))));
    let light = |y, blur, color| Shadow { x: 0.0, y, blur, spread: 0.0, color, inset: false };
    el().key("meter")
        .role("img")
        .label("S-meter")
        .padding(4.0)
        .radius(10.0)
        .fill(rgb(SEAM))
        .box_shadow(light(1.0, 0.0, rgba(0xff_ffff, 0.16)))
        .box_shadow(light(0.0, 26.0, rgba(0xff_c46e, 0.13)))
        .child(face)
}

fn label(words: &str, color: Color) -> El {
    text(words).font(din(11.5)).color(color)
}

/// The arcs and their marks.
fn scale() -> Shape {
    let arc =
        |from: f32, to: f32| (0..=24).map(|i| at(from + (to - from) * i as f32 / 24.0, RADIUS)).collect::<Vec<_>>();
    let arcs = Shape::new().stroke(arc(-127.0, -73.0), 1.2, ink(-73.0)).stroke(arc(-73.0, -13.0), 1.7, ink(0.0));
    MARKS.iter().fold(arcs, |scale, &(dbm, name)| {
        let long = if name.is_empty() { 4.7 } else { 8.4 };
        let width = if dbm <= -73.0 { 1.2 } else { 1.7 };
        scale.line(at(dbm, RADIUS), at(dbm, RADIUS + long), width, LineCap::Butt, ink(dbm))
    })
}

/// How far the S-meter's needle turns for a level, in degrees from upright. Its scale has S0 to S9 on a little more
/// than half, and the 60 dB over S9 on the rest.
fn angle(dbm: f32) -> f32 {
    let over = dbm + 73.0;
    let part = if over <= 0.0 { 0.56 * (1.0 + over / 54.0) } else { 0.56 + 0.44 * over / 60.0 };
    // It rests a little under the scale, and stops a little past it.
    (part * 82.0 - 41.0).clamp(-43.0, 43.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_needle_points_at_its_scale() {
        assert_eq!([-127.0, -13.0].map(angle), [-41.0, 41.0]);
        assert!((angle(-73.0) - 4.92).abs() < 0.01);
        assert_eq!([-200.0, 20.0].map(angle), [-43.0, 43.0]);
    }
}
