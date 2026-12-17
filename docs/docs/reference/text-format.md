---
title: Text format
---

# Text format

Numerals reads and writes progressions as plain text, so you can keep them in notes, paste them
into a chat, or write them by hand. Use **File › Import › Paste progression text…** or
**Text file…** to read text, and **Copy section as text** or **Song as text…** to write it. See
[Files](../guide/files.md).

```text
# Comments start with a hash and a space.
[Verse] key: C major, 4/4
I V vi IV
| ii:2 V:2 | I |

[Chorus] key: A minor
i VI III VII:2 _:2
```

## Sections

`[Name]` starts a section. After the closing bracket, these settings may follow, separated by
commas:

- `key:` a tonic and a mode, such as `key: C major`, `key: F# minor`, `key: Eb dorian` or
  `key: A harmonic minor`. The mode can also be its short form (`maj`, `min`, `dor`, `phr`,
  `lyd`, `mix`, `loc`, `hmin`, `pdom`). Without a mode, the key is major.
- A meter over 4: `2/4`, `3/4`, `4/4`, `5/4`, `6/4`, `9/4` or `12/4`.

A section without a key or meter takes them from the section before it. Text with no section
header at all becomes one section in the open section's key and meter.

## Chords

- Chords are written as in [Chord syntax](chord-syntax.md): `V7/vi`, `bVII`, `I64`.
- Each chord lasts one bar unless it carries `:beats`, a length in quarter notes. Fractions
  work: `V:2`, `ii:1.5`, `IV:0.5`.
- `_` is a rest, and takes a length the same way: `_:2`.
- Bar lines `|` are only there to help you read; they do not change any lengths.
- Chords can be separated by spaces, commas or bar lines.

## Comments

`#` followed by a space, or at the end of a line, starts a comment that runs to the end of the
line. A `#` touching other text is a sharp, so `#iv` still reads as a chord.

## What it leaves out

Text holds chords, keys and meters only. The melody, outputs and tempo are kept in song files.
