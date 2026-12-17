---
title: Hooktheory import
---

# Hooktheory import

The **Hooktheory** tab in the palette uses data from [Hooktheory](https://www.hooktheory.com)'s
public Trends API, which counts how often songs move from one chord to the next. Use it to
build a progression from the most common next chords, find songs that use that progression,
and import it.

![The Hooktheory tab](/img/screenshots/palette-hooktheory.png)

## Sign in

The Trends API needs a free Hooktheory account. Type your username and password and click
**Sign in**.

Your password is sent to Hooktheory to sign in and is never stored. Numerals keeps the session
it gets back in memory only: it is not saved in your songs, settings or host project, so you
sign in again after closing Numerals.

## Build a progression

1. **Next chord** shows the chords that most often come first, each with how often it is
   chosen. Click one to hear it and add it to the progression.
2. The list then shows what most often follows the progression so far. Keep clicking to build
   it up.
3. **Back** removes the last chord; **Clear** starts again.

The chords are shown in the open section's key.

## Find songs

**Find songs** lists songs, with the artist and the part of the song, that use the progression.
Page through them with the arrows, and click **open** to see a song on Hooktheory's site.

## Import

**Import (one bar each)** inserts the progression at the cursor, one chord per bar. Hooktheory
gives chord-to-chord patterns, not a song's full chart, so you can import the progression but not
a song's whole chord sheet.

Numerals sends at most 10 requests every 10 seconds, the limit Hooktheory asks for. If the
lists are slow to fill after many clicks, that limit is why.
