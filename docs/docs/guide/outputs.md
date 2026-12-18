---
title: Outputs
---

# Outputs

Numerals plays three lanes of your song, and has a fourth output for the on-screen
[piano](keys.md). Each can send MIDI to your instruments, play through Numerals' own
preview sound, or both. They are in the [inspector](inspector.md)'s **Outputs** tab. Open it
with its button at the top right, from the **View** menu, or with <kbd>⇧⌘O</kbd>
(<kbd>Ctrl+Shift+O</kbd>) in the app.

![The Outputs tab](/img/screenshots/outputs.png)

| Lane | Plays | Default channel | Default output |
|---|---|---|---|
| **Chords** | Each chord, voiced in the inversion you chose | 1 | MIDI out and preview sound |
| **Bass** | The bass note of each chord | 2 | Off |
| **Melody** | The melody lane | 3 | MIDI out and preview sound |
| **Piano** | The keys you press on the on-screen [piano](keys.md) | 4 | MIDI out and preview sound |

## Settings on each lane

Each lane is a card, read top to bottom:

- **Channel** is the MIDI channel the lane sends on, 1 to 16.
- **MIDI** (the socket icon) sends the lane's notes out of Numerals. In the plugin they go to the
  host on the plugin's MIDI output; in the app they go to the MIDI output picked in
  [Settings](../standalone.md).
- **Sound** (the speaker icon) plays the lane through Numerals itself, so you can hear a
  progression without setting up an instrument.
- **Instrument** picks what that sound is: the built-in synth, or an instrument from a sound
  pack, such as a piano, a bass or strings. See [Sounds and instruments](sounds.md).
- **Octave** shifts the lane up or down by up to two octaves.
- **Velocity** sets how hard chord and bass notes are played, from 1 to 127. Melody notes keep
  their own velocity.

In the plugin, a **Level** row sets each lane's preview level, and an **Output** card under the
lanes sets the preview sound's volume.

## The on-screen piano

**Route**, on the **Piano** card, picks where the keys you press on the piano play. **Its own
output** (the default) uses the card's channel and instrument, which starts on Acoustic Grand
Piano. **Chords**, **Bass** or **Melody** plays them through that lane instead, with its channel,
instrument, level, mute and MIDI and sound switches. Either way, a key sounds at the pitch you
pressed: the lane's **Octave** does not apply. The route is saved with the song.

A MIDI keyboard is separate: it still plays through the melody lane (see
[MIDI input](midi-input.md)).

## Lane colours

Click the colour bar beside a lane's name to pick its colour, or **Default** for the lane's own.
The colour is saved with the song. It tints the lane's level slider, and on a Launchkey 49 or
61 it lights the button under the lane's fader.

## The mixer (app)

![The mixer](/img/screenshots/mixer.png)

In the app, the inspector's **Mixer** tab sets the preview sound: each lane's **Level**, its
**Pan** (the knob at the end of the row) and the **Output** volume. Double-click a level or a
pan to reset it; hold Shift while turning a knob to move it finely. A linked controller's faders
and knobs move these too (see [MIDI input](midi-input.md#controllers)).

The plugin has no mixer: in a DAW, set levels in the host's mixer. Its lane cards keep a
**Level** row for the preview, and an **Output** card for its volume.

## Automation

These plugin parameters can be automated from the host's automation lanes:

| Parameter | What it does |
| --- | --- |
| **Section** | Which section plays. **Editor** (0) plays the section open in the editor; **Section 1**, **2**… play that section by its position in the tab bar. A number past the last section plays the editor's. |
| **Start offset (bars)**, **Start offset (beats)** | Moves where the song starts on the host timeline, later, by this much on top of each section's own host start. Only used when the song follows the host's transport. |
| **Chords level**, **Bass level**, **Melody level**, **Piano level** | The preview level of each lane, from silence to 0 dB, on top of the lane's mixer level. These do not change MIDI velocity. |
| **Chords mute**, **Bass mute**, **Melody mute**, **Piano mute** | A muted lane plays nothing, on MIDI or in the preview, and lets go of its notes at once. |
| **Chord octave**, **Bass octave**, **Melody octave** | Shift each lane up or down two octaves. Notes already sounding finish where they began. |
| **Velocity** | How hard chord and bass notes are played. |
| **Preview volume** | The preview's overall volume. |

Changing the section, or the start, during playback jumps to the new place and picks up any
chord that is sustaining there. While automation plays a section other than the one open in the
editor, the editor's playhead is hidden, since it would point at the wrong section.

The lane levels in the mixer are saved with your layout, and the other settings with the song.
Automation does not change them.
