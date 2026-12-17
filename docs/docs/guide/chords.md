---
title: Chords
---

# Chords

The chord staff is the row of coloured boxes in the middle of the window. Each box is one chord,
as wide as it lasts and coloured by its scale degree, with the numeral on top and the chord's
name below.

![The chord staff under the melody grid](/img/screenshots/melody-staff.png)

## Adding chords

Click the staff so it has the keyboard (a light outline shows it has focus), then press a
number:

| Key | Adds |
|---|---|
| <kbd>1</kbd>–<kbd>7</kbd> | The chord on that degree of the key: in C major, <kbd>1</kbd> is C (I), <kbd>2</kbd> is Dm (ii), <kbd>5</kbd> is G (V) |
| <kbd>0</kbd> | A rest |

The chord goes in at the **cursor**, the thin vertical line, and the cursor moves on to the end
of it. A new chord lasts as long as the **new chord length** shown in the status bar (a bar, to
begin with). Change it with the duration keys before you type:

| Key | Length |
|---|---|
| <kbd>H</kbd> | Sixteenth note |
| <kbd>J</kbd> | Eighth note |
| <kbd>K</kbd> | Quarter note (one beat) |
| <kbd>L</kbd> | Half note |
| <kbd>;</kbd> | Whole note |

Hold <kbd>Shift</kbd> to *add* to the length instead: <kbd>;</kbd> then <kbd>Shift</kbd>+<kbd>L</kbd>
is a bar and a half. With a chord selected, the same keys resize it.

Clicking a chord, or dragging its end to resize it, also sets the new chord length to that
chord's, so the next chord you type matches it.

You can also click any chord in the [palette](palette.md), or type a whole progression in the
palette's [Find tab](palette.md#find).

## Selecting and moving around

- **Click** a chord to select it and hear it. **Shift-click** another to select everything
  between.
- **Click** an empty spot to move the cursor there.
- <kbd>←</kbd> <kbd>→</kbd> move the cursor chord by chord; add <kbd>Shift</kbd> to extend the
  selection.
- <kbd>A</kbd> selects the whole section. <kbd>Escape</kbd> clears the selection.
- <kbd>Enter</kbd> plays the selection for as long as you hold it.

## Changing chords

With a chord selected:

| Key | Does |
|---|---|
| <kbd>↑</kbd> <kbd>↓</kbd> | Moves the root up or down one degree (I becomes ii) |
| <kbd>E</kbd> | Cycles the size: triad, 7th, 9th, 11th, 13th |
| <kbd>I</kbd> | Cycles the inversion |
| <kbd>8</kbd> | Opens the chord finder, to type the chord by name |
| <kbd>/</kbd> | Splits the chord into two halves |
| <kbd>G</kbd> | Ties it to the next chord when they share a root |
| <kbd>Delete</kbd> or <kbd>Backspace</kbd> | Deletes it |

Everything else (suspensions, added notes, borrowed chords, secondary dominants) is in the
[inspector](inspector.md).

## Resizing with the mouse

Drag the **right edge** of a chord. Later chords move along to make room, or close up when you
shorten it. Hold <kbd>Alt</kbd> (<kbd>Option</kbd> on a Mac) while dragging to grow the chord
*over* its neighbours instead, trimming them.

## Copy, paste and undo

- <kbd>C</kbd>, <kbd>X</kbd>, <kbd>V</kbd>: copy, cut and paste at the cursor.
  <kbd>Shift</kbd>+<kbd>D</kbd> duplicates the selection after itself.
- <kbd>Z</kbd> undoes and <kbd>Shift</kbd>+<kbd>Z</kbd> redoes. They are also in the **Edit**
  menu.

In the plugin these keys work while the Numerals window has the keyboard; your DAW keeps its own
shortcuts otherwise.

## Colours

Every chord is coloured by its degree, in the staff, the palette, the inspector and on a
Launchkey's pads:

| I | ii | iii | IV | V | vi | vii° |
|---|---|---|---|---|---|---|
| Red | Orange | Yellow | Green | Blue | Purple | Pink |

A borrowed or secondary chord takes the colour of the degree its root sits on, so ♭VI is purple
like vi, and V/V is orange like ii.
