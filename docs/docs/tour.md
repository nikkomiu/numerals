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
  without a global menu bar, the **File** and **Edit** menus are here too. On macOS they live
  in the system menu bar.
- **Centre:** the transport and the section's settings:
  - **Play** and the **tempo**. In the plugin, a link button sits in front: linked, Numerals
    follows your DAW's tempo and transport; unlinked, it uses its own tempo and Play button.
  - The **key**: click it for the circle of fifths and the mode list.
  - The **meter**, such as 4/4.
  - **Loop** or **Once**: whether the section repeats or plays one time.
- **Right:** buttons that show or hide, from left to right, the MIDI input controls, the
  melody grid, the output lanes, the palette and the inspector. On Windows and Linux the window
  buttons follow.

## The section bar

![The section bar](/img/screenshots/section-bar.png)

Your song's sections as tabs (Verse, Chorus…), with **+** and **−** to add and remove them, and
the open section's **length** in bars. In the plugin, **Starts at** sets where the section
begins on the DAW's timeline. See [Sections](guide/sections.md).

On the right: the **MIDI in** readout, which names what you play on a MIDI keyboard as a
numeral, then **Record** and **Quantize**. See [MIDI input](guide/midi-input.md).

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

## The status bar

At the very bottom: whether the song is playing, short messages about what just happened,
and the **zoom** slider for the staff and melody grid.

## Making room

Every panel except the staff can be hidden with the buttons at the top right, and the palette
and inspector can be resized by dragging their edges. Numerals remembers your layout: the plugin
saves it with your DAW project, and the app in its settings.
