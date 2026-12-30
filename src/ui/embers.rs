//! Embers that rise and drift across the picture behind the panadapter, as on briankeating.net's résumé page.

use std::f32::consts::TAU;

const COUNT: usize = 70;
/// How far across they start: over the mountain and to its right. The wind takes them left.
const FROM: f32 = 0.55;

/// Places and speeds are in parts of the picture, and `radius` in the page's pixels.
struct Spark {
    x: f32,
    y: f32,
    radius: f32,
    rise: f32,
    drift: f32,
    phase: f32,
}

pub struct Embers {
    sparks: Vec<Spark>,
    random: u32,
}

impl Embers {
    pub fn new() -> Embers {
        let mut embers = Embers { sparks: Vec::new(), random: 0x2545_f491 };
        for _ in 0..COUNT {
            let y = embers.random();
            let spark = embers.spark(y);
            embers.sparks.push(spark);
        }
        embers
    }

    /// From 0 to 1.
    fn random(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random as f32 / u32::MAX as f32
    }

    fn spark(&mut self, y: f32) -> Spark {
        Spark {
            x: FROM + self.random() * (1.1 - FROM),
            y,
            radius: 0.6 + 1.7 * self.random(),
            rise: 0.03 + 0.06 * self.random(),
            drift: 0.012 + 0.03 * self.random(),
            phase: self.random() * TAU,
        }
    }

    /// Moves them on by `dt` seconds. Those that leave start again from the bottom.
    pub fn drift(&mut self, dt: f32) {
        for i in 0..self.sparks.len() {
            let s = &mut self.sparks[i];
            s.phase += 1.6 * dt;
            s.y -= s.rise * dt;
            s.x -= (s.drift + 0.008 * s.phase.sin()) * dt;
            if s.y < -0.03 || s.x < -0.02 {
                self.sparks[i] = self.spark(1.03);
            }
        }
    }

    /// Draws them behind what's in `pixels`, which are RGBA, `width` wide and shown `scale` times as large, across and
    /// down.
    pub fn draw(&self, pixels: &mut [u8], width: usize, scale: (f32, f32)) {
        let height = pixels.len() / 4 / width;
        for s in &self.sparks {
            // They flicker, and go out toward the top.
            let glow = (1.6 * s.y).clamp(0.0, 1.0) * (0.5 + 0.4 * (1.7 * s.phase).sin());
            let (cx, cy) = (s.x * width as f32, s.y * height as f32);
            for (color, strength, size) in [([255.0, 206.0, 112.0], 1.0, 1.0), ([255.0, 122.0, 28.0], 0.5, 3.4)] {
                let radius = s.radius * size;
                let (rx, ry) = (radius / scale.0, radius / scale.1);
                let range = |c: f32, r: f32, end: usize| {
                    (c - r - 1.0).max(0.0) as usize..((c + r + 2.0).max(0.0) as usize).min(end)
                };
                for y in range(cy, ry, height) {
                    for x in range(cx, rx, width) {
                        let (dx, dy) = ((x as f32 + 0.5 - cx) * scale.0, (y as f32 + 0.5 - cy) * scale.1);
                        // Its edge is soft, and so is the whole halo.
                        let inside = radius - (dx * dx + dy * dy).sqrt();
                        let covered =
                            if size > 1.0 { (inside / radius * 1.6).min(1.0) } else { (inside + 0.5).min(1.0) };
                        if covered > 0.0 {
                            let i = (y * width + x) * 4;
                            under(&mut pixels[i..i + 4], color, glow * strength * covered);
                        }
                    }
                }
            }
        }
    }
}

/// Puts `color` behind `pixel`, neither multiplied by its alpha.
fn under(pixel: &mut [u8], color: [f32; 3], alpha: f32) {
    let front = f32::from(pixel[3]) / 255.0;
    let behind = alpha * (1.0 - front);
    let all = front + behind;
    if behind <= 0.0 {
        return;
    }
    for (channel, color) in pixel.iter_mut().zip(color) {
        *channel = ((f32::from(*channel) * front + color * behind) / all) as u8;
    }
    pixel[3] = (all * 255.0) as u8;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embers_rise_and_start_again() {
        let mut embers = Embers::new();
        let before: f32 = embers.sparks.iter().map(|s| s.y).sum();
        embers.drift(0.1);
        assert!(embers.sparks.iter().map(|s| s.y).sum::<f32>() < before);
        for _ in 0..2000 {
            embers.drift(0.05);
        }
        assert_eq!(embers.sparks.len(), COUNT);
        assert!(embers.sparks.iter().all(|s| (-0.03..=1.03).contains(&s.y) && s.x >= -0.02));
    }

    #[test]
    fn embers_stay_behind_the_trace() {
        let mut pixels = [10, 20, 30, 255].repeat(200 * 100);
        Embers::new().draw(&mut pixels, 200, (2.0, 2.0));
        assert!(pixels.chunks(4).all(|p| p == [10, 20, 30, 255]));
        let mut pixels = vec![0; 200 * 100 * 4];
        Embers::new().draw(&mut pixels, 200, (2.0, 2.0));
        assert!(pixels.chunks(4).any(|p| p[3] > 100 && p[0] > 200));
    }
}
