---
title: Piano and fretboard
---

# Piano and fretboard

The panel at the very bottom shows the notes Numerals plays on a piano (C1 to C8) or a guitar
fretboard (standard tuning, frets 0 to 15), and why each one is lit. Show or hide it with its
button at the top right, or **View › Piano and fretboard** (<kbd>⌘2</kbd>, <kbd>Ctrl+2</kbd>
elsewhere).

![The piano, with a dot on each note under the cursor, in its lane's colour](/img/screenshots/keys-piano.png)

![The fretboard](/img/screenshots/keys-fretboard.png)

## What the marks mean

| Mark | Why the note is lit |
|---|---|
| Dot in a lane's colour | **Playhead**: it sounds now, while playing. **Cursor**: while stopped, it is in the chord or melody under the cursor. |
| Ringed in a lane's colour | **Selection**: it is in the selected chords or melody note. |
| White dot | **MIDI in**: you are holding it on your MIDI keyboard. |
| Pink ring | **Hovering the palette**: the chord under the pointer would play it. |
| Green ring | **Hovering the staff or melody grid**: the chord block or melody row under the pointer would play it. |

Lane colours are the ones in the [outputs](outputs.md#lane-colours): chords, bass and melody
each have their own. When several lanes play the same key, it shows a dot for each: stacked on
a black key, and two to a row on a white key (on the fretboard, as nested discs). The octave from middle C up is a shade lighter, and
each C is labelled using your **Octave names** setting. With a dark theme the piano has dark
keys; **Dark piano keys** under [Settings › Theme](themes.md) changes that.

## The fretboard

The fretboard shows one part at a time, as a guitarist would play it. Pick the part with the
**C**, **B** and **M** buttons at the bottom of the toolbar:

- **Chords**: a real chord shape. Numerals works out playable shapes for every chord, with at
  most four fingers, a barre only where one is needed, the chord's bass note lowest, and no
  more than one muted string inside the shape. It shows the easiest first: open chords such as
  C (x32010), G (320003), E (022100) and Am (x02210) where they exist, then barre chords and
  higher positions. The finger numbers are on the dots, a bar marks a barre, and × marks a
  string not to play.
- **Bass**: the bass note of each chord on the low E, A and D strings, near the nut.
- **Melody**: the melody notes on the D, G, B and high E strings. The position follows the
  tune, so a phrase stays under one hand where it can.

Notes from your MIDI keyboard appear as white dots, placed near the shape or position shown.

Beside the neck are the chord's name and its shape (low E first; `x` is a muted string, and
frets above 9 are in brackets, as in `x(10)(12)(12)(12)x`). The **‹** and **›** arrows step
through other shapes for the same chord, from easiest to hardest, and **1 / 24** shows which
one you are on. The shape you pick is kept until the chord changes. The shape the fretboard
shows first is also the one [printed](printing.md) in the guitar part.

When the chord comes from the selection rather than the playhead or cursor, its shape is drawn
as rings instead of filled dots.

## The toolbar

The buttons on the left of the panel choose what it shows:

- **Piano** or **Guitar fretboard**.
- **Playhead**, **Cursor** and **Selection**.
- **MIDI in**, **Hovering the palette** and **Hovering the staff or melody grid**.
- **C**, **B** and **M**: on the piano, which lanes to show. On the fretboard, which one part
  to show.

Your choices are kept with your settings.
