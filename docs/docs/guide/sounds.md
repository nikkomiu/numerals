---
title: Sounds and instruments
---

# Sounds and instruments

Numerals can play each lane through a real instrument sound instead of its simple built-in
synth. The sounds come from a **sound pack**: a General MIDI SoundFont (`.sf2`) with pianos,
basses, strings, guitars, winds and more. Packs work in the app, the plugin and the
[browser version](#in-the-browser).

## Get a pack

Open **Settings › Sounds**. It lists three free packs that Numerals can download for you:

| Pack | Size | Good for | Licence |
|---|---|---|---|
| **GeneralUser GS** | 32 MB | A small, balanced first pack | GeneralUser GS License v2.0 |
| **FluidR3 GM** | 148 MB | The classic all-round pack | MIT |
| **MuseScore General** | 216 MB | Large and detailed | MIT |

Click **Download**. A bar shows the progress, and **Cancel** stops it. Numerals checks the file
when it arrives and only keeps it if it is complete and readable. The first pack you download
becomes the one in use. **About** opens the pack's home page, and **Remove** deletes it again.

FluidR3 GM comes from the PianoBooster project's copy, because the original site is gone.

### Your own packs

Any other `.sf2` file works too. Copy it into the folder shown at the bottom of the Sounds page
and it appears under **Your packs**. The folder is:

- macOS: `~/Library/Application Support/Numerals/SoundFonts`
- Windows: `%APPDATA%\Numerals\SoundFonts`
- Linux: `~/.local/share/numerals/soundfonts`

## In the browser

The browser version has the same **Settings › Sounds** page, with two differences:

- It only offers **GeneralUser GS** to download. The servers of the other two packs don't let a
  web page fetch them.
- **Open .sf2 file** adds any pack from your computer, including FluidR3 GM or MuseScore General
  if you download them yourself. The file is not uploaded anywhere.

Packs are stored in the browser for the site, so you only add them once. **Remove** deletes a
stored pack, and so does clearing the site's data. If the browser won't store a pack (private
browsing, or not enough space), it lasts until you close the page. A very large pack uses a lot
of memory and can make the page pause while it loads.

## Choose the pack

The **Sound pack** menu at the top of the Sounds page picks the pack all lanes use. **None:
built-in synth** turns packs off. You can only use one pack at a time, but each lane picks its
own instrument from it.

## Choose each lane's instrument

The [Outputs tab](outputs.md) has an **Instrument** row for each lane. Click a lane's instrument to pick
one:

- **Built-in synth**: Numerals' own simple sound, as before.
- The 16 General MIDI families (**Piano**, **Bass**, **Strings**, **Brass**…), each with its
  eight instruments.
- **Other banks**: extra sounds the pack has beyond General MIDI, such as drum kits and
  variations.

The lanes start on Acoustic Grand Piano (chords and the on-screen piano), Electric Bass
(finger) (bass) and Flute (melody). Each lane's instrument is saved with the song. Picking one turns the lane's
**Sound** on, so you hear it straight away. If no pack is in use, the instrument shows
"(no pack)" and the lane plays the built-in synth.

Instruments only change what Numerals plays itself. MIDI sent to your DAW or synths is the same
as before. In a DAW, use the host's instruments for the final sound.
