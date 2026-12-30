//! An SDR receiver's engine: IQ samples in, and what a panadapter, a waterfall and an S-meter show out, in decibels.
//!
//! There's no interface in it. The desktop app calls it directly, and a server for browsers could wrap it instead.
//!
//! ```
//! use sdr_engine::{Complex32, Config, Radio, Receiver};
//!
//! let mut radio = Radio::new();
//! let mut receiver = Receiver::new(Config::default());
//! let mut samples = vec![Complex32::default(); 19_200];
//! radio.read(&mut samples);
//! receiver.push(&samples);
//! assert_eq!(receiver.line().len(), 4096);
//! ```

mod blobs;
mod radio;
mod receiver;
mod spectrum;
mod trace;
mod view;

pub use blobs::{Blob, Blobs, Holding};
pub use radio::Radio;
pub use receiver::{Config, HISTORY, Mode, Receiver, Row, Smoothing};
pub use rustfft::num_complex::Complex32;
pub use trace::Averaging;
pub use view::{Detector, MIN_SPAN, View};

/// Samples a second, and so also how many hertz of the band are seen at once.
pub const SAMPLE_RATE: f64 = 192_000.0;
/// The frequency in the middle of what's received, in hertz.
pub const CENTER: f64 = 14_100_000.0;
