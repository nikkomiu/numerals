---
title: Files
---

# Files

The **File** menu opens and saves songs, and moves progressions in and out as MIDI or text.

- **macOS app:** in the menu bar at the top of the screen.
- **Linux app:** in the global menu bar on desktops that have one, otherwise in the window.
- **Windows app and the plugin:** at the left of the Numerals top bar.

## Songs

A song file (`.numerals`) holds every section, with its chords, melody, key, meter, length,
the outputs and the tempo.

| Command | Shortcut (macOS / Windows and Linux) |
|---|---|
| **New song** | <kbd>⌘N</kbd> / <kbd>Ctrl+N</kbd> |
| **Open song…** | <kbd>⌘O</kbd> / <kbd>Ctrl+O</kbd> |
| **Save song** | <kbd>⌘S</kbd> / <kbd>Ctrl+S</kbd> |
| **Save song as…** | <kbd>⇧⌘S</kbd> / <kbd>Ctrl+Shift+S</kbd> |

The shortcuts work in the app. In the plugin, use the menu, as the host keeps those keys.

**New song** and **Open song** replace the current song, and both can be undone. The app also
saves the current song automatically and reopens it next time.

Closing the app with changes that are not saved to the song file asks first: **Save**,
**Don't save** (the song goes back to how it was last saved) or **Cancel**. On Linux, closing
from the window manager (such as <kbd>Alt+F4</kbd>) does not ask.

## Import

- **MIDI file (find the key)…** reads a MIDI file's harmony back as chords and works out its key
  from the notes. It adds the result as a new section in that key.
- **MIDI file in _key_…** does the same, but reads the chords in the open section's key.
- **Text file…** reads a progression written in the [text format](../reference/text-format.md).
- **Paste progression text…** opens a box to type or paste text into. It shows each section it
  finds as you type, then **Add as new sections** adds them.

![The text import box](/img/screenshots/text-import.png)

When importing MIDI, notes on channel 10 (drums) are left out, and a track whose name contains
"melody" becomes the melody lane. A file longer than a section's 256 bars is cut. Files that
Numerals wrote read back as the same chords.

## Export

- **Section as MIDI…** writes the open section.
- **Song as MIDI…** writes every section, one after another.
- **Song as text…** writes every section in the [text format](../reference/text-format.md).
- **Copy section as text** puts the open section on the clipboard as text, ready to paste into a
  chat or a document.
- **Sheet music as MusicXML…** writes the song as notation for MuseScore, Dorico and other
  notation apps, with the parts chosen in the print window.
- **Print sheet music…** (<kbd>⌘P</kbd>) opens the print window: see
  [Printing sheet music](printing.md).

MIDI files are Standard MIDI Files (format 1): a first track with the tempo and a time signature
at each section, then one track per lane (chords, bass, melody) on the lane's channel, octave and
velocity.

The details on the inspector's **Song** tab go with what you export. Sheet music and MusicXML
carry the author, arranger, subtitle, genre and copyright. MIDI files carry the title and
copyright, with the rest as text notes, and the text format lists them as comments at the top.
MIDI and text imports don't read them back; the song file keeps everything.
