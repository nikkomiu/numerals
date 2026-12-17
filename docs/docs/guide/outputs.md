---
title: Outputs
---

# Outputs

Numerals plays three lanes. Each can send MIDI to your instruments, play through Numerals' own
preview sound, or both. Show the outputs panel with its button at the top right.

![The outputs panel](/img/screenshots/outputs.png)

| Lane | Plays | Default channel | Default output |
|---|---|---|---|
| **Chords** | Each chord, voiced in the inversion you chose | 1 | MIDI out and preview sound |
| **Bass** | The bass note of each chord | 2 | Off |
| **Melody** | The melody lane | 3 | MIDI out and preview sound |

## Settings on each lane

- **Ch** is the MIDI channel the lane sends on, 1 to 16.
- **MIDI out** sends the lane's notes out of Numerals. In the plugin they go to the host on the
  plugin's MIDI output; in the app they go to the MIDI output picked in
  [Settings](../standalone.md).
- **Preview sound** plays the lane through Numerals' built-in synth, so you can hear a
  progression without setting up an instrument.
- **Octave** shifts the lane up or down by up to two octaves.

Some settings appear on one lane only:

- **Velocity** (chords) sets how hard every chord and bass note is played, from 1 to 127.
- **Preview vol** (bass) sets the level of the preview sound for all lanes.
- **Echo MIDI input** (melody) plays what you play on your MIDI keyboard through the melody
  lane, on its channel, so you hear your instrument while you record.

The octaves, velocity and preview volume are plugin parameters, so a host can automate them.
The other settings are saved with the song.
