---
title: The standalone app
---

# The standalone app

The Numerals app is the plugin without a host. It looks and works the same, plays through your
computer's audio output, and talks to your MIDI keyboard and other MIDI apps directly. Use it to
sketch progressions away from your DAW, then bring them in as MIDI or a song file.

The app has no host to follow, so it is always unlinked: **Play** (or <kbd>Space</kbd>) plays the
open section at the song tempo, and the **Starts at** setting is hidden.

## The welcome screen

![The welcome screen](/img/screenshots/welcome.png)

The app opens on a welcome screen. **Restore last session** goes back to the song you were
working on, **New session** starts a blank one, and **Open session…** opens a song file.
**Recent projects** lists the songs you opened or saved lately. A released version also shows
its release notes on the left, loaded from GitHub.

Untick **Show this screen at start-up** to skip it, and bring it back at any time with
**Window › Show welcome screen**. The release notes have their own switch under
**Settings › Interface**.

## Menus

On macOS the menus are in the menu bar at the top of the screen. The **Numerals** menu holds
**About Numerals**, **Settings…** and **Quit**; **File**, **Edit** and **View** hold the rest.
**View** shows and hides the panels: Melody lane <kbd>⌘1</kbd>, Piano and fretboard <kbd>⌘2</kbd>,
Chord palette <kbd>⌘3</kbd> and Inspector <kbd>⌘4</kbd>, in the order of the buttons at the top
right. The inspector's tabs have their own shortcuts, listed in the [keyboard reference](reference/keyboard.md).

**About Numerals** shows the version (with a button to copy it, for bug reports), the license and
links to these docs and the source. On Windows, and on Linux without a global menu bar, it is
in the **Help** menu.

On Linux, Numerals puts **File**, **Edit** and **View** in the desktop's global menu bar when it
has one (as on KDE Plasma, or GNOME with an app-menu extension). Otherwise, and on Windows, they
sit at the left of the Numerals top bar. The View shortcuts use <kbd>Ctrl</kbd> there.

See [Files](guide/files.md) for the **File** menu.

## Settings

Open Settings from the menu, or with <kbd>⌘,</kbd> on macOS and <kbd>Ctrl+,</kbd> on Windows and
Linux. Pick a page on the left.

### Interface

![The Interface settings](/img/screenshots/settings-interface.png)

**Invert horizontal scrolling** and **Invert vertical scrolling** turn the scroll direction
around on the staff and lanes, if they move the wrong way for your mouse or trackpad.

**Palette chords** sets how you hear a chord in the palette before placing it: **Hover to
hear**, **Right-click to hear**, or **Shift + hover to hear**. A click always places it.

**Welcome screen** chooses whether it shows at start-up, and whether it includes release notes.

**Octave names** sets the number of middle C in note names: **C4** (scientific pitch, the
default), **C3** or **C5**, to match your DAW.

Changes apply right away. The plugin has this page too, under **Edit › Settings…**.

### Theme

Colours, glass, shading and animation speed, and themes you save and share. See
[Themes](guide/themes.md).

### Sounds

Sound packs for real instrument sounds. See [Sounds and instruments](guide/sounds.md).

### Progressions

Your own progressions: a name and chords in numerals for each, such as `I V vi IV`. Edit them
here, delete one with **−**, or **Add a progression**. They show in the palette's
[Progressions tab](guide/palette.md#progressions) in every song, in the app and the plugin.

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
open, and the last song file), `progressions.json` (your own progressions, shared with the
plugin) and `session.numerals` (the song you were working on, saved as you go and reopened at
start). A saved Hooktheory password is not here: it is in your system's password store (see
[Hooktheory import](guide/hooktheory.md#sign-in)). Set the
`NUMERALS_CONFIG_DIR` environment variable to use another folder.
