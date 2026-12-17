---
title: Sections
---

# Sections

A song is a list of sections, such as Verse and Chorus. Each has its own chords, melody,
key, meter and length. The section bar sits above the chord staff.

![The section bar](/img/screenshots/section-bar.png)

## Working with sections

- **Open** a section by clicking its pill. <kbd>Shift</kbd>+<kbd>Page Up</kbd> and
  <kbd>Shift</kbd>+<kbd>Page Down</kbd> step through them from the staff.
- **Rename** a section by double-clicking its pill. Press <kbd>Enter</kbd> or click anywhere
  else to keep the name, or <kbd>Escape</kbd> to cancel.
- **Add** a section with **+**, and **remove** the open one with **−**. Removing can be undone.
- **Length** sets how many bars the section has, from 1 to 256.

## Key, meter and play mode

The open section's key, meter and play mode sit in the middle of the top bar, beside the
tempo, because they describe the whole section rather than one chord.

- **Key** opens the circle of fifths. Pick a tonic on the circle and a mode below it: major,
  minor, the church modes, harmonic minor and Phrygian dominant. The chords keep their numerals,
  so changing the key transposes the section.

  ![The key picker](/img/screenshots/key-picker.png)

- **Meter** is the number of quarter-note beats in a bar: 2, 3, 4, 5, 6, 9 or 12. In the
  plugin, **Match host** appears when the host's time signature differs from the section's.
- **Loop** repeats the section; **Once** plays it through and stops.

## What plays

Only the open section plays. To hear another section, open it.

In the app, and in the plugin when unlinked, **Play** (or <kbd>Space</kbd>) starts the section
from its first bar at the song tempo.

In the plugin when **linked**, the section follows the host's transport. **Starts at** (bar and
beat) says where the section begins on the host timeline, so the section lines up with your
arrangement. See [DAW setup](daw-setup.md).
