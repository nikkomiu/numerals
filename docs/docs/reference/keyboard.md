---
title: Keyboard shortcuts
---

# Keyboard shortcuts

Most of these keys can be changed, and there are presets that follow other DAWs: see
[Changing the shortcuts](#changing-the-shortcuts). The tables show the default (Numerals) preset.

Click the chord staff or the melody grid first, so it has the keyboard. Shortcuts do nothing
while you type in a text box, such as a section name or the Find box.

## Chord staff

| Keys | Action |
|---|---|
| <kbd>1</kbd>–<kbd>7</kbd> | Insert the chord on that degree at the cursor |
| <kbd>0</kbd> | Insert a rest |
| <kbd>H</kbd> <kbd>J</kbd> <kbd>K</kbd> <kbd>L</kbd> <kbd>;</kbd> | Set the length: sixteenth, eighth, quarter, half, whole. With <kbd>Shift</kbd>, add that length instead |
| <kbd>/</kbd> | Split the chord at the cursor |
| <kbd>G</kbd> | Tie neighbouring chords on the same root |
| <kbd>E</kbd> | Cycle the chord size (triad, seventh, ninth…) |
| <kbd>I</kbd> | Cycle the inversion |
| <kbd>↑</kbd> <kbd>↓</kbd> | Move the selected chord's root up or down a degree |
| <kbd>←</kbd> <kbd>→</kbd> | Move the cursor. With <kbd>Shift</kbd>, extend the selection |
| <kbd>A</kbd> | Select the whole section |
| <kbd>C</kbd> <kbd>X</kbd> <kbd>V</kbd> | Copy, cut, paste. Pasting Theory Tab JSON imports its chords and melody at the cursor |
| <kbd>Shift</kbd>+<kbd>D</kbd> | Duplicate the selection |
| <kbd>Delete</kbd>, <kbd>Backspace</kbd> | Delete the selection |
| <kbd>Z</kbd>, <kbd>Shift</kbd>+<kbd>Z</kbd> | Undo, redo |
| <kbd>Enter</kbd> (hold) | Hear the selected chord |
| <kbd>Space</kbd> | Play or stop, wherever the focus is (except while typing in a field). In the plugin when linked, the host gets the key instead |
| <kbd>Shift</kbd>+<kbd>Page Up</kbd> / <kbd>Page Down</kbd> | Open the previous or next section |
| <kbd>8</kbd> | Open the chord finder |
| <kbd>P</kbd> | Show or hide the inspector |
| <kbd>Escape</kbd> | Clear the selection and stop the sound |

## Melody grid

| Keys | Action |
|---|---|
| <kbd>1</kbd>–<kbd>7</kbd> | Add a note on that degree at the melody cursor, in the octave nearest the last note |
| <kbd>0</kbd> | Rest: move the cursor on by the note length |
| <kbd>H</kbd> <kbd>J</kbd> <kbd>K</kbd> <kbd>L</kbd> <kbd>;</kbd> | Set the note length, and resize the selected note |
| <kbd>↑</kbd> <kbd>↓</kbd> | Move the selected note a degree. With <kbd>Shift</kbd>, an octave; with <kbd>Alt</kbd>, sharpen or flatten it |
| <kbd>←</kbd> <kbd>→</kbd> | Select the previous or next note |
| <kbd>Delete</kbd>, <kbd>Backspace</kbd> | Delete the selected note |
| <kbd>R</kbd> | Turn Record on or off |
| <kbd>Z</kbd>, <kbd>Shift</kbd>+<kbd>Z</kbd>, <kbd>Space</kbd>, <kbd>P</kbd>, <kbd>Escape</kbd> | As on the chord staff |

## Menus (app)

| macOS | Windows and Linux | Action |
|---|---|---|
| <kbd>⌘N</kbd> | <kbd>Ctrl+N</kbd> | New song |
| <kbd>⌘O</kbd> | <kbd>Ctrl+O</kbd> | Open song |
| <kbd>⌘S</kbd> | <kbd>Ctrl+S</kbd> | Save song |
| <kbd>⇧⌘S</kbd> | <kbd>Ctrl+Shift+S</kbd> | Save song as |
| <kbd>⌘P</kbd> | <kbd>Ctrl+P</kbd> | [Print sheet music](../guide/printing.md) |
| <kbd>⌘Z</kbd> | <kbd>Ctrl+Z</kbd> | Undo |
| <kbd>⇧⌘Z</kbd> | <kbd>Ctrl+Shift+Z</kbd> | Redo |
| <kbd>⌘,</kbd> | <kbd>Ctrl+,</kbd> | Settings |
| <kbd>⌘1</kbd> | <kbd>Ctrl+1</kbd> | Show or hide the melody lane |
| <kbd>⌘2</kbd> | <kbd>Ctrl+2</kbd> | Show or hide the piano and fretboard |
| <kbd>⌘3</kbd> | <kbd>Ctrl+3</kbd> | Show or hide the chord palette |
| <kbd>⌘4</kbd> | <kbd>Ctrl+4</kbd> | Show or hide the inspector |
| <kbd>⇧⌘C</kbd> | <kbd>Ctrl+Shift+C</kbd> | Open the inspector on its Chord tab |
| <kbd>⇧⌘I</kbd> | <kbd>Ctrl+Shift+I</kbd> | Open the inspector on its Song tab |
| <kbd>⇧⌘O</kbd> | <kbd>Ctrl+Shift+O</kbd> | Open the inspector on its Outputs tab |
| <kbd>⇧⌘M</kbd> | <kbd>Ctrl+Shift+M</kbd> | Open the inspector on its Mixer tab (app only) |
| <kbd>⌘+</kbd> | <kbd>Ctrl++</kbd> | Zoom in |
| <kbd>⌘-</kbd> | <kbd>Ctrl+-</kbd> | Zoom out |
| <kbd>⌘0</kbd> | <kbd>Ctrl+0</kbd> | Zoom back to 100% |
| <kbd>⌘Q</kbd> | | Quit |

In the plugin the host keeps these keys, so use the menu button at the left of the top bar.

## Changing the shortcuts

Open **Settings › Shortcuts**.

- **Preset** picks a set of keys. **Numerals** is the default. **FL Studio**, **Bitwig Studio**,
  **Ableton Live**, **Logic Pro**, **REAPER**, **Cubase** and **Studio One** carry over the keys
  those DAWs use for things Numerals also does (panels, duplicate, split, redo, save as, zoom) and
  leave the rest as they are. They are from memory of each DAW's defaults, not checked against
  every version, so change any key that is not what you expect. Choosing a preset replaces your
  own changes.
- Each command lists its keys. Click a key, then press the new keys to replace it; **Add** gives
  the command another key; the minus removes one; the arrow puts the command back to the preset's
  keys. **Undo my changes** goes back to the preset's own keys for everything.
- Giving a key to a command takes it from the command that had it, and says so.
- A key with <kbd>Ctrl</kbd> (<kbd>⌘</kbd> on macOS), <kbd>Alt</kbd> or a function key works
  anywhere in the window. A plain key, such as <kbd>G</kbd>, works only with the staff or melody
  grid focused, so typing in a text box never triggers it.
- <kbd>1</kbd>–<kbd>7</kbd>, the arrow keys, <kbd>Delete</kbd>, <kbd>Backspace</kbd>,
  <kbd>Enter</kbd>, <kbd>Esc</kbd>, <kbd>Space</kbd>, <kbd>Tab</kbd> and plain <kbd>C</kbd>,
  <kbd>X</kbd>, <kbd>V</kbd> are the same in every preset and cannot be given to a command.
  <kbd>⌘,</kbd> (Settings) and <kbd>⌘Q</kbd> are fixed too.
- In a DAW the host keeps keys such as <kbd>Ctrl+S</kbd> and <kbd>Ctrl+Z</kbd>, so the file
  commands are not listed there and the others work while the staff or melody grid is focused.
  The keys are saved with your other settings, shared between the app and the plugin.
