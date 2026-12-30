//! What part of the band is in view, and drawing it: rows of decibels to RGBA pixels.

use crate::radio::{CENTER, SAMPLE_RATE};

/// The least that can be zoomed in to, in hertz.
pub const MIN_SPAN: f64 = 3_000.0;
const LOWEST: f64 = CENTER - SAMPLE_RATE / 2.0;

/// Which of the bins that share a column it shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Detector {
    /// The strongest, so that no narrow station drops out between two columns.
    #[default]
    Peak,
    /// The strongest and the weakest in turn where the bins go up and down, as noise does, and the strongest elsewhere.
    Rosenfell,
    /// The mean of their decibels.
    Average,
    /// The middle one.
    Sample,
    /// The mean of their power.
    Rms,
}

impl Detector {
    pub fn named(name: &str) -> Detector {
        match name {
            "rosenfell" => Detector::Rosenfell,
            "average" => Detector::Average,
            "sample" => Detector::Sample,
            "rms" => Detector::Rms,
            _ => Detector::Peak,
        }
    }

    fn pick(self, bins: &[f32], column: usize) -> f32 {
        let highest = || bins.iter().copied().fold(f32::MIN, f32::max);
        let count = bins.len() as f32;
        match self {
            Detector::Peak => highest(),
            Detector::Rosenfell => {
                let rises = bins.windows(2).any(|w| w[1] > w[0]);
                let falls = bins.windows(2).any(|w| w[1] < w[0]);
                if rises && falls && column % 2 == 1 {
                    bins.iter().copied().fold(f32::MAX, f32::min)
                } else {
                    highest()
                }
            }
            Detector::Average => bins.iter().sum::<f32>() / count,
            Detector::Sample => bins[bins.len() / 2],
            Detector::Rms => 10.0 * (bins.iter().map(|db| 10f32.powf(db / 10.0)).sum::<f32>() / count).log10(),
        }
    }
}

/// The frequencies in view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The left edge, in hertz.
    pub low: f64,
    /// Hertz from the left edge to the right.
    pub span: f64,
}

impl View {
    pub const ALL: View = View { low: LOWEST, span: SAMPLE_RATE };

    /// `span` hertz around `center`, or as near to it as the band's edges let it be.
    pub fn around(center: f64, span: f64) -> View {
        let span = span.clamp(MIN_SPAN, SAMPLE_RATE);
        let low = (center - span / 2.0).clamp(LOWEST, LOWEST + SAMPLE_RATE - span);
        View { low, span }
    }

    /// The frequency `x` of the way across.
    pub fn freq(&self, x: f64) -> f64 {
        self.low + x * self.span
    }

    /// How far across `freq` is: 0 at the left edge, 1 at the right.
    pub fn x(&self, freq: f64) -> f64 {
        (freq - self.low) / self.span
    }

    /// Shows `factor` times as much, with the frequency at `x` staying where it is.
    pub fn zoom(&self, factor: f64, x: f64) -> View {
        let span = (self.span * factor).clamp(MIN_SPAN, SAMPLE_RATE);
        View::around(self.freq(x) + (0.5 - x) * span, span)
    }

    /// Round frequencies in view to label, about `most` of them or fewer.
    pub fn ticks(&self, most: f64) -> impl Iterator<Item = f64> + use<> {
        let step = [500.0, 1e3, 2e3, 5e3, 10e3, 20e3, 50e3]
            .into_iter()
            .find(|s| self.span / s <= most)
            .unwrap_or(100e3);
        let (first, end) = ((self.low / step).ceil() as i64, self.low + self.span);
        (first..).map(move |i| i as f64 * step).take_while(move |f| *f <= end)
    }

    /// The part of `row` in view, as `out.len()` columns: what `detector` picks of the bins in each, or a blend of the
    /// nearest two where there are more columns than bins.
    pub fn columns(&self, row: &[f32], detector: Detector, out: &mut [f32]) {
        // Bin i is centered on i bins above the lowest frequency.
        let per_hz = row.len() as f64 / SAMPLE_RATE;
        let first = (self.low - LOWEST) * per_hz;
        let step = self.span * per_hz / out.len() as f64;
        let last = row.len() - 1;
        for (i, out) in out.iter_mut().enumerate() {
            let from = first + i as f64 * step;
            *out = if step > 1.0 {
                let a = (from as usize).min(last);
                let b = ((from + step) as usize).clamp(a + 1, row.len());
                detector.pick(&row[a..b], i)
            } else {
                let at = from + step / 2.0;
                let a = (at as usize).min(last);
                let k = (at - a as f64) as f32;
                row[a] + (row[(a + 1).min(last)] - row[a]) * k.clamp(0.0, 1.0)
            };
        }
    }
}

/// The colors for 256 levels, weakest first.
pub struct Palette([[u8; 4]; 256]);

impl Palette {
    pub fn named(name: &str) -> Palette {
        match name {
            "fire" => Palette::through(&[0x05_0308, 0x3b_0a3f, 0x9c_1f3c, 0xec_6a1f, 0xff_cf4a, 0xff_ffee]),
            "green" => Palette::through(&[0x02_0805, 0x05_3018, 0x0b_7a35, 0x4f_d65c, 0xee_ffdc]),
            "gray" => Palette::through(&[0x00_0000, 0xff_ffff]),
            "sea" => Palette::through(&[0x03_0818, 0x0a_2a66, 0x0e_7fa8, 0x4f_d6a0, 0xff_d84a, 0xff_6a2a, 0xff_f4e6]),
            "spectran" => Palette::through(&[0x00_0000, 0x00_0070, 0x20_20ff, 0xff_ff00, 0xff_8000, 0xf0_f0f0]),
            // Thetis's "Enhanced".
            _ => Palette::through(&[
                0x00_0000, 0x00_00ff, 0x00_ffff, 0x00_ff00, 0xff_ff00, 0xff_0000, 0xff_00ff, 0xc0_7cff,
            ]),
        }
    }

    /// Evenly spaced `stops` (0xRRGGBB), and the colors between them.
    fn through(stops: &[u32]) -> Palette {
        Palette(std::array::from_fn(|i| {
            let at = i as f32 / 255.0 * (stops.len() - 1) as f32;
            let a = (at as usize).min(stops.len() - 2);
            let channel = |shift: u32| {
                let [from, to] = [stops[a], stops[a + 1]].map(|c| (c >> shift & 0xff) as f32);
                (from + (to - from) * (at - a as f32)).round() as u8
            };
            [channel(16), channel(8), channel(0), 255]
        }))
    }

    /// The color of `level`, from 0 to 1.
    pub fn at(&self, level: f32) -> [u8; 4] {
        self.0[(level * 255.0) as usize & 0xff]
    }
}

/// The decibels shown as the palette's first color and its last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    pub floor: f32,
    pub ceiling: f32,
}

impl Levels {
    pub fn level(&self, db: f32) -> f32 {
        // A ceiling set under the floor would turn it upside down.
        ((db - self.floor) / (self.ceiling - self.floor).max(1.0)).clamp(0.0, 1.0)
    }

    /// The multiples of `step` between the two.
    pub fn steps(&self, step: f32) -> impl Iterator<Item = f32> + use<> {
        let ceiling = self.ceiling;
        ((self.floor / step).floor() as i32 + 1..).map(move |i| i as f32 * step).take_while(move |db| *db < ceiling)
    }
}

/// The waterfall, newest row at the top: RGBA, a pixel tall for each row, which has the levels it's shown between.
/// Rows still to come are the weakest color.
pub fn waterfall<'a>(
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
        const LINE: [f32; 3] = [255.0, 246.0, 226.0];
        const PEAKS: [f32; 3] = [255.0, 208.0, 150.0];
        const NOISE: [f32; 3] = [255.0, 226.0, 170.0];
        const GRID: [f32; 3] = [255.0, 232.0, 200.0];
        const GRID_ALPHA: f32 = 0.09;
        // Light that's stronger the higher it reaches, so that what's behind the noise still shows.
        let fill_alpha = |row: usize| 0.08 + 0.72 * (1.0 - row as f32 / height as f32);
        const FILL: [f32; 3] = [255.0, 176.0, 84.0];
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
            for row in 0..highest.min(height) {
                if across[row] || upright[x] {
                    let i = (row * width + x) * 4;
                    pixels[i..i + 4].copy_from_slice(&[GRID[0] as u8, GRID[1] as u8, GRID[2] as u8, (GRID_ALPHA * 255.0) as u8]);
                }
            }
            let lowest = noise.map_or(line_span.1, |at| line_span.1.max(at + 1.0)).ceil() as usize;
            for row in lowest.min(height)..height {
                let i = (row * width + x) * 4;
                pixels[i..i + 4].copy_from_slice(&unders[row][usize::from(upright[x])]);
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
    fn zooming_keeps_the_frequency_under_the_pointer() {
        let view = View::around(14_100_000.0, 60_000.0);
        let near = view.zoom(0.5, 0.3);
        assert_eq!(near.span, 30_000.0);
        assert!((near.freq(0.3) - view.freq(0.3)).abs() < 1e-3);
    }

    #[test]
    fn the_view_stays_in_the_band() {
        assert_eq!(View::ALL.zoom(4.0, 0.9), View::ALL);
        assert_eq!(View::around(0.0, 50_000.0).low, View::ALL.low);
        let top = View::around(1e9, 50_000.0);
        assert_eq!(top.freq(1.0), View::ALL.freq(1.0));
    }

    #[test]
    fn a_one_bin_station_shows_at_its_frequency_at_any_zoom() {
        let mut row = vec![-110.0; 4096];
        let freq = 14_074_000.0;
        row[((freq - View::ALL.low) / SAMPLE_RATE * 4096.0).round() as usize] = -50.0;
        let mut out = vec![0.0; 1000];
        for span in [192_000.0, 48_000.0, 6_000.0] {
            let view = View::around(freq + 1000.0, span);
            view.columns(&row, Detector::Peak, &mut out);
            let (x, &db) = out.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
            assert!(db > -52.0, "{db} dB at {span}");
            let error = view.freq((x as f64 + 0.5) / 1000.0) - freq;
            assert!(error.abs() < SAMPLE_RATE / 4096.0 + span / 1000.0, "{error} Hz off at {span}");
        }
    }

    #[test]
    fn the_newest_row_is_at_the_top() {
        let rows = [vec![-20.0; 64], vec![-120.0; 64]];
        let levels = Levels { floor: -120.0, ceiling: -20.0 };
        let palette = Palette::named("gray");
        let rows = rows.iter().map(|row| (&row[..], levels));
        let pixels = waterfall(rows, View::ALL, Detector::Peak, &palette, (4, 3));
        let reds: Vec<u8> = pixels.chunks(16).map(|line| line[0]).collect();
        assert_eq!(reds, [255, 0, 0]);
    }

    #[test]
    fn detectors_pick_what_they_say() {
        let bins = [-100.0, -60.0, -80.0];
        let picked = |name| [0, 1].map(|column| Detector::named(name).pick(&bins, column));
        assert_eq!(picked("peak"), [-60.0, -60.0]);
        assert_eq!(picked("rosenfell"), [-60.0, -100.0]);
        assert_eq!(picked("average"), [-80.0, -80.0]);
        assert_eq!(picked("sample"), [-60.0, -60.0]);
        assert!((picked("rms")[0] + 64.7).abs() < 0.1);
    }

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

    #[test]
    fn grid_lines_are_round_levels_inside_the_edges() {
        let levels = Levels { floor: -125.0, ceiling: -90.0 };
        assert_eq!(levels.steps(10.0).collect::<Vec<_>>(), [-120.0, -110.0, -100.0]);
    }
}
