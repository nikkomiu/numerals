---
title: Credits and licence
---

# Credits and licence

Numerals is free software, released under the
[GNU General Public License, version 3 or later](https://www.gnu.org/licenses/gpl-3.0.html).
You may use, share and change it under the terms of that licence.

## Built with

- [nice-plug](https://codeberg.org/RustAudio/nice-plug), a fork of
  [NIH-plug](https://github.com/robbert-vdh/nih-plug), for the CLAP plugin and the standalone app
- [egui](https://github.com/emilk/egui) for the interface
- [cpal](https://github.com/RustAudio/cpal) and [midir](https://github.com/Boddlnagg/midir) for
  audio and MIDI devices
- [midly](https://github.com/kovaxis/midly) for MIDI files
- [rfd](https://github.com/PolyMeilex/rfd) for file dialogs
- [ureq](https://github.com/algesten/ureq) and [rustls](https://github.com/rustls/rustls) for the
  Hooktheory connection and sound pack downloads
- [RustySynth](https://github.com/sinshu/rustysynth) (MIT) to play sound packs
- [skrifa](https://github.com/googlefonts/fontations), [vello_cpu](https://github.com/linebender/vello)
  and [flate2](https://github.com/rust-lang/flate2-rs) for sheet music and its preview

and the other Rust crates listed in the project's `Cargo.lock`, each under its own licence.

## Fonts

Numerals includes these fonts from the [Noto](https://notofonts.github.io) project, under the
[SIL Open Font License 1.1](https://openfontlicense.org):

- Noto Sans
- Noto Sans Mono
- Noto Music
- Noto Sans Symbols 2

Sheet music uses [Bravura](https://github.com/steinbergmedia/bravura) by Steinberg Media
Technologies, also under the SIL Open Font License 1.1.

## Sound packs

Numerals includes no sound packs. The packs it offers to download belong to their authors, under
their own licences:

- [GeneralUser GS](https://github.com/mrbumpy409/GeneralUser-GS) by S. Christian Collins,
  under the GeneralUser GS License v2.0
- [FluidR3 GM](https://github.com/pianobooster/fluid-soundfont) by Frank Wen, under the MIT
  licence, from the PianoBooster project's copy
- [MuseScore General](https://musescore.org/en/handbook/3/soundfonts-and-sfz-files) by
  S. Christian Collins, under the MIT licence

## Data

Chord statistics and song lists on the [Hooktheory tab](../guide/hooktheory.md) come from the
[Hooktheory](https://www.hooktheory.com) Trends API. Numerals is not made by or affiliated with
Hooktheory.
