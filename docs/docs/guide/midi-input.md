---
title: MIDI input
---

# MIDI input

The MIDI input controls sit at the right of the section bar. Show or hide them with the keys
button at the top right. In the plugin, Numerals hears whatever MIDI your DAW sends to its
track; in the app, pick a MIDI input in [Settings](../standalone.md).

## The readout

**MIDI in** names what you play as a chord in the section's key, the way a DAW's chord display
does, but as a numeral: hold E, G♯ and B in E major and it reads **I**. A single note reads as
its degree.

## Recording a melody

Turn on **Record** (or press <kbd>R</kbd> on the melody grid), then:

- **While playing:** notes are captured in time. The take is drawn faintly as you play and added
  to the melody in one undo step when playback stops or Record is turned off. **Quantize**
  snaps it to the grid.
- **While stopped:** notes are step-entered at the melody cursor. Each note (or chord) gets the
  current note length, and the cursor moves on once you let go of every key.

To hear what you play through the melody lane's channel, turn on **Echo MIDI input** in the
[outputs](outputs.md).

## Launchkey pads

Numerals can show the palette on the pads of a **Novation Launchkey MK4** (25 to 88 keys, and
the Mini):

1. Connect the Launchkey by USB.
2. Click **Pads** at the right of the palette's tab bar. The dot beside it turns green once
   Numerals has found the keyboard.

The pads light in each chord's colour, lined up with the palette: the diatonic chords I to vii°
on the top row, then the next rows on the bottom row. Press a pad to hear its chord, with its
name on the keyboard's screen; with Record on, it is also added at the cursor.

**Follow tab** (shown once Pads is on) makes the pads follow the palette: on the Popular tab
they show the popular chords instead.

The pads work while the Numerals window is open. They take over the Launchkey's DAW pad mode
while Pads is on and give it back when you turn Pads off or close the window.
