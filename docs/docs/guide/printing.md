---
title: Printing sheet music
---

# Printing sheet music

Numerals can write your song as sheet music: a melody staff, a piano part on treble and bass
staves, and a guitar part as notes, tab or both. Choose **File › Print sheet music…**
(<kbd>⌘P</kbd>, <kbd>Ctrl+P</kbd> elsewhere).

## The print window

The left side holds the choices, and the right side shows the pages exactly as they will print.
The preview updates as you change anything. Turn pages with the arrows under it, or scroll over
the page.

- **Title** goes at the top of the first page. It starts as the title on the inspector's **Song**
  tab, or else the song's file name.
- **Parts**:
  - **Melody**: the melody lane on a treble staff.
  - **Piano (treble and bass)**: the chords and the bass lane, split between the hands at
    middle C, so each hand reads near its own staff.
  - **Guitar**: **None**, **Staff** (notes on a treble clef an octave up, as guitar music is
    written), **Tab**, or **Both** joined by a brace. The guitar plays the same shapes the
    [fretboard](keys.md) shows first.
- **Labels**: **Chord symbols above** the music, and **Roman numerals below** it.
- **Song details**: the subtitle under the title, the genre on the left, the author and
  arranger on the right, and the copyright at the foot of the first page. They come from the
  [inspector](inspector.md)'s **Song** tab.
- **Range**: the **Whole song**, or only the **Open section**. Each section starts with its name
  in a box, and its own key and time signature.
- **Paper**: **US Letter** or **A4**.

The parts use the lanes' octave settings from the [outputs](outputs.md), so the notes match
what plays.

## Bars per line

The time signature sets how many bars go on a line:

| Beats in a bar | Bars per line |
|---|---|
| 2, 3, 4 | 4 |
| 5, 6 | 3 |
| 9, 12 | 2 |

A section always starts a new line, so its last line may hold fewer. When the bars are too full
to fit, the whole score is printed a little smaller instead of moving a bar to the next line.

## Print, save or export

- **Print…** opens the pages in your PDF viewer (Preview on macOS). Print from there, where you
  can pick the printer, copies and pages.
- **Save PDF…** saves the same pages as a PDF file.
- **Export MusicXML…** saves the same parts as MusicXML for MuseScore, Dorico, Sibelius,
  Finale and other notation apps, to edit or arrange further. It includes the chord symbols and
  the guitar's tab. **File › Sheet music as MusicXML…** saves it directly with the choices from
  the print window.

Your choices are kept until you close Numerals.
