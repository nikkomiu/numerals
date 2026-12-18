---
title: Themes
---

# Themes

**Settings › Theme** changes how Numerals looks: its colours, how solid the glass panels are,
and how fast things move. Changes apply as you make them.

## Pick a theme

The card at the top shows the theme in use. Below it, each theme is a tile with its chord
colours: **Built in** has **Numerals** (purple, the default), **Midnight** (blue), **Graphite**
(neutral grey with orange) and **Pastel** (softer chord colours), and **Saved** lists your own.
Click a tile to use it. This replaces your current colours, so save them first if you want to
keep them.

## Adjust it

- **Saturation**: 0 is grey, 1 is the colours as picked, 2 is twice as vivid.
- **Brightness**: every colour lighter or darker.
- **Glass opacity**: how solid the key picker, menus and popups are over what is behind them.
- **Grid shading**: how strongly the chord colours tint the melody grid.
- **Animation speed**: 0 turns animations off, 2 is twice as fast.

**Dark piano keys** draws the [piano](keys.md) in dark colours. It starts on when the theme's
background is dark; switch it off for the usual white and black keys. It is saved with the theme.

Below the knobs you can pick each colour:

- **Chord colours**: one for each scale degree, 1 to 7. They colour the chord blocks, the
  palette and the inspector.
- **Melody rows 1-7**: the same as the chord colours, or turn off **Same as the chord colours**
  to give the melody grid its own.
- **Interface colours**: the accent, backgrounds, borders, text, cursor, playhead, the two hover
  rings, and the success, danger and warning colours.

## Save and share themes

The card at the top has what you can do with the theme in use:

- **Save as…** keeps your colours and settings as a theme of your own. Type a name and click
  **Save** (or press <kbd>Enter</kbd>). If the name is taken, the button says **Replace**. The
  built-in names can't be reused.
- **Save** appears when you have changed a saved theme, and updates it. **Revert** goes back to
  the theme as it was.
- **Rename** gives a saved theme a new name, and renames its file.
- **Delete** removes a saved theme's file, after asking. Your current colours stay.
- **Export…** writes the theme to a file wherever you choose.

Saved themes are JSON files in a `themes` folder beside your settings. To share one, send the
file you exported. To add one someone sent you, click **Open folder** beside **Saved** and copy
the file in. It shows up within a few seconds. The folder is:

- macOS: `~/Library/Application Support/Numerals/themes`
- Windows: `%APPDATA%\Numerals\themes`
- Linux: `~/.config/numerals/themes`

A theme file is plain JSON. `preset` is the theme's name, and colours are `#rrggbb`. Any field
can be left out, and Numerals uses the Numerals theme's value for it. A file that can't be read
is listed under **Could not read**.

```json
{
  "preset": "Ember",
  "accent": "#e8590c",
  "background": "#140d0a",
  "chords": ["#e03131", "#f76707", "#fab005", "#2f9e44", "#1971c2", "#7048e8", "#d6336c"],
  "saturation": 1.0,
  "overlay_opacity": 0.75
}
```
