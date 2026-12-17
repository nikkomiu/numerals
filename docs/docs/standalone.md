---
title: The standalone app
---

# The standalone app

The Numerals app is the plugin without a host. It looks and works the same, plays through your
computer's audio output, and talks to your MIDI keyboard and other MIDI apps directly. Use it to
sketch progressions away from your DAW, then bring them in as MIDI or a song file.

The app has no host to follow, so it is always unlinked: **Play** (or <kbd>Space</kbd>) plays the
open section at the song tempo, and the **Starts at** setting is hidden.

## Menus

On macOS the menus are in the menu bar at the top of the screen. The **Numerals** menu holds
**About Numerals**, **Settings…** and **Quit**; **File** and **Edit** hold the rest.

On Linux, Numerals puts **File** and **Edit** in the desktop's global menu bar when it has one
(as on KDE Plasma, or GNOME with an app-menu extension). Otherwise, and on Windows, they sit at
the left of the Numerals top bar.

See [Files](guide/files.md) for the **File** menu.

## Settings

Open Settings from the menu, or with <kbd>⌘,</kbd> on macOS and <kbd>Ctrl+,</kbd> on Windows and
Linux. Pick a page on the left.

### Interface

![The Interface settings](/img/screenshots/settings-interface.png)

**Invert horizontal scrolling** and **Invert vertical scrolling** turn the scroll direction
around on the staff and lanes, if they move the wrong way for your mouse or trackpad. Changes
apply right away. The plugin has this page too, under **Edit › Settings…**.

### Audio and MIDI

![The Audio and MIDI settings](/img/screenshots/settings-audio.png)

- **Audio output** is where the preview sound plays. **System default** follows your computer.
- **Sample rate** and **Buffer size** set the audio engine. A smaller buffer reacts faster; a
  larger one is safer on a busy computer.
- **MIDI input** is the keyboard you play into Numerals.
- **MIDI output** is where the lanes' MIDI goes, such as a hardware synth or a virtual MIDI port
  into another app.

**Running with** shows what the app is using now. Then:

- **Save and restart** saves the settings and restarts the app to use them. Your song is kept.
- **Save** keeps the settings for the next time the app starts.
- **Rescan devices** looks again for devices you plugged in after opening Settings.

## Command-line options

You can also start the app from a terminal with options. Options on the command line win over
the saved settings for that run. **Save and restart** drops the device options it replaces
(output, sample rate, buffer size, MIDI input and output) and keeps the rest.

```bash
numerals --output-device "My Interface" --midi-input "My Keyboard"
```

On macOS, the program is inside the app: `Numerals.app/Contents/MacOS/Numerals`.

| Option | What it sets |
|---|---|
| `-b`, `--backend` | The audio and MIDI system: `auto` (the default) tries each in turn; `dummy` runs without audio or MIDI. `--help` lists the others on your system |
| `--output-device` | The audio output |
| `-r`, `--sample-rate` | The sample rate (default 48000) |
| `-p`, `--period-size` | The buffer size (default 512) |
| `--midi-input` | The MIDI input |
| `--midi-output` | The MIDI output |
| `--dpi-scale` | The size of the window and everything in it |

Give `--output-device` an empty or unknown name to list the audio outputs it can see. Run
`numerals --help` for every option.

## Where settings are kept

| System | Folder |
|---|---|
| macOS | `~/Library/Application Support/Numerals` |
| Windows | `%APPDATA%\Numerals` |
| Linux | `$XDG_CONFIG_HOME/numerals`, or `~/.config/numerals` |

The folder holds `settings.json` (audio, MIDI and interface settings, the panels you have
open, and the last song file) and `session.numerals`
(the song you were working on, saved as you go and reopened at start). Set the
`NUMERALS_CONFIG_DIR` environment variable to use another folder.
