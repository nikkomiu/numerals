---
title: A tour of the window
sidebar_label: Tour
---

# A tour of the window

![The whole Numerals window](/img/screenshots/overview.png)

From top to bottom:

## The top bar

![The top bar](/img/screenshots/toolbar.png)

- **Left:** the app's name. In the plugin, and in the app on Windows and on Linux desktops
  without a global menu bar, the **File**, **Edit** and **View** menus are here too. On macOS
  they live in the system menu bar.
- **Centre:** the transport and the section's settings:
  - **Play** (green; it turns into a red **Stop** while playing), **Record** (the red dot: click
    to arm it; it pulses while recording) and the **tempo**. Drag the tempo left or right to change
    it (<kbd>Shift</kbd> for fine steps), or click it to type one. In the plugin, a link button
    sits in front: linked, Numerals follows your DAW's tempo and transport; unlinked, it uses its
    own tempo and Play button.
  - The **key**: click it for the circle of fifths and the mode list.
  - The **meter**, such as 4/4.
  - **Loop** or **Once**: whether the section repeats or plays one time.
  The tempo, key and meter sit side by side as one control that runs the height of the bar.
- **Right:** buttons that show or hide, from left to right, the melody grid, the
  [piano and fretboard](guide/keys.md), the outputs (an inspector tab, with the mixer in the
  app), the palette and the inspector. On Windows and Linux the window buttons follow.

## The section bar

![The section bar](/img/screenshots/section-bar.png)

Your song's sections as tabs (Verse, Chorus…), with **+** and **−** to add and remove them, and
the open section's **length** in bars, at the right-hand end. In the plugin, **Starts at** sets
where the section begins on the DAW's timeline, beside it. See [Sections](guide/sections.md).


## The melody grid and the chord staff

![The melody grid above the chord staff](/img/screenshots/melody-staff.png)

The **chord staff** is the row of coloured boxes: one per chord, as long as the chord lasts,
coloured by its degree (I is red, ii orange, iii yellow, and so on). The thin line is the cursor,
where the next chord goes. See [Chords](guide/chords.md).

The **melody grid** above it is a piano roll whose rows are scale degrees, numbered 1–7 in each
octave. Rows that belong to the chord sounding at that moment are shaded. See
[Melody](guide/melody.md).

## The inspector

The panel on the right shows the selected chord and every way to change it: degree, size,
inversion, suspensions, added and altered notes, borrowing and secondary dominants. See
[the inspector](guide/inspector.md).

## The palette

The dock at the bottom: chords to click into the staff, sorted several ways, plus the chord
finder, ready-made progressions and the Hooktheory import. See [the palette](guide/palette.md).

## The outputs and the mixer

The inspector's **Outputs** tab sets each lane's MIDI channel, MIDI and preview sound, octave and
velocity. In the app, its **Mixer** tab sets each lane's preview level and the output volume. See
[Outputs](guide/outputs.md).

## The status bar

At the very bottom: whether the song is playing, the length of the next chord or note, and short
messages about what just happened. On the right are the MIDI controls: **MIDI in** (which opens
the device menu), the readout that names what you play as a numeral, **Record** and **Quantize**.
See [MIDI input](guide/midi-input.md). The **zoom** slider for the staff and melody grid is at
the far right; it stops at set levels, and its menu jumps to common ones such as 100%.

## Making room

Every panel except the staff can be hidden with the buttons at the top right, from the **View**
menu, or with <kbd>⌘1</kbd> to <kbd>⌘4</kbd> (<kbd>Ctrl+1</kbd> to <kbd>Ctrl+4</kbd> on Windows
and Linux) in the app. The palette and inspector can be resized by dragging their edges. The inspector takes the
right of the main area, which shrinks to fit; Numerals remembers your layout: the plugin
saves it with your DAW project, and the app in its settings.
