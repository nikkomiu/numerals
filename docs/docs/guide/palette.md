---
title: The palette
---

# The palette

The palette is the dock at the bottom of the window. Click a chord in it to insert it at the
cursor; hover over one to hear it first. Its tabs give you five ways to find a chord.

To hear chords another way, open **Settings › Interface** and pick **Right-click to hear** or
**Shift + hover to hear** under Palette chords. A click always places the chord.

Show or hide the palette with its button at the top right, and drag its top edge to make it
taller.

## Chords

Every common chord in the key, one row per kind: the seven **diatonic** chords, chords
**borrowed** from the parallel major or minor, **secondary dominants**, and **sevenths**.

![The Chords tab](/img/screenshots/palette-chords.png)

## Popular

The chords songs use most, starting with the diatonic triads I ii iii IV V vi vii° and then, a
row each, sevenths and extensions, inversions, suspended and added chords, borrowed chords and
secondary chords.

![The Popular tab](/img/screenshots/palette-popular.png)

## Find

Type chords by their numerals, separated by spaces, and press <kbd>Enter</kbd> or **Insert**
to add them all at the cursor. A preview shows what each one will be as you type. Press
<kbd>8</kbd> on the staff to jump here.

![The Find tab with a progression typed in](/img/screenshots/palette-find.png)

Upper case is major and lower case minor: `I`, `vi`. Add sizes, inversions and more after the
numeral: `V7`, `ii9`, `I64`, `IVadd9`, `Vsus4`, `bVII`, `V7/vi`, `#ivo`. The full grammar is in
[Chord syntax](../reference/chord-syntax.md).

## Progressions

Progressions ready to drop in, in three groups:

- **My progressions**: your own, in every song. They are saved with your settings, in
  `progressions.json` in the [settings folder](../standalone.md).
- **In this song**: progressions saved in the song file (and so in the host project), to share
  with whoever opens it.
- **Common progressions**: pop, doo-wop, the jazz ii–V–I, the blues turnaround, Pachelbel's
  canon, a circle of fifths, Mixolydian rock and more.

Click **+** on a card to add it at the cursor, or click a single chord in it. Right-click a card
to copy it to your progressions or the song, or to delete it. Cards are all the same width;
long progressions wrap onto more lines, split evenly.

**New progression** opens a form: give it a name, type its chords in numerals (such as
`I V vi IV`, the same as the [Find](#find) tab), choose **My progressions** or **This song**, and
press **Save**. Edit or delete your own progressions in **Settings › Progressions**.

![The Progressions tab](/img/screenshots/palette-progressions.png)

## Hooktheory

Build a progression one chord at a time from what popular songs most often play next, see which
songs use it, and import it. This needs a free Hooktheory account. See
[Hooktheory import](hooktheory.md).

## Launchkey pads

A linked Novation Launchkey MK4 shows the palette on its pads. See
[MIDI input](midi-input.md#launchkey-mk4).
