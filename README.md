# Numerals

Numerals is a free, open-source chord progression writer. You write chords by **scale degree**
(`I V vi IV` rather than `C G Am F`), hear them right away, and send them to your instruments as
MIDI. Change the key and every chord follows.

It comes as a **CLAP plugin** for your DAW and as a **standalone app**, with the same editor.

![The Numerals editor](docs/static/img/screenshots/overview.png)

- Write chords with the number keys, then shape them: sevenths, extensions, inversions,
  suspensions, borrowed chords and secondary dominants.
- Pick chords and whole progressions from a palette, and save your own progressions.
- Write a melody on a grid whose rows are scale degrees, with chord tones shaded.
- See what sounds, and why, on a piano or a guitar fretboard.
- Play in from a MIDI keyboard. Novation Launchkey MK4 pads show the palette, and its faders
  and fader buttons run the mixer.
- Split a song into sections, each with its own key, meter and length.
- Import and export song files, MIDI files and a plain-text format.
- Find which chords most often come next with data from Hooktheory.

**Documentation:** <https://numerals.miu.guru/> (source in [`docs/`](docs/)).

## Install

Download the installer for your system from the
[releases page](https://github.com/nikkomiu/numerals/releases):

| System | File |
|---|---|
| macOS (Apple silicon and Intel) | `Numerals-<version>-macos-universal.dmg` (a `.pkg` inside) |
| Windows (64-bit) | `Numerals-<version>-windows-x86_64-setup.exe` |
| Debian and Ubuntu | `numerals_<version>_amd64.deb` |
| Other Linux | `Numerals-<version>-linux-x86_64.tar.gz` (run `./install.sh`), or the AppImage (app only) |
| Android (app only) | `Numerals-<version>-android-arm64.apk` |

The desktop installers put in both the app and the plugin. See [Install](docs/docs/install.md)
for details, installing by hand, updating, and the Windows first-launch warning. There is also a
[web version](https://numerals.miu.guru/app/) to try in your browser.

## Build

You need [Rust](https://rustup.rs) 1.95 or later. On Linux, install the system libraries first
(Debian and Ubuntu: [`.github/scripts/linux-deps.sh`](.github/scripts/linux-deps.sh)).

Build tasks run through `cargo xtask`, so there is nothing else to install. Each task builds
what it depends on first. Cargo caches compiling as usual, and the packaging steps skip
themselves when their outputs are newer than their inputs (`--force` redoes them).

```bash
cargo xtask help        # every task and option
cargo plugin            # the CLAP plugin      -> target/bundled/Numerals.clap
cargo app               # the standalone app   -> target/standalone/release/numerals
                        #   (macOS: also target/standalone/Numerals.app)
cargo installer         # plugin + app + this system's installers -> target/dist
cargo xtask install     # build, then install the app and plugin for you (--system: everyone)
cargo xtask uninstall   # remove them again
cargo xtask check       # format check, clippy and tests, as CI runs them
cargo xtask docs        # the documentation site -> docs/build
```

The app is built in `target/standalone` so that the plugin and app builds, which compile the
shared crate with different features, don't evict each other from Cargo's cache.

`cargo plugin`, `cargo app` and `cargo installer` are shorthands for `cargo xtask plugin` and so
on. Add `--debug` for an unoptimised plugin or app, or `--universal` on macOS for one build for
Apple silicon and Intel (after `rustup target add x86_64-apple-darwin aarch64-apple-darwin`).

| Task | Depends on | Output |
|---|---|---|
| `plugin` | | `target/bundled/Numerals.clap` |
| `app` | | `target/standalone/<profile>/numerals`, and on macOS `target/standalone/Numerals.app` |
| `install` | `plugin`, `app` | the app and plugin in your user folders (`--system`: for everyone) |
| `installer` | `plugin`, `app` (release) | `target/dist/*` |
| `docs` | `npm ci` when `docs/package-lock.json` changed | `docs/build` |

What `installer` needs besides Rust:

- **macOS:** the Xcode command line tools (`pkgbuild`, `productbuild`, `hdiutil`).
- **Windows:** [Inno Setup 6](https://jrsoftware.org/isinfo.php) (or set `ISCC` to its
  `ISCC.exe`).
- **Linux:** `dpkg-deb` for the `.deb`. For the AppImage, put
  [appimagetool](https://github.com/AppImage/appimagetool) on your `PATH` or set `APPIMAGETOOL`;
  without it the AppImage is skipped.

To run the app from source, use `cargo run -p numerals-app`; `numerals --help` lists its audio
and MIDI options.

## Repository layout

| Path | What |
|---|---|
| `crates/theory` | Keys, scales, chords and voicings, Roman numeral parsing |
| `crates/model` | The song: sections, chords, melody, editing and undo |
| `crates/sequencer` | Playback, MIDI file import and export |
| `crates/hooktheory` | The Hooktheory API client and the secure-store sign-in |
| `crates/plugin` | The plugin and the editor (egui), and the standalone app's runtime |
| `crates/app` | The standalone app's executable |
| `xtask` | The build tasks above |
| `packaging` | App icons, platform metadata and installer scripts |
| `docs` | The documentation site (Docusaurus) |
| `.github/workflows` | CI, releases (on `v*` tags) and the docs site |

Screenshots and other images are stored with [Git LFS](https://git-lfs.com); run
`git lfs install` before cloning.

## Releases

Push a tag such as `v0.2.0`; there is no version to bump first. CI writes it into the builds with
the commit (`0.2.0+sha.1a2b3c4`), builds, validates, and publishes the release with checksums, and
uploads the iOS app to TestFlight. Builds of `main` report a `-preview` version and local builds
`0.0.1-dev` (the placeholder in `Cargo.toml`); neither checks for updates. Releases are unsigned
(and iOS is skipped) until the signing secrets exist; see
[`packaging/SIGNING.md`](packaging/SIGNING.md).

## Support

Numerals is free. If it's useful to you, you can
[sponsor its development](https://github.com/sponsors/nikkomiu). For a license to use it in a
closed-source product, open an issue.

### Sponsors

Thank you to everyone who sponsors Numerals. Nobody is listed yet.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Pull requests need agreement to the
[Contributor License Agreement](CLA.md).

## Licence

Numerals is free software under the GNU General Public License, version 3 or later
(GPL-3.0-or-later); the full text is in [LICENSE](LICENSE). Hooktheory is a trademark of its owner. Numerals is an independent project
that uses Hooktheory's public API for the import feature and is not affiliated with Hooktheory.
See [Credits](docs/docs/reference/credits.md) for the libraries and fonts it uses.
