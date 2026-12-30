//! The window's components: a file for each, with a function that makes it from what the app's state is.

mod bench;
mod carbon;
mod color;
mod dial;
mod embers;
mod graph;
mod meter;
mod panadapter;
mod parts;
mod scope;
mod setup;
mod theme;
mod waterfall;

pub use bench::{PRESETS, Preset};
pub use color::{Levels, Palette};
pub use panadapter::Panadapter;
pub use waterfall::Waterfall;

use crate::app::App;
use rune::{Cx, El, Pixels, col, el, row};
use theme::{SEAM, clear, rgb, rgba};

/// The window.
pub fn view(app: &App, cx: &mut Cx<App>) -> El {
    let mut main = row().w_full().grow(1.0).min_h(0.0).child(scope::view(app, cx.is_reduced_motion()));
    if app.setup_open {
        main = main.child(setup::view(app));
    }
    let mut window = col().w_full().h_full().fill(rgb(SEAM)).child(main).child(faceplate(app));
    if let Some(id) = app.picking {
        window = window.child(parts::options(app, id));
    }
    window
}

/// Carbon fiber under lacquer: a sheen across it, and light falling off toward the bottom.
fn faceplate(app: &App) -> El {
    let sheen = [
        (0.0, clear(0xff_ffff)),
        (0.18, clear(0xff_ffff)),
        (0.34, rgba(0xff_f6e8, 0.10)),
        (0.46, rgba(0xff_ffff, 0.02)),
        (0.70, clear(0xff_ffff)),
        (0.88, rgba(0xff_f6e8, 0.06)),
        (1.0, clear(0xff_ffff)),
    ];
    let layer = || el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().a11y_hidden();
    row()
        .key("faceplate")
        .w_full()
        .flex_wrap()
        .items_center()
        .gaps(14.0, 30.0)
        .px(22.0)
        .pt(16.0)
        .pb(18.0)
        .shadow(-3.0, 10.0, rgba(0x00_0000, 0.6))
        .child(layer().key("weave").pixels_tile(&carbon::pixels(), [16.0, 16.0]))
        .child(layer().key("falloff").gradient(clear(0x00_0000), rgba(0x00_0000, 0.42)))
        .child(layer().key("sheen").linear_gradient(104_f32.to_radians(), sheen))
        .child(layer().key("edge").border_sides([1.0, 0.0, 0.0, 0.0], rgba(0xff_ffff, 0.22)))
        .child(meter::view(app))
        .child(dial::view(app))
        .child(bench::view(app))
}

/// How large the panadapter is.
pub fn panadapter_size(app: &App) -> [f32; 2] {
    [app.scope[0], scope::heights(app).0]
}

/// Shows `rgba` in `pixels` from the next frame on.
fn show(pixels: &Pixels, (width, height): (usize, usize), rgba: Vec<u8>) {
    pixels.set(width as u32, height as u32, rgba);
}

/// `14074000.0` as `14.074.000`, as radios show it.
fn dotted(freq: f64) -> String {
    let hz = freq.round() as u64;
    format!("{}.{:03}.{:03}", hz / 1_000_000, hz / 1000 % 1000, hz % 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frequencies_read_as_on_a_radio() {
        assert_eq!(dotted(14_074_000.4), "14.074.000");
        assert_eq!(dotted(7_005_020.0), "7.005.020");
    }
}
