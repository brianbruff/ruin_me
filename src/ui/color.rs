//! Levels to colors.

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_lines_are_round_levels_inside_the_edges() {
        let levels = Levels { floor: -125.0, ceiling: -90.0 };
        assert_eq!(levels.steps(10.0).collect::<Vec<_>>(), [-120.0, -110.0, -100.0]);
    }
}
