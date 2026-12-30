# SDR waterfall

A sample software-defined radio display in Rust, drawn by [Ruin](https://github.com/Azazel-Labs/Ruin). It shows
192 kHz of the 20 m amateur band as a live spectrum and waterfall. The signals (Morse, FT8, teletype, voice and an
ionosonde's sweep) are made up, so it needs no radio; the FFT that shows them is real.

```sh
cargo run --release
```

Click to tune, drag to pan and scroll to zoom. With the display focused, the left and right arrows tune by 100 Hz, or
1 kHz with Shift.

**Setup** has display options modeled on [OpenHPSDR Thetis](https://github.com/TAPR/OpenHPSDR-Thetis):

- Panadapter: detector, averaging, fill, color by level and line width
- Active peak hold and peak blobs, which hold and then drop at a rate in dB a second
- Waterfall: update period, detector, averaging, colors, AGC, noise floor compensation and levels
- Grid: top, bottom and step, and a noise floor line that the bottom can follow
- FFT size and window

Settings, and where you were tuned, are kept for the next run in `sdr-waterfall/settings.txt` in
`~/Library/Application Support` on a Mac, `%APPDATA%` on Windows and `~/.config` on Linux. **Reset to defaults** is at
the bottom of Setup.

The lettering is DIN, which Macs have. Elsewhere it falls back to Ruin's own font. To draw the page to pictures while you
work on it, run `SNAPSHOT=some-folder cargo test snapshot -- --ignored`.

To make a Mac app to share, run `macos/package.sh`. It puts the app and a zip of it in `target/mac`. The app is for Apple
silicon, and isn't notarized, so the zip has instructions for opening it the first time.

| File | What it does |
| --- | --- |
| `src/radio.rs` | Makes the IQ samples |
| `src/spectrum.rs` | Windowed, overlapping FFTs |
| `src/trace.rs` | Averages spectra, holds and drops the peaks, and finds the noise floor |
| `src/blobs.rs` | Finds the strongest stations and holds their peak blobs |
| `src/settings.rs` | Reads the Setup panel, and the modes, filters and S-meter's units |
| `src/store.rs` | Loads and saves the settings file |
| `src/view.rs` | Zoom, detectors, palettes, and drawing both displays |
| `src/carbon.rs` | Weaves the faceplate's carbon fiber |
| `src/embers.rs` | Moves and draws the embers behind the panadapter |
| `src/app.rs` | Handles the page's controls and gives it new pictures |
| `ui/waterfall.html` | The window's layout and style |

To show a real radio, pass its samples to `Analyzer::push` in `App::receive`, and set `SAMPLE_RATE` and `CENTER` to
match it.
