---
title: Sections
---

# Sections

A song is a list of sections, such as Verse and Chorus. Each has its own chords, melody,
key, meter and length. The open section's name is a dropdown in the top bar, beside the key
dropdown. Press it to open the section menu.

![The section menu](/img/screenshots/section-menu.png)

## Working with sections

- **Open** a section by clicking its row. <kbd>Shift</kbd>+<kbd>Page Up</kbd> and
  <kbd>Shift</kbd>+<kbd>Page Down</kbd> step through them from the staff.
- **Rename** a section with the pencil button on its row. The name becomes a text field in the
  row: press <kbd>Enter</kbd> or click anywhere else to keep the name, or <kbd>Escape</kbd> to
  cancel.
- **Reorder** sections with the up and down arrow buttons on each row.
- **Add** a section with the purple **Add** button. **Remove** the open one with the red
  **Remove** button, then confirm. Removing can be undone.
- **Length**, at the top of the menu, sets how many bars the open section has, from 1 to 256.
  Step it with − and +, or drag or type the number. A last bar with nothing in it (no chord and
  no note) is not played or exported, so an empty bar left by moving or deleting the last note
  adds no silence.

## Key, meter and tempo

These describe the whole section rather than one chord, so they sit together in the key
dropdown in the middle of the top bar. It shows the key over the tempo and meter. Open it for:

![The key dropdown](/img/screenshots/key-picker.png)

- **Tempo**, on the left: step it a beat per minute with − and +, or drag or type the number.
  When the plugin is linked to the host, it shows the host's tempo instead.
- **Meter**, on the right: the number of quarter-note beats in a bar. − and + step through 2, 3,
  4, 5, 6, 9 and 12. In the plugin, **Match host** appears when the host's time signature
  differs from the section's.
- **Key**: the circle of fifths. Pick a tonic on the circle and a mode below it: major, minor,
  the church modes, harmonic minor and Phrygian dominant. The chords keep their numerals, so
  changing the key transposes the section.

## Loop or once

The **Loop/Once** button beside Record sets whether the open section repeats or plays one time.
It is lit while the section loops. Click it to switch; its tooltip names the current mode and
what the click will do.

## What plays

Only the open section plays. To hear another section, open it.

In the app, and in the plugin when unlinked, **Play** (or <kbd>Space</kbd>) starts the section
from its first bar at the song tempo.

In the plugin when **linked**, the section follows the host's transport. **Starts at** (bar and
beat) says where the section begins on the host timeline, so the section lines up with your
arrangement. See [DAW setup](daw-setup.md).
