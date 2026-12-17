---
title: Melody
---

# Melody

The melody grid sits above the chord staff. It is a piano roll whose rows are **scale
degrees**, numbered 1–7 in each octave and coloured like the chords. Rows that are tones of the
chord sounding at that moment are shaded, so you can see which notes fit. Hover a chord block
on the staff and its stretch of the grid lights up, its tones are marked across the grid, and
the notes that fit it are ringed in green; hover a chord in the palette and the same marks show
in pink. Notes outside the key
sit on their degree's row with a ♯ or ♭ mark.

![The melody grid above the chord staff](/img/screenshots/melody-staff.png)

Note names run down the left edge. Each C also shows its octave number (C4 is middle C), and
the octave from middle C up is shaded a little lighter, so you can find your place. To number
octaves differently (some DAWs call middle C C3 or C5), choose **Octave names** in
**Settings › Interface**. Placed notes show ♯ or ♭ when they are outside the key.

When the last bar has anything in it, an empty bar is shown after it, in the melody grid and on
the chord staff, as a buffer to work in. Adding a note or chord there makes the section a bar
longer.

The grid is at least nine rows tall (an octave and two more) and grows with the window, up to three
octaves. Scroll the wheel to move up and down; **Settings › Interface** sets how fast.

Show or hide it with its button at the top right.

## With the mouse

- **Click** an empty spot to add a note; drag to place it. A new note starts on a slot of its
  own size: a quarter note lands on the start of a quarter-note slot, an eighth on an eighth,
  and so on. Hold <kbd>Alt</kbd> to place it on the finest grid (a sixteenth) instead. Dragging a
  note afterwards moves it in sixteenths.
- **Click a note name** on the left edge to hear that note, for as long as you hold it.
- **Drag** a note to move it, or drag its right edge to resize it.
- **Right-click** a note to delete it. By default you can also hold the right button and drag
  across notes to delete each one the pointer passes over, in one undo step. Turn this off in
  **Settings › Interface › Right-drag to erase notes** to have a right-click delete only the
  note under the pointer.
- New notes take the length of the note you last clicked, drew or resized, as in a piano roll.

## With the keyboard

Click the grid so it has the keyboard, then:

| Keys | Does |
|---|---|
| <kbd>1</kbd>–<kbd>7</kbd> | Adds a note on that degree at the melody cursor, in the octave nearest the last note |
| <kbd>0</kbd> | A rest: moves the cursor on by the note length |
| <kbd>H</kbd> <kbd>J</kbd> <kbd>K</kbd> <kbd>L</kbd> <kbd>;</kbd> | Note length, sixteenth to whole (resizes the selected note) |
| <kbd>↑</kbd> <kbd>↓</kbd> | Moves the selected note a degree; <kbd>Shift</kbd> an octave; <kbd>Alt</kbd> sharpens or flattens it |
| <kbd>←</kbd> <kbd>→</kbd> | Selects the previous or next note |
| <kbd>Delete</kbd>, <kbd>Backspace</kbd> | Deletes the selected note |
| <kbd>R</kbd> | Turns Record on or off |

<kbd>Z</kbd>, <kbd>Shift</kbd>+<kbd>Z</kbd>, <kbd>Space</kbd>, <kbd>P</kbd> and
<kbd>Escape</kbd> work as on the chord staff.

To play a melody in from a MIDI keyboard, see [MIDI input](midi-input.md).
