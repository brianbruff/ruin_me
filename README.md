# SDR waterfall

A sample software-defined radio display in Rust, drawn by [Ruin](https://github.com/Azazel-Labs/Ruin). It shows
192 kHz of the 20 m amateur band as a live spectrum and waterfall. The signals (Morse, FT8, teletype, voice and an
ionosonde's sweep) are made up, so it needs no radio; the FFT that shows them is real.

![The panadapter over a mountain sunset, the waterfall under it, and the Setup panel](docs/screenshot.jpg)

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

## How it's put together

There are two crates. The engine turns IQ samples into decibels, and doesn't depend on Ruin or draw anything. The app
calls it directly, in the same process: there's no server, socket or web page between them.

```text
engine/src/          sdr-engine: samples in, decibels out
  radio.rs             makes up the band's IQ samples
  spectrum.rs          windowed, overlapping FFTs
  trace.rs             averaging, peak hold and the noise floor
  receiver.rs          tuning, the filter, the S-meter's level and the waterfall's rows
  view.rs              the part of the band in view, and its bins as columns
  blobs.rs             the strongest stations

src/                 sdr-waterfall: the desktop app
  main.rs              opens the window
  app.rs               connects the radio, the engine, the components and the user
  store.rs             the settings file
  ui/                  a component for each part of the window
```

Each component in `src/ui` has its markup, style and code side by side. `meter.html`, `meter.css` and `meter.rs`, for
example, are the `<sdr-meter>` in `page.html`. Colors and controls that they share are in `theme.css`.

**To hear a real radio**, give `Receiver::push` its samples in `App::frame`, in place of `Radio::read`'s, and set
`SAMPLE_RATE` and `CENTER` in `engine/src/lib.rs` to match it.

## Working on it

```sh
cargo test                                    # both crates
cargo clippy --workspace --all-targets
SNAPSHOT=some-folder cargo test snapshot -- --ignored   # draws the window to pictures
```

The lettering is DIN, which Macs have. Elsewhere it falls back to Ruin's own font.

To make a Mac app to share, run `macos/package.sh`. It puts the app and a zip of it in `target/mac`. The app is for Apple
silicon, and isn't notarized, so the zip has instructions for opening it the first time.

## License

Copyright (C) 2026 Brian Keating. This is free software: you can redistribute it and modify it under the
[GNU General Public License](LICENSE), version 3 or any later version. It comes with no warranty.
