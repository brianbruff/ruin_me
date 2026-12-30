//! The S-meter: a needle, and the level in figures beside the frequency.

use super::{find, write};
use ruin::{Document, NodeId};

/// Seconds from one figure to the next: any more often and they can't be read.
const EVERY: f64 = 0.25;

pub struct Meter {
    needle: NodeId,
    figures: NodeId,
    /// When the figures were last written.
    written: f64,
}

impl Meter {
    pub fn find(doc: &Document) -> Result<Meter, String> {
        Ok(Meter { needle: find(doc, "needle")?, figures: find(doc, "signal")?, written: f64::MIN })
    }

    pub fn draw(&mut self, doc: &mut Document, dbm: f32, time: f64) {
        // Around the pivot that the page's needle is drawn from.
        doc.set_attr(self.needle, "transform", Some(&format!("rotate({:.1} 110 162)", angle(dbm))));
        if time >= self.written + EVERY {
            self.written = time;
            write(doc, self.figures, &format!("{}\n{dbm:.0} dBm", s_units(dbm)));
        }
    }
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

/// How far the S-meter's needle turns for a level, in degrees from upright. Its scale has S0 to S9 on a little more
/// than half, and the 60 dB over S9 on the rest, as in the page.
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
    fn s_units_are_the_usual_ones() {
        let shown = [-127.0, -121.0, -79.0, -73.0, -63.0, -53.0].map(s_units);
        assert_eq!(shown, ["S0", "S1", "S8", "S9", "S9+10", "S9+20"]);
    }

    #[test]
    fn the_needle_points_at_its_scale() {
        assert_eq!([-127.0, -13.0].map(angle), [-41.0, 41.0]);
        assert!((angle(-73.0) - 4.92).abs() < 0.01);
        assert_eq!([-200.0, 20.0].map(angle), [-43.0, 43.0]);
    }
}
