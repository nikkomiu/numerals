---
title: DAW setup
---

# DAW setup

Numerals is a CLAP plugin. It takes MIDI in, sends MIDI out, and plays its preview sound on a
stereo audio output. The details below vary between hosts, so check your host's manual for how
it routes MIDI from one plugin to another.

## Load the plugin

1. [Install](../install.md) the CLAP and rescan plugins in your host.
2. Put **Numerals** on a track that can take a MIDI-out plugin. Some hosts call this an
   instrument track; others need a MIDI track with Numerals as an effect.
3. Open the plugin window and add some chords.

You should hear the preview sound straight away. Turn it off in the
[outputs](outputs.md) once your own instruments are connected.

## Route MIDI to your instruments

Each lane sends on its own channel: chords on 1, bass on 2, melody on 3 by default.

1. Create a track for each instrument you want Numerals to play.
2. Set each track's MIDI input to Numerals' output, filtered to the lane's channel.
3. Arm or monitor those tracks so they play what arrives.

To record the result as MIDI clips, record on those tracks while Numerals plays, or use
**File › Export › Section as MIDI** (or **Song as MIDI**) and drag the file into your project.
See [Files](files.md).

## Linked and unlinked

The link button at the left of the top bar sets how Numerals keeps time.

- **Linked** (the default): Numerals follows the host's tempo and transport. Press play in the
  host to hear the open section. Set **Starts at** in the section menu to the bar and beat where
  the section begins in your arrangement, and it plays in place.
- **Unlinked**: Numerals ignores the host's transport and plays the open section at the song
  tempo with its own **Play** button or <kbd>Space</kbd>. This is handy for trying ideas without
  moving the host's playhead.

The status beside the play mode tells you what Numerals sees, such as **Host playing** or
**Host stopped · Press play in the host**. **Host gives no transport** means the host is not
sending tempo or position; unlink to play anyway.

## Saving

The song is saved inside your host project, so it comes back when you reopen the project. Use
**File › Save song** as well if you want a copy you can open in the app or another project.
