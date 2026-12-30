//! The dial: the frequency tuned and how strong it is, and the mode and filter it's heard with.

use super::dotted;
use super::parts::{picker, strip};
use super::theme::{FILAMENT, LEGEND, condensed, din, rgb, rgba};
use crate::app::App;
use rune::{El, col, row, text};

/// The mode keys: each one's name, its mode, what it says, and the filter that comes with it, in hertz.
const MODES: [(&str, &str, &str, &str); 5] = [
    ("key-lsb", "lsb", "LSB", "2700"),
    ("key-usb", "usb", "USB", "2700"),
    ("key-cw", "cw", "CW", "500"),
    ("key-am", "am", "AM", "6000"),
    ("key-digu", "digu", "DIGU", "3000"),
];

pub fn view(app: &App) -> El {
    let tuned = text(dotted(app.receiver.tuned()))
        .key("tuned")
        .role("status")
        .label("Tuned frequency")
        .font(condensed(62.0).tracking(1.0).lh(54.0))
        .color(rgb(FILAMENT))
        .text_shadow(0.0, 0.0, 16.0, rgba(0xff_963c, 0.45))
        .min_w(228.0)
        .h(50.0)
        .nowrap();
    let (dbm, _) = app.figures;
    let figure = |words: String| {
        text(words).font(din(16.0).lh(21.0)).color(rgb(LEGEND)).text_shadow(0.0, 1.0, 2.0, rgb(0x00_0000)).nowrap()
    };
    let signal =
        col().key("signal").w(104.0).pb(3.0).child(figure(s_units(dbm))).child(figure(format!("{dbm:.0} dBm")));

    let set = app.controls.choice("mode");
    let keys = MODES.iter().map(|&(id, mode, words, filter)| {
        (id, words, mode == set, move |app: &mut App| {
            app.controls.set("filter", filter);
            app.set("mode", mode);
        })
    });
    let modes =
        row().gap(14.0).items_center().child(strip("Mode", keys.collect())).child(picker(app, "filter", "Filter"));
    col().key("dial").gap(10.0).child(row().gap(18.0).items_end().child(tuned).child(signal)).child(modes)
}

/// A level as an S-meter shows it on HF: S9 is -73 dBm, and each S-unit 6 dB.
fn s_units(dbm: f32) -> String {
    let over = dbm + 73.0;
    if over >= 5.0 {
        format!("S9+{:.0}", (over / 10.0).round().max(1.0) * 10.0)
    } else {
        format!("S{:.0}", (9.0 + over / 6.0).round().clamp(0.0, 9.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s_units_are_the_usual_ones() {
        let shown = [-127.0, -121.0, -79.0, -73.0, -63.0, -53.0].map(s_units);
        assert_eq!(shown, ["S0", "S1", "S8", "S9", "S9+10", "S9+20"]);
    }
}
