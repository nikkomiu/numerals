---
title: Install
---

# Install

Download the installer for your system from the
[releases page](https://github.com/nikkomiu/numerals/releases). Each installs both the
standalone app and the CLAP plugin, except where the table says otherwise.

| System | File | What it does |
|---|---|---|
| macOS (Apple silicon and Intel) | `Numerals-<version>-macos-universal.dmg` | Open it and run `Numerals-<version>.pkg`. It puts the app in **Applications** and the plugin in `/Library/Audio/Plug-Ins/CLAP`. Choose **Customize** to install only one. |
| Windows (64-bit) | `Numerals-<version>-windows-x86_64-setup.exe` | Installs the app in **Program Files** (with a Start menu entry) and the plugin in `C:\Program Files\Common Files\CLAP`. Pick **App only** or **Plugin only** to install one. Remove it from **Settings › Apps**. |
| Debian, Ubuntu and derivatives | `numerals_<version>_amd64.deb` | `sudo apt install ./numerals_<version>_amd64.deb`. The app goes in `/usr/bin` with a menu entry, the plugin in `/usr/lib/clap`. |
| Other Linux | `Numerals-<version>-linux-x86_64.tar.gz` | Unpack it and run `./install.sh` (for you: `~/.local/bin` and `~/.clap`) or `sudo ./install.sh --system` (for everyone). `./install.sh --uninstall` removes it. |
| Linux, app only | `Numerals-<version>-x86_64.AppImage` | Make it executable and run it. The plugin is not in it. |
| Android 8 or later (64-bit ARM), app only | `Numerals-<version>-android-arm64.apk` | Open it on your phone or tablet and allow installing from that source. It runs in landscape, and a long press is a right click. |

There is also a zip for each system with the plugin (`Numerals.clap`) and the app, to install by
hand. `SHA256SUMS.txt` on the release page lists checksums if you want to verify a download.

After installing, rescan plugins in your DAW to find Numerals.

To try Numerals without installing anything, open the [web app](pathname:///app/) in your browser.

Builds for iPhone and iPad, and a sandboxed build for the Mac App Store (the app only, without
the plugin), are being tested in TestFlight. They are not in the App Store yet.

## Updating

The app checks for a new release when it starts and tells you in the status bar. Open
**Settings › Updates** to download it, then run the installer over your old copy; your settings
and songs are kept. You can turn the check off on the same page, and check by hand from there.
The plugin has the page too, without the check at start-up. **About Numerals** shows which
version you have.

## Installing by hand

Copy `Numerals.clap` from the zip to your system's CLAP folder, then rescan plugins in your DAW.

| System | Folder |
|---|---|
| macOS | `~/Library/Audio/Plug-Ins/CLAP` (just you) or `/Library/Audio/Plug-Ins/CLAP` (everyone) |
| Windows | `C:\Program Files\Common Files\CLAP` |
| Linux | `~/.clap` (just you) or `/usr/lib/clap` (everyone) |

Numerals is a CLAP plugin only. Your DAW needs to support CLAP: Bitwig Studio, REAPER, FL Studio,
Studio One and others do. See [DAW setup](guide/daw-setup.md) for routing its MIDI to an
instrument.

For the app:

- **macOS:** move `Numerals.app` to `Applications`.
- **Windows:** keep `numerals.exe` anywhere you like and run it.
- **Linux:** keep the `numerals` binary anywhere on your `PATH`. It needs ALSA (and uses JACK
  when a JACK server is running).

See [Standalone app](standalone.md) for picking audio and MIDI devices.

:::note[First launch]

The macOS installer and app are signed and notarized by Apple, so they open normally. The
Windows and Linux downloads are not signed: on Windows, SmartScreen may warn about an unknown
publisher. Choose **More info → Run anyway**.

:::

## Build it yourself

You need Rust 1.95 or later.

```bash
git clone https://github.com/nikkomiu/numerals
cd numerals
cargo xtask install     # build the plugin and the app, and install them for you
```

`cargo xtask help` lists the other tasks: `cargo plugin` and `cargo app` build just one of
them, `cargo installer` builds this system's installers into `target/dist`, and
`cargo xtask install --system` installs for every user. The
[README](https://github.com/nikkomiu/numerals#build) has the details.

On Linux, install the ALSA, JACK, X11, OpenGL and D-Bus development packages first. On Debian and
Ubuntu, [`.github/scripts/linux-deps.sh`](https://github.com/nikkomiu/numerals/blob/main/.github/scripts/linux-deps.sh)
installs them all.

To build the installers, see the scripts in
[`packaging/`](https://github.com/nikkomiu/numerals/tree/main/packaging) and the release
workflow that runs them.
