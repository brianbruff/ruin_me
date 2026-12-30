//! Peak blobs: a dot and a reading on each of the strongest stations, which can hang there a while and then drop.

/// How far a trace has to fall from a peak, and rise to it, for it to be a station and not noise.
const PROMINENCE: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blob {
    /// In hertz.
    pub freq: f64,
    pub db: f32,
    /// Seconds since it was reached.
    age: f32,
}

/// What the user sets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Holding {
    /// The most there may be.
    pub count: usize,
    /// Seconds they stay after their station's gone. 0 is not at all.
    pub hold: f32,
    /// Decibels a second they drop after that, or `None` to go at once.
    pub drop: Option<f32>,
}

#[derive(Default)]
pub struct Blobs(pub Vec<Blob>);

impl Blobs {
    /// Follows `columns`, a trace's decibels at the frequencies `freq` gives, `dt` seconds after the last.
    pub fn push(&mut self, columns: &[f32], freq: impl Fn(usize) -> f64, dt: f32, holding: Holding) {
        // Those that were there: held, then dropping until the trace meets them.
        let width = (freq(1) - freq(0)).max(f64::MIN_POSITIVE);
        self.0.retain_mut(|blob| {
            blob.age += dt;
            if blob.age <= holding.hold {
                return holding.hold > 0.0;
            }
            let Some(drop) = holding.drop.filter(|_| holding.hold > 0.0) else { return false };
            blob.db -= drop * dt;
            let column = ((blob.freq - freq(0)) / width).round();
            let under = if column >= 0.0 { columns.get(column as usize) } else { None };
            under.is_some_and(|&db| blob.db > db)
        });
        for (column, db) in maxima(columns) {
            let new = Blob { freq: freq(column), db, age: 0.0 };
            let near = |b: &&mut Blob| (b.freq - new.freq).abs() < width * 10.0;
            match self.0.iter_mut().find(near) {
                Some(old) if new.db >= old.db => *old = new,
                Some(_) => {}
                None => self.0.push(new),
            }
        }
        self.0.sort_by(|a, b| b.db.total_cmp(&a.db));
        self.0.truncate(holding.count);
    }
}

/// The tops of `columns` that stand out by `PROMINENCE` on both sides.
fn maxima(columns: &[f32]) -> Vec<(usize, f32)> {
    let mut found = Vec::new();
    let (mut low, mut high) = (f32::MAX, (0, f32::MIN));
    let mut rising = false;
    for (i, &db) in columns.iter().enumerate() {
        if rising {
            if db > high.1 {
                high = (i, db);
            } else if db < high.1 - PROMINENCE {
                found.push(high);
                (rising, low) = (false, db);
            }
        } else {
            low = low.min(db);
            if db > low + PROMINENCE {
                (rising, high) = (true, (i, db));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 100 columns, 10 Hz apart, of noise with stations in them.
    fn columns(stations: &[(usize, f32)]) -> Vec<f32> {
        let mut columns: Vec<f32> = (0..100).map(|i| -110.0 + (i % 3) as f32).collect();
        for &(at, db) in stations {
            columns[at] = db;
        }
        columns
    }

    fn push(blobs: &mut Blobs, stations: &[(usize, f32)], dt: f32, holding: Holding) -> Vec<(f64, f32)> {
        blobs.push(&columns(stations), |i| i as f64 * 10.0, dt, holding);
        blobs.0.iter().map(|b| (b.freq, b.db)).collect()
    }

    #[test]
    fn the_strongest_stations_get_blobs_and_noise_gets_none() {
        let holding = Holding { count: 2, hold: 0.0, drop: None };
        let stations = [(20, -80.0), (50, -60.0), (80, -70.0)];
        assert_eq!(push(&mut Blobs::default(), &stations, 0.1, holding), [(500.0, -60.0), (800.0, -70.0)]);
        assert_eq!(push(&mut Blobs::default(), &[], 0.1, holding), []);
    }

    #[test]
    fn held_blobs_stay_and_then_drop_to_the_trace() {
        let holding = Holding { count: 3, hold: 1.0, drop: Some(10.0) };
        let mut blobs = Blobs::default();
        push(&mut blobs, &[(50, -60.0)], 0.1, holding);
        assert_eq!(push(&mut blobs, &[], 0.9, holding), [(500.0, -60.0)]);
        assert_eq!(push(&mut blobs, &[], 1.0, holding), [(500.0, -70.0)]);
        assert_eq!(push(&mut blobs, &[], 5.0, holding), []);
    }

    #[test]
    fn blobs_go_at_once_when_they_do_not_drop() {
        let holding = Holding { count: 3, hold: 1.0, drop: None };
        let mut blobs = Blobs::default();
        push(&mut blobs, &[(50, -60.0)], 0.1, holding);
        assert_eq!(push(&mut blobs, &[], 0.9, holding).len(), 1);
        assert_eq!(push(&mut blobs, &[], 0.2, holding), []);
    }
}
