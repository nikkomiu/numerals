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

The Trends API needs a free Hooktheory account. Until you sign in, the tab explains what
Hooktheory adds and has a **Sign in to Hooktheory…** button, which opens a small dialog for
your username and password. You can also sign in under **Settings, Account** (in the **3rd
party** section), which also shows who is signed in and has a **Sign out** button. While the tab
is open, the toolbar on its left has a sign-out button at the bottom.

Your password is sent to Hooktheory to sign in. Numerals keeps the session it gets back in
memory only: it is never saved in your songs, settings or host project. Hooktheory's API gives
a username, not a display name, so that is what Numerals shows.

Tick **Remember me** to stay signed in. Numerals then keeps your username and password in your
system's password store (the macOS Keychain, the Windows Credential Manager, or the Secret
Service on Linux, such as GNOME Keyring or KWallet), never in a file. It signs you in when
Numerals opens, and again whenever Hooktheory's short session runs out. **Sign out** forgets
the saved password. If Hooktheory rejects a saved password (say you changed it), Numerals
forgets it and asks you to sign in again.

## Next chord from your song

**From your song** (the default) looks at the chords just before the cursor, up to four, and
shows the chords that most often come next, each with how often it is chosen. Click one to
insert it at the cursor; the list then updates for the new chord. If Hooktheory has no data
after all of those chords, Numerals uses fewer, and says so. With nothing before the cursor,
you see the most common first chords.

Hooktheory names chords by root, size and inversion, so added tones, alterations and
suspensions on your chords are left out when asking.

## Build a progression

**Build separately** is the stand-alone builder, apart from your song:

1. **Next chord** shows the chords that most often come first. Click one to hear it and add it
   to the progression.
2. The list then shows what most often follows. Keep clicking to build it up.
3. **Back** removes the last chord; **Clear** starts again.

The chords are shown in the open section's key.

## Songs with this progression

The button at the top of the tab's left toolbar shows or hides a panel on the right with songs,
with the artist and the part of the song, that use the progression (the chords shown after
"After", or the one you are building). Drag the divider to resize it; it never gets narrower
than one card. Songs show one per row, and two or three per row when the panel is wide enough.
Page through them with the arrows, and click a card to see the song on Hooktheory's site.

Hooktheory's API sends no artwork, so each card has a coloured tile with the song's first
letter in its place.

## Import

In **Build separately**, **Import (one bar each)** inserts the progression at the cursor, one chord per bar. Hooktheory
gives chord-to-chord patterns, not a song's full chart, so you can import the progression but not
a song's whole chord sheet.

Numerals sends at most 10 requests every 10 seconds, the limit Hooktheory asks for. If the
lists are slow to fill after many clicks, that limit is why.
