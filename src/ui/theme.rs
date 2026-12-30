//! Colors and lettering.

use rune::tok::Family;
use rune::{Color, TextStyle};

pub const PLATE: u32 = 0x26_282b;
pub const PLATE_LIT: u32 = 0x3b_3e42;
pub const PLATE_DEEP: u32 = 0x15_1618;
pub const SEAM: u32 = 0x05_0506;
pub const LEGEND: u32 = 0xf0_e4c8;
pub const FADED: u32 = 0xb3_aca0;
pub const FILAMENT: u32 = 0xff_b765;
pub const CREAM: u32 = 0xff_f3d6;

pub fn rgb(hex: u32) -> Color {
    Color::srgb(hex)
}

pub fn rgba(hex: u32, alpha: f32) -> Color {
    Color::srgb(hex).alpha(alpha)
}

/// A color that can't be seen, for a gradient to fade to.
pub fn clear(hex: u32) -> Color {
    rgba(hex, 0.0)
}

/// The lettering of radios and road signs. Macs have it; elsewhere it's Rune's own.
pub fn din(size: f32) -> TextStyle {
    TextStyle::new(size, 400.0).family(Family::Named("DIN Alternate"))
}

/// Figures for the dial.
pub fn condensed(size: f32) -> TextStyle {
    TextStyle::new(size, 700.0).family(Family::Named("\"DIN Condensed\", \"DIN Alternate\"")).features("'tnum' 1")
}
