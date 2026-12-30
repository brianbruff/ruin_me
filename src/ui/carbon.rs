//! The faceplate's carbon fiber: a 2/2 twill, where each tow goes over two and under two, a step along from the last.

use rune::Pixels;
use std::cell::OnceCell;

/// A tile's pixels across and down.
const TILE: usize = 48;
/// Tows to a tile, each way.
const TOWS: usize = 4;

/// The tile, drawn the first time it's asked for.
pub fn pixels() -> Pixels {
    thread_local!(static PIXELS: OnceCell<Pixels> = const { OnceCell::new() });
    PIXELS.with(|pixels| pixels.get_or_init(|| Pixels::from_rgba(TILE as u32, TILE as u32, tile())).clone())
}

/// Draws a tile that repeats without a seam: RGBA.
fn tile() -> Vec<u8> {
    let tow = TILE / TOWS;
    (0..TILE * TILE)
        .flat_map(|i| {
            let (x, y) = (i % TILE, i / TILE);
            let (column, row) = (x / tow, y / tow);
            let upright = (column + row) % TOWS < 2;
            // Where this is across the tow on top, and along the two crossings it's on top for, from -1 to 1.
            let middle = |at: usize, size: usize| (at as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let (across, along) = if upright {
                let first = (TOWS - column % TOWS) % TOWS * tow;
                (middle(x % tow, tow), middle((y + TILE - first) % TILE, 2 * tow))
            } else {
                let first = (TOWS + 2 - row % TOWS) % TOWS * tow;
                (middle(y % tow, tow), middle((x + TILE - first) % TILE, 2 * tow))
            };
            // Tows are round, and dive under others at their ends. Light from above catches those that lie across it.
            let round = (1.0 - across * across * 0.75) * (1.0 - along * along * 0.62);
            // Single fibers show along them.
            let fiber = if (if upright { x } else { y }) % 3 == 0 { 0.86 } else { 1.0 };
            let light = 11.0 + if upright { 24.0 } else { 47.0 } * round * fiber;
            [light as u8, light as u8, (light * 1.04) as u8, 255]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tow_goes_over_two_and_under_two() {
        let (pixels, tow) = (tile(), TILE / TOWS);
        let at = |column: usize, row: usize| pixels[((row * tow + tow / 2) * TILE + column * tow + tow / 2) * 4];
        for row in 0..TOWS {
            // The tows that lie across are the bright ones.
            assert_eq!((0..TOWS).filter(|&column| at(column, row) > 36).count(), 2);
        }
    }
}
