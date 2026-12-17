---
title: MIDI input
---

# MIDI input

The MIDI controls sit at the right of the status bar, at the bottom of the window. In the
plugin, Numerals hears whatever MIDI your DAW sends to its track; in the app, pick a MIDI input
in [Settings](../standalone.md).

## The readout

Beside **MIDI in**, Numerals names what you play as a chord in the section's key, the way a DAW's
chord display does, but as a numeral: hold E, G♯ and B in E major and it reads **I**. A single
note reads as its degree. **Insert** puts the chord you are holding at the chord cursor.

## Recording a melody

Arm **Record** (the red dot beside Play, or <kbd>R</kbd> on the melody grid), then:

- **While playing:** notes are captured in time. The take is drawn faintly as you play and added
  to the melody in one undo step when playback stops or Record is turned off. **Quantize**
  snaps it to the grid.
- **While stopped:** notes are step-entered at the melody cursor. Each note (or chord) gets the
  current note length, and the cursor moves on once you let go of every key.

## The device menu

Click **MIDI in** to open the device menu.

- **Hear the keys** plays what you play through the melody lane, on its channel, so you hear
  your instrument while you record.
- **Link a controller** hands a MIDI controller's pads, faders and knobs to Numerals. The dot
  below it turns green once Numerals has found the controller. The options under it say what
  the controls do, and **Controller settings…** opens the full settings.

## Controllers

What a controller's controls do comes from its **profile**. Numerals has profiles for the
**Novation Launchkey MK4**, the **Akai MPK Mini** and the **Korg nanoKONTROL2**, and an **Other
controller** profile for anything else. In **Settings, Controllers**:

- **Profile** is **Detect automatically** by default, which picks the profile whose ports are
  plugged in. Choose one to use it, or to edit its mappings with no controller connected. A
  profile for **Other controller** has no ports of its own, so pick the **Port** too.
- **Last message from the controller** shows what the last control you touched sent, such as
  `CC 7 · Ch 16 = 64`, so you can check it is being heard.
- **Mappings** lists what each control does, one row each: the control, what it does and, for
  a knob or fader, how its value is read (**Absolute** for a fader, or a knob that sends where
  it is; **Relative** for an endless encoder). Press **Learn** on a row and move a control to
  link it, or **Add a mapping** and move a control to add a new one. **Reset to the profile's
  mappings** undoes your changes to that profile.

A control can set a lane's level, pan or sound, the output volume, or the velocity; play or
stop, arm Record, change section or move the cursor; or play a chord pad. Faders and knobs only
set the mixer while **Faders and knobs set the mixer** is on, and pads only play while **Chords
on the pads** is on.

The Akai and Korg profiles use those controllers' usual factory settings. If your controller
is set up differently, **Learn** the controls you use. The Launchkey's pad lights and screen
need its DAW port; other controllers' pads are not lit.

### Your own profiles

A profile is a JSON file. Put yours in the `midi-profiles` folder of Numerals' settings folder
(the Controllers pane shows its path), and click **Reload profiles**. A file with the id of a
built-in profile replaces it. See the profiles in the source's `assets/midi` folder for the
format: the port names to look for (a port matches when its name has every word in one rule),
messages to send when connecting and disconnecting, and the default mappings.

Windows and some hosts let only one program open a MIDI port at a time. If a controller is also
sending to your DAW, it may be busy; in that case use the Launchkey's DAW port, or have the DAW
share it.

## Launchkey MK4

Numerals works with a **Novation Launchkey MK4** (25 to 88 keys, and the Mini). Connect it by
USB, open the device menu and turn on **Link a controller**. Then:

- **Chords on the pads** lights the pads in each chord's colour, lined up with the palette: the
  diatonic chords I to vii° on the top row, then the next rows on the bottom row. Press a pad to
  hear its chord, with its name on the keyboard's screen; with Record on, it is also added at
  the cursor. **Follow the palette tab** makes the pads show the Popular chords while that tab
  is open.
- **Faders and knobs set the mixer** (Launchkey 49 and 61, which have faders): faders 1 to 3 set
  the chords, bass and melody preview levels, and the last (master) fader the output volume.
  The keyboard's screen shows each new level. The buttons under faders 1 to 3 turn each lane's
  sound on and off, lit in the [lane's colour](outputs.md#lane-colours) while it sounds and dim
  while it is off.

The keyboard's keys work as usual whether it is linked or not. The controls work while the
Numerals window is open; Numerals gives them back when you unlink it or close the window.
