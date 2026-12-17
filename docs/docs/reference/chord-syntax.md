---
title: Chord syntax
---

# Chord syntax

The [Find](../guide/palette.md#find) tab and the [text format](text-format.md) read chords
written as Roman numerals relative to the key, the way they appear on the staff.

```text
I vi IV9 I64 iiadd9 bVI #ivo i7dor V7/ii
```

Separate chords with spaces, commas, bars (`|`) or dashes, as in `I-V-vi-IV`.

## The parts of a chord

A chord is written in this order; only the root is needed:

| Part | Examples | Meaning |
|---|---|---|
| Accidental | `b`, `#`, `♭`, `♯` | Lower or raise the root a half step: `bVII`, `#iv` |
| Root | `I`–`VII`, `i`–`vii`, `1`–`7` | The scale degree |
| Quality | `o` or `°`, `+`, `ø` or `%` | Diminished, augmented, half-diminished |
| Figure | `7` `9` `11` `13`, `6` `64`, `65` `43` `42` | Size and inversion |
| Modifiers | `sus2`, `add9`, `b9`… | See below; several may follow one another |
| Secondary | `/V`, `/ii`, `/5` | A chord aimed at another degree |

### Root and quality

Case matters. An uppercase numeral asks for a major triad (`IV`), lowercase for minor (`iv`).
Add `o` for diminished (`viio`), `+` for augmented (`III+`) or `ø` for half-diminished
(`viiø7`). Mixed case, such as `Iv`, is an error.

A number root (`1`–`7`) takes whatever chord the key gives, so `5` in C major is `V` and in
A minor is `v`.

If the chord you ask for is not in the key, Numerals borrows it from the closest mode on the
same tonic: `iv` in a major key comes from the parallel minor.

### Figures

| Figure | Chord |
|---|---|
| (none) | Triad, root position |
| `6` | Triad, first inversion |
| `64` | Triad, second inversion |
| `7` | Seventh, root position |
| `65` | Seventh, first inversion |
| `43` | Seventh, second inversion |
| `42` (or `2`) | Seventh, third inversion |
| `9`, `11`, `13` | Ninth, eleventh, thirteenth |

For an inverted extended chord, give the size in brackets after the figure: `I65(9)`.

### Modifiers

| Modifier | Meaning |
|---|---|
| `sus2`, `sus4` (or `sus`) | Replace the third with the second or fourth |
| `add9`, `add11`, `add13` | Add the ninth, eleventh or thirteenth on its own |
| `no3` (or `omit3`), `no5` | Leave out the third or fifth |
| `b5`, `#5`, `b9`, `#9`, `#11`, `b13` | Alter a tone |
| `maj`, `min`, `dor`, `phr`, `lyd`, `mix`, `loc`, `hmin`, `pdom` | Borrow from a mode: major, minor, Dorian, Phrygian, Lydian, Mixolydian, Locrian, harmonic minor, Phrygian dominant |

For example, `i7dor` is the minor seventh on the tonic, borrowed from Dorian.

### Secondary chords

`V/`, `IV/` and `vii°/` (with any figure) can point at another degree: `V7/ii`, `viio/V`,
`IV/IV`. The target is a numeral or a number from 1 to 7.

## Errors

The Find tab says what it could not read, such as an unknown figure (`I8`), text it did not
expect (`Ixyz`), or a secondary kind it does not support (`ii/V`).
