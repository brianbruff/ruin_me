//! How spectra are shown over time, as OpenHPSDR Thetis does it: averaged for the panadapter and, apart from that, for
//! the waterfall, with peaks that hang over the panadapter's trace and then drop.

use std::collections::VecDeque;

/// Power as decibels.
pub fn decibels(power: f32) -> f32 {
    10.0 * power.max(1e-20).log10()
}

/// How spectra are averaged.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Averaging {
    #[default]
    None,
    /// Power eases to its new level.
    Recursive,
    /// The mean power of the last while.
    Window,
    /// Decibels ease to their new level: quieter noise, and stations that fade evenly.
    LogRecursive,
}

impl Averaging {
    pub fn named(name: &str) -> Averaging {
        match name {
            "none" => Averaging::None,
            "recursive" => Averaging::Recursive,
            "window" => Averaging::Window,
            _ => Averaging::LogRecursive,
        }
    }
}

/// Averages each bin of a spectrum over time.
#[derive(Default)]
pub struct Smoother {
    mode: Averaging,
    /// Power for each bin, or decibels when averaging those.
    state: Vec<f32>,
    /// What a time window holds, and its sum.
    recent: VecDeque<Vec<f32>>,
    sum: Vec<f64>,
}

impl Smoother {
    /// Takes in the power in each bin, `dt` seconds after the last, averaged over about `seconds`.
    pub fn push(&mut self, power: &[f32], dt: f32, mode: Averaging, seconds: f32) {
        if self.state.len() != power.len() || self.mode != mode {
            let log = mode == Averaging::LogRecursive;
            *self = Smoother {
                mode,
                state: if log { power.iter().copied().map(decibels).collect() } else { power.to_vec() },
                recent: VecDeque::new(),
                sum: vec![0.0; power.len()],
            };
        }
        let toward = 1.0 - (-dt / seconds.max(1e-3)).exp();
        match mode {
            Averaging::None => self.state.copy_from_slice(power),
            Averaging::Recursive => {
                for (state, power) in self.state.iter_mut().zip(power) {
                    *state += (power - *state) * toward;
                }
            }
            Averaging::LogRecursive => {
                for (state, &power) in self.state.iter_mut().zip(power) {
                    *state += (decibels(power) - *state) * toward;
                }
            }
            Averaging::Window => {
                let keep = ((seconds / dt).round() as usize).max(1);
                self.recent.push_back(power.to_vec());
                self.sum.iter_mut().zip(power).for_each(|(sum, &p)| *sum += f64::from(p));
                while self.recent.len() > keep {
                    let old = self.recent.pop_front().unwrap();
                    self.sum.iter_mut().zip(old).for_each(|(sum, p)| *sum -= f64::from(p));
                }
                let count = self.recent.len() as f64;
                self.state.iter_mut().zip(&self.sum).for_each(|(state, sum)| *state = (sum / count) as f32);
            }
        }
    }

    /// The average now, in decibels.
    pub fn read(&self, out: &mut Vec<f32>) {
        out.clear();
        match self.mode {
            Averaging::LogRecursive => out.extend_from_slice(&self.state),
            _ => out.extend(self.state.iter().copied().map(decibels)),
        }
    }
}

/// The highest each bin has been lately: held a while, then dropping.
#[derive(Default)]
pub struct Peaks {
    pub db: Vec<f32>,
    /// Seconds since each was reached.
    ages: Vec<f32>,
}

impl Peaks {
    /// Peaks that start from `line`.
    pub fn from(line: &[f32]) -> Peaks {
        Peaks { db: line.to_vec(), ages: vec![0.0; line.len()] }
    }

    /// Follows `line`, `dt` seconds after the last, holding for `hold` seconds and dropping `drop` decibels a second.
    pub fn push(&mut self, line: &[f32], dt: f32, hold: f32, drop: f32) {
        if self.db.len() != line.len() {
            *self = Peaks::from(line);
        }
        for ((peak, age), &line) in self.db.iter_mut().zip(&mut self.ages).zip(line) {
            *age += dt;
            if *age > hold {
                *peak -= drop * dt;
            }
            if line >= *peak {
                (*peak, *age) = (line, 0.0);
            }
        }
    }
}

/// The noise's level: what most bins are near, eased over a couple of seconds so that it doesn't jump about.
#[derive(Default)]
pub struct NoiseFloor {
    pub db: Option<f32>,
    sorted: Vec<f32>,
}

impl NoiseFloor {
    pub fn push(&mut self, line: &[f32], dt: f32) {
        self.sorted.clear();
        self.sorted.extend_from_slice(line);
        // Under the middle: stations take up some of the band, and are all over the noise.
        let at = self.sorted.len() * 2 / 5;
        let (_, &mut now, _) = self.sorted.select_nth_unstable_by(at, f32::total_cmp);
        let db = self.db.get_or_insert(now);
        *db += (now - *db) * (1.0 - (-dt / 0.7).exp());
    }

    /// Starts over, for spectra of another kind.
    pub fn reset(&mut self) {
        self.db = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 0.01;

    fn power(db: f32) -> f32 {
        10f32.powf(db / 10.0)
    }

    /// What `mode` over 0.1 s reads `seconds` after a step from -100 dB to -50.
    fn step(mode: Averaging, seconds: f32) -> f32 {
        let mut smoother = Smoother::default();
        for _ in 0..100 {
            smoother.push(&[power(-100.0)], DT, mode, 0.1);
        }
        for _ in 0..(seconds / DT).round() as u32 {
            smoother.push(&[power(-50.0)], DT, mode, 0.1);
        }
        let mut out = Vec::new();
        smoother.read(&mut out);
        out[0]
    }

    #[test]
    fn each_kind_of_averaging_eases_as_it_should() {
        for (mode, after, expected) in [
            (Averaging::None, 0.01, -50.0),
            (Averaging::LogRecursive, 0.1, -68.4), // 63% of the way, in decibels
            (Averaging::Recursive, 0.1, -52.0),    // 63% of the power
            (Averaging::Window, 0.05, -53.0),      // half the window
            (Averaging::Window, 0.1, -50.0),
        ] {
            let db = step(mode, after);
            assert!((db - expected).abs() < 0.1, "{db} dB {after} s into {mode:?}");
        }
    }

    #[test]
    fn peaks_hold_and_then_drop_at_the_rate_set() {
        let mut peaks = Peaks::default();
        let mut run = |db: f32, seconds: f32| {
            (0..(seconds / DT).round() as u32).for_each(|_| peaks.push(&[db], DT, 0.105, 6.0));
            peaks.db[0]
        };
        assert_eq!(run(-40.0, 1.0), -40.0);
        assert_eq!(run(-100.0, 0.1), -40.0);
        let after = run(-100.0, 5.0); // at 6 dB/s
        assert!((after + 70.0).abs() < 0.1, "{after}");
        assert!((run(-100.0, 10.0) + 100.0).abs() < 0.1, "rests on the line");
    }

    #[test]
    fn stations_do_not_move_the_noise_floor() {
        let mut line = vec![-110.0; 1000];
        line[..200].fill(-60.0);
        let mut floor = NoiseFloor::default();
        floor.push(&line, DT);
        assert_eq!(floor.db, Some(-110.0));
    }
}
