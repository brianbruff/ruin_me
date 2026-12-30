# SDR waterfall

A sample software-defined radio display in Rust, drawn by [Rune](https://github.com/anomalyco/rune). It shows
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

There are two crates. The engine turns IQ samples into decibels, and doesn't depend on Rune or draw anything. The app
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
  controls.rs          every setting: its name, range and default
  store.rs             the settings file
  ui/                  a component for each part of the window
```

Each component in `src/ui` is a function that makes its part of the window from the app's state: `meter.rs` has the
S-meter, for example. Buttons, sliders and pickers that they share are in `parts.rs`, and colors and lettering in
`theme.rs`. The Setup panel is made from the table in `controls.rs`, so a new setting needs a line there and the code
that uses it.

**To hear a real radio**, give `Receiver::push` its samples in `App::advance`, in place of `Radio::read`'s, and set
`SAMPLE_RATE` and `CENTER` in `engine/src/lib.rs` to match it.

## Working on it

Rune is pre-release, so `Cargo.toml` asks for one revision of it. The first build takes a few minutes.

```sh
cargo test                                    # both crates
cargo clippy --workspace --all-targets
cargo run -- --snap picture.png --scene setup --at 45   # draws the window to a picture, 45 s in
```

The lettering is DIN, which Macs have. Elsewhere it falls back to Rune's own font.

To make a Mac app to share, run `macos/package.sh`. It puts the app and a zip of it in `target/mac`. The app is for Apple
silicon, and isn't notarized, so the zip has instructions for opening it the first time.

## License

Copyright (C) 2026 Brian Keating. This is free software: you can redistribute it and modify it under the
[GNU General Public License](LICENSE), version 3 or any later version. It comes with no warranty.
