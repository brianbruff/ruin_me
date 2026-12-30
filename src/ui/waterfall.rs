//! The waterfall: a row for each spectrum, newest at the top.

use super::color::{Levels, Palette};
use super::panadapter::mark;
use super::{Settings, find, inside, rect, show};
use ruin::{Document, NodeId};
use sdr_engine::{Detector, HISTORY, Receiver, View};

/// The picture's size, stretched to fit the page: a pixel tall for each row.
const SIZE: (usize, usize) = (1200, HISTORY);

pub struct Waterfall {
    pub node: NodeId,
    marker: NodeId,
    filter: NodeId,
}

impl Waterfall {
    pub fn find(doc: &Document) -> Result<Waterfall, String> {
        Ok(Waterfall {
            node: find(doc, "fall")?,
            marker: find(doc, "fall-marker")?,
            filter: find(doc, "fall-passband")?,
        })
    }

    pub fn draw(&self, doc: &mut Document, receiver: &Receiver, settings: &Settings, view: View) {
        let grid = settings.levels(receiver.noise());
        let rows = receiver.rows().iter().map(|row| {
            let levels = if settings.fall_as_grid {
                grid
            } else if settings.agc {
                Levels { floor: row.low - settings.agc_offset, ceiling: settings.fall.ceiling }
            } else {
                settings.fall
            };
            (&row.db[..], levels)
        });
        show(doc, "app://waterfall", SIZE, paint(rows, view, settings.fall_detector, &settings.palette, SIZE));
        doc.set_class(self.marker, "off", !settings.marker_on_fall);
        doc.set_class(self.filter, "off", !settings.filter_on_fall);
        mark(doc, receiver, view, self.marker, self.filter);
    }

    /// How long ago a place on the page was heard, if it's in the waterfall.
    pub fn reading(&self, doc: &Document, settings: &Settings, (x, y): (f32, f32)) -> Option<String> {
        let shown = rect(doc, self.node);
        let rows = (y - shown.y) / shown.h * SIZE.1 as f32;
        inside(shown, x, y).then(|| format!("{:.0} s ago", rows * settings.receiver.period))
    }
}

/// The waterfall, newest row at the top: RGBA, a pixel tall for each row, which has the levels it's shown between.
/// Rows still to come are the weakest color.
fn paint<'a>(
    rows: impl Iterator<Item = (&'a [f32], Levels)>,
    view: View,
    detector: Detector,
    palette: &Palette,
    (width, height): (usize, usize),
) -> Vec<u8> {
    let mut pixels = palette.at(0.0).repeat(width * height);
    let mut columns = vec![0.0; width];
    for ((row, levels), line) in rows.zip(pixels.chunks_exact_mut(width * 4)) {
        view.columns(row, detector, &mut columns);
        for (pixel, &db) in line.as_chunks_mut::<4>().0.iter_mut().zip(&columns) {
            *pixel = palette.at(levels.level(db));
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::super::color::Palette;
    use super::*;

    #[test]
    fn the_newest_row_is_at_the_top() {
        let rows = [vec![-20.0; 64], vec![-120.0; 64]];
        let levels = Levels { floor: -120.0, ceiling: -20.0 };
        let palette = Palette::named("gray");
        let rows = rows.iter().map(|row| (&row[..], levels));
        let pixels = paint(rows, View::ALL, Detector::Peak, &palette, (4, 3));
        let reds: Vec<u8> = pixels.chunks(16).map(|line| line[0]).collect();
        assert_eq!(reds, [255, 0, 0]);
    }
}
