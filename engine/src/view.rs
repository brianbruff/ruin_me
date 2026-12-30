//! What part of the band is in view, and a spectrum's bins as that many columns.

use crate::{CENTER, SAMPLE_RATE};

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
        let step =
            [500.0, 1e3, 2e3, 5e3, 10e3, 20e3, 50e3].into_iter().find(|s| self.span / s <= most).unwrap_or(100e3);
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
    fn detectors_pick_what_they_say() {
        let bins = [-100.0, -60.0, -80.0];
        let picked = |name| [0, 1].map(|column| Detector::named(name).pick(&bins, column));
        assert_eq!(picked("peak"), [-60.0, -60.0]);
        assert_eq!(picked("rosenfell"), [-60.0, -100.0]);
        assert_eq!(picked("average"), [-80.0, -80.0]);
        assert_eq!(picked("sample"), [-60.0, -60.0]);
        assert!((picked("rms")[0] + 64.7).abs() < 0.1);
    }
}
