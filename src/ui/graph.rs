//! The panadapter's picture: a trace, its peaks, the noise floor and the grid, as RGBA pixels.

use super::color::{Levels, Palette};

const LINE: [f32; 3] = [255.0, 246.0, 226.0];
const PEAKS: [f32; 3] = [255.0, 208.0, 150.0];
const NOISE: [f32; 3] = [255.0, 226.0, 170.0];
const GRID: [f32; 3] = [255.0, 232.0, 200.0];
const GRID_ALPHA: f32 = 0.09;
const FILL: [f32; 3] = [255.0, 176.0, 84.0];

/// The panadapter: what it shows, each in decibels for each column but `noise`.
pub struct Graph<'a> {
    pub line: &'a [f32],
    pub peaks: Option<&'a [f32]>,
    pub noise: Option<f32>,
    pub levels: Levels,
    /// Decibels between the grid's lines, and where its upright ones are, from 0 to 1.
    pub grid: Option<(f32, Vec<f64>)>,
    pub palette: &'a Palette,
    pub fill: bool,
    /// Fill with the palette's colors by level, not one color.
    pub gradient: bool,
    pub fill_peaks: bool,
    /// How thick the line is, in pixels.
    pub thickness: f32,
}

/// A color, not multiplied by its alpha, from 0 to 255 and 0 to 1.
type Paint = ([f32; 3], f32);

impl Graph<'_> {
    /// Draws it: RGBA, `line.len()` wide and see-through where there's nothing.
    pub fn draw(&self, height: usize) -> Vec<u8> {
        // Light that's stronger the higher it reaches, so that what's behind the noise still shows.
        let fill_alpha = |row: usize| 0.08 + 0.72 * (1.0 - row as f32 / height as f32);
        let width = self.line.len();
        let y = |db: f32| (1.0 - self.levels.level(db)) * height as f32;
        let curve = |row: &[f32]| row.iter().map(|&db| y(db)).collect::<Vec<f32>>();
        let line = curve(self.line);
        let peaks = self.peaks.map(curve);
        let noise = self.noise.map(y);
        let mut across = vec![false; height];
        let mut upright = vec![false; width];
        if let Some((step, columns)) = &self.grid {
            for db in self.levels.steps(*step) {
                across[(y(db) as usize).min(height - 1)] = true;
            }
            for x in columns {
                upright[((x * width as f64) as usize).min(width - 1)] = true;
            }
        }
        let fills: Vec<[f32; 3]> = (0..height)
            .map(|y| {
                let [r, g, b, _] = self.palette.at(0.12 + 0.88 * (1.0 - y as f32 / height as f32));
                if self.gradient { [r, g, b].map(f32::from) } else { FILL }
            })
            .collect();

        // Under the curves there's only the grid and the fill, the same in every column.
        let under = |row: usize, grid: bool| {
            let mut paint: Paint = ([0.0; 3], 0.0);
            if grid {
                over(&mut paint, GRID, GRID_ALPHA);
            }
            if self.fill {
                over(&mut paint, fills[row], fill_alpha(row));
            }
            bytes(paint)
        };
        let unders: Vec<[[u8; 4]; 2]> = (0..height).map(|row| [under(row, across[row]), under(row, true)]).collect();

        let mut pixels = vec![0; width * height * 4];
        for x in 0..width {
            let line_span = span(&line, x, self.thickness);
            let peak_span = peaks.as_ref().map(|p| span(p, x, 1.0));
            // Over the curves there's only the grid.
            let highest = peak_span.map_or(line_span.0, |p| p.0.min(line_span.0));
            let highest = noise.map_or(highest, |at| highest.min(at - 1.0)).max(0.0) as usize;
            for (row, &across) in across.iter().enumerate().take(highest) {
                if across || upright[x] {
                    let i = (row * width + x) * 4;
                    pixels[i..i + 4].copy_from_slice(&[
                        GRID[0] as u8,
                        GRID[1] as u8,
                        GRID[2] as u8,
                        (GRID_ALPHA * 255.0) as u8,
                    ]);
                }
            }
            let lowest = noise.map_or(line_span.1, |at| line_span.1.max(at + 1.0)).ceil() as usize;
            for (row, under) in unders.iter().enumerate().skip(lowest) {
                let i = (row * width + x) * 4;
                pixels[i..i + 4].copy_from_slice(&under[usize::from(upright[x])]);
            }
            for row in highest..lowest.min(height) {
                let (top, bottom) = (row as f32, row as f32 + 1.0);
                let covered = |(from, to): (f32, f32)| (bottom.min(to) - top.max(from)).clamp(0.0, 1.0);
                let mut paint: Paint = ([0.0; 3], 0.0);
                if across[row] || upright[x] {
                    over(&mut paint, GRID, GRID_ALPHA);
                }
                if self.fill {
                    over(&mut paint, fills[row], fill_alpha(row) * covered((line[x], height as f32)));
                }
                if let (Some(peaks), Some(peak_span)) = (&peaks, peak_span) {
                    if self.fill_peaks {
                        over(&mut paint, PEAKS, 0.28 * covered((peaks[x], line[x])));
                    }
                    over(&mut paint, PEAKS, 0.6 * covered(peak_span));
                }
                if let Some(at) = noise
                    && x / 6 % 2 == 0
                {
                    over(&mut paint, NOISE, 0.45 * covered((at - 0.5, at + 0.5)));
                }
                over(&mut paint, LINE, covered(line_span));
                let i = (row * width + x) * 4;
                pixels[i..i + 4].copy_from_slice(&bytes(paint));
            }
        }
        pixels
    }
}

/// The top and bottom of a line through `heights` in column `x`. It spans halfway to each neighbor, so that it's
/// unbroken where it's steep.
fn span(heights: &[f32], x: usize, thickness: f32) -> (f32, f32) {
    let here = heights[x];
    let sides = [x.saturating_sub(1), (x + 1).min(heights.len() - 1)].map(|side| (here + heights[side]) / 2.0);
    let half = thickness * 0.65;
    (here.min(sides[0]).min(sides[1]) - half, here.max(sides[0]).max(sides[1]) + half)
}

fn bytes(([r, g, b], alpha): Paint) -> [u8; 4] {
    [r as u8, g as u8, b as u8, (alpha * 255.0) as u8]
}

/// Puts `color` over what's in `paint`.
fn over(paint: &mut Paint, color: [f32; 3], alpha: f32) {
    if alpha > 0.0 {
        let out = alpha + paint.1 * (1.0 - alpha);
        for (under, color) in paint.0.iter_mut().zip(color) {
            *under = (color * alpha + *under * paint.1 * (1.0 - alpha)) / out;
        }
        paint.1 = out;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_graph_draws_its_line_at_its_level() {
        let palette = Palette::named("gray");
        let graph = Graph {
            line: &[-50.0; 10],
            peaks: Some(&[-20.0; 10]),
            noise: None,
            levels: Levels { floor: -100.0, ceiling: 0.0 },
            grid: None,
            palette: &palette,
            fill: false,
            gradient: false,
            fill_peaks: false,
            thickness: 1.0,
        };
        let pixels = graph.draw(100);
        let drawn: Vec<usize> = (0..100).filter(|y| pixels[(y * 10 + 5) * 4 + 3] > 60).collect();
        assert_eq!(drawn, [19, 20, 49, 50]);
    }
}
