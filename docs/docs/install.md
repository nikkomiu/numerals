---
title: Install
---

# Install

Download the zip for your system from the
[releases page](https://github.com/nikkomiu/numerals/releases):

| System | File |
|---|---|
| macOS (Apple silicon and Intel) | `Numerals-<version>-macos-universal.zip` |
| Windows (64-bit) | `Numerals-<version>-windows-x86_64.zip` |
| Linux (64-bit) | `Numerals-<version>-linux-x86_64.zip` |

Each zip holds the plugin (`Numerals.clap`) and the standalone app. `SHA256SUMS.txt` on the
release page lists checksums if you want to verify the download.

## The plugin

Copy `Numerals.clap` to your system's CLAP folder, then rescan plugins in your DAW.

| System | Folder |
|---|---|
| macOS | `~/Library/Audio/Plug-Ins/CLAP` (just you) or `/Library/Audio/Plug-Ins/CLAP` (everyone) |
| Windows | `C:\Program Files\Common Files\CLAP` |
| Linux | `~/.clap` (just you) or `/usr/lib/clap` (everyone) |

Numerals is a CLAP plugin only. Your DAW needs to support CLAP: Bitwig Studio, REAPER, FL Studio,
Studio One and others do. See [DAW setup](guide/daw-setup.md) for routing its MIDI to an
instrument.

## The standalone app

- **macOS:** move `Numerals.app` to `Applications`.
- **Windows:** keep `numerals.exe` anywhere you like and run it.
- **Linux:** keep the `numerals` binary anywhere on your `PATH`. It needs ALSA (and uses JACK
  when a JACK server is running).

See [Standalone app](standalone.md) for picking audio and MIDI devices.

:::note[First launch on macOS]

Release builds are not notarized by Apple, so macOS may refuse to open them the first time. If
it does, open **System Settings → Privacy & Security**, find the message about Numerals, and
choose **Open Anyway**. Your DAW may need the same for the plugin.

:::

## Build it yourself

You need Rust 1.95 or later.

```bash
git clone https://github.com/nikkomiu/numerals
cd numerals
cargo xtask bundle numerals --release   # the plugin, in target/bundled
cargo build -p numerals-app --release   # the app, in target/release
```

On Linux, install the ALSA, JACK, X11 and OpenGL development packages first. On Debian and
Ubuntu, [`.github/scripts/linux-deps.sh`](https://github.com/nikkomiu/numerals/blob/main/.github/scripts/linux-deps.sh)
installs them all.
