//! Novation Launchkey MK4 pads (full size and Mini), driven through the keyboard's DAW port.
//!
//! In DAW mode the 16 pads (two rows of 8) show palette chords in their degree colours, and a
//! press plays the chord (and writes it while Record is armed). The chord's name goes to the
//! keyboard's screen. The protocol comes from Novation's "Launchkey MK4 Programmer's Reference
//! Guide" v2:
//!
//! - DAW mode on and off: `9F 0C 7F` and `9F 0C 00`.
//! - Pad layout, reported and selected: `B6 1D <mode>`, where `02` is the DAW layout.
//! - DAW-layout pads send notes on channel 1: top row `60h`-`67h`, bottom row `70h`-`77h`.
//! - RGB colour: `F0 00 20 29 02 <sku> 01 43 <pad> <r> <g> <b> F7`, components 0-127.
//!   `<sku>` is `14h` for the full-size keyboards and `13h` for the Mini.
//! - Screen: configure `F0 .. 04 <target> <config> F7`, text `F0 .. 06 <target> <field> <text> F7`.

use midir::{MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use nice_plug_egui::RepaintNotifier;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

/// Pads per row, and in all.
pub const ROW: usize = 8;
pub const PADS: usize = 16;

const TOP_NOTE: u8 = 0x60;
const BOTTOM_NOTE: u8 = 0x70;
const DAW_LAYOUT: u8 = 0x02;
const SCAN_EVERY: Duration = Duration::from_secs(2);

/// Something the keyboard told us.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadEvent {
    /// Pad `0..16`: the top row is `0..8`, the bottom row `8..16`.
    Press(usize),
    Release(usize),
    /// The pads switched to another layout (`true` when back on the DAW layout).
    Layout(bool),
}

/// An RGB colour with components in `0..=127`.
pub type PadColor = [u8; 3];

/// Pad index for a DAW-layout note, if it is one.
pub fn pad_for_note(note: u8) -> Option<usize> {
    match note {
        TOP_NOTE..=0x67 => Some((note - TOP_NOTE) as usize),
        BOTTOM_NOTE..=0x77 => Some(ROW + (note - BOTTOM_NOTE) as usize),
        _ => None,
    }
}

/// The note (and LED index) of pad `i`.
pub fn note_for_pad(i: usize) -> u8 {
    if i < ROW {
        TOP_NOTE + i as u8
    } else {
        BOTTOM_NOTE + (i - ROW) as u8
    }
}

/// Parse one message from the DAW port.
pub fn parse(msg: &[u8]) -> Option<PadEvent> {
    match *msg {
        [0x90, note, vel] => pad_for_note(note).map(|i| {
            if vel > 0 {
                PadEvent::Press(i)
            } else {
                PadEvent::Release(i)
            }
        }),
        [0x80, note, _] => pad_for_note(note).map(PadEvent::Release),
        [0xB6, 0x1D, mode] => Some(PadEvent::Layout(mode == DAW_LAYOUT)),
        _ => None,
    }
}

/// Is this port one of a Launchkey's DAW ports? macOS and Linux name them "... DAW In/Out";
/// Windows names the second interface "MIDIIN2 (...)" and "MIDIOUT2 (...)".
pub fn is_daw_port(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("launchkey")
        && (n.contains("daw") || n.starts_with("midiin2") || n.starts_with("midiout2"))
}

/// Text for the keyboard's screen: ASCII, with ♭ as the screen's own flat symbol.
pub fn screen_text(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for c in s.chars() {
        match c {
            '♯' => out.push(b'#'),
            '♭' => out.push(0x1D),
            '𝄪' => out.push(b'x'),
            '𝄫' => out.extend([0x1D, 0x1D]),
            '°' => out.push(b'o'),
            'ø' => out.push(b'%'),
            '♮' => {}
            c if (' '..='~').contains(&c) => out.push(c as u8),
            _ => {}
        }
    }
    out.truncate(16);
    out
}

struct Conn {
    _input: MidiInputConnection<()>,
    out: MidiOutputConnection,
    rx: Receiver<PadEvent>,
    sku: u8,
    name: String,
}

impl Conn {
    fn sysex(&mut self, body: &[u8]) {
        let mut m = vec![0xF0, 0x00, 0x20, 0x29, 0x02, self.sku];
        m.extend_from_slice(body);
        m.push(0xF7);
        let _ = self.out.send(&m);
    }
}

/// The connection to a Launchkey, if one is plugged in.
#[derive(Default)]
pub struct Launchkey {
    conn: Option<Conn>,
    last_scan: Option<Instant>,
    /// Colours last sent, so only changes go out.
    shown: [Option<PadColor>; PADS],
    /// Whether the pads are on the DAW layout (and so ours to colour).
    daw_layout: bool,
}

impl Launchkey {
    /// The connected keyboard's port name.
    pub fn connected(&self) -> Option<&str> {
        self.conn.as_ref().map(|c| c.name.as_str())
    }

    /// Whether the pads show our chords right now.
    pub fn active(&self) -> bool {
        self.conn.is_some() && self.daw_layout
    }

    /// Connect or disconnect as `enabled` says (looking for a keyboard every two seconds), and
    /// return what the pads did since the last call.
    pub fn poll(&mut self, enabled: bool, repaint: Option<&RepaintNotifier>) -> Vec<PadEvent> {
        if !enabled {
            self.close();
            return Vec::new();
        }
        if self.conn.is_none() && self.last_scan.is_none_or(|t| t.elapsed() >= SCAN_EVERY) {
            self.last_scan = Some(Instant::now());
            self.conn = connect(repaint.cloned());
            if let Some(c) = &mut self.conn {
                // DAW mode, the DAW layout on the pads, and our name for it on the screen.
                let _ = c.out.send(&[0x9F, 0x0C, 0x7F]);
                let _ = c.out.send(&[0xB6, 0x1D, DAW_LAYOUT]);
                c.sysex(&[0x04, 0x22, 0x01]);
                let mut name = vec![0x06, 0x22, 0x00];
                name.extend(screen_text("Numerals"));
                c.sysex(&name);
                self.daw_layout = true;
                self.shown = [None; PADS];
            }
        }
        let mut events = Vec::new();
        let mut lost = false;
        if let Some(c) = &self.conn {
            loop {
                match c.rx.try_recv() {
                    Ok(e) => events.push(e),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        lost = true;
                        break;
                    }
                }
            }
        }
        if lost {
            self.conn = None;
        }
        for e in &events {
            if let PadEvent::Layout(daw) = *e {
                if daw && !self.daw_layout {
                    // Back from another layout: the pads need their colours again.
                    self.shown = [None; PADS];
                }
                self.daw_layout = daw;
            }
        }
        events
    }

    /// Colour the pads (changes only).
    pub fn show(&mut self, colors: &[Option<PadColor>; PADS]) {
        if !self.daw_layout {
            return;
        }
        let Some(c) = &mut self.conn else { return };
        for (i, want) in colors.iter().enumerate() {
            let want = want.unwrap_or([0, 0, 0]);
            if self.shown[i] != Some(want) {
                c.sysex(&[0x01, 0x43, note_for_pad(i), want[0], want[1], want[2]]);
                self.shown[i] = Some(want);
            }
        }
    }

    /// Show two lines on the screen for a moment, such as a numeral and its chord symbol.
    pub fn flash_text(&mut self, title: &str, value: &str) {
        let Some(c) = &mut self.conn else { return };
        // Global temporary display, arrangement 1 (name and value), then fill it and bring it up.
        c.sysex(&[0x04, 0x21, 0x01]);
        for (field, text) in [(0u8, title), (1, value)] {
            let mut m = vec![0x06, 0x21, field];
            m.extend(screen_text(text));
            c.sysex(&m);
        }
        c.sysex(&[0x04, 0x21, 0x7F]);
    }

    /// Hand the keyboard back to its own (standalone) mode.
    pub fn close(&mut self) {
        if let Some(mut c) = self.conn.take() {
            for i in 0..PADS {
                c.sysex(&[0x01, 0x43, note_for_pad(i), 0, 0, 0]);
            }
            let _ = c.out.send(&[0x9F, 0x0C, 0x00]);
        }
        self.shown = [None; PADS];
        self.last_scan = None;
    }
}

impl Drop for Launchkey {
    fn drop(&mut self) {
        self.close();
    }
}

fn connect(repaint: Option<RepaintNotifier>) -> Option<Conn> {
    let input = MidiInput::new("Numerals pads").ok()?;
    let output = MidiOutput::new("Numerals pads").ok()?;
    let in_port = input
        .ports()
        .into_iter()
        .find(|p| input.port_name(p).is_ok_and(|n| is_daw_port(&n)))?;
    let (out_port, name) = output.ports().into_iter().find_map(|p| {
        let n = output.port_name(&p).ok()?;
        is_daw_port(&n).then_some((p, n))
    })?;
    let sku = if name.to_ascii_lowercase().contains("mini") {
        0x13
    } else {
        0x14
    };
    let (tx, rx) = channel();
    let input = input
        .connect(
            &in_port,
            "numerals-pads-in",
            move |_, msg, _| {
                if let Some(e) = parse(msg) {
                    let _ = tx.send(e);
                    if let Some(r) = &repaint {
                        r.request_repaint();
                    }
                }
            },
            (),
        )
        .ok()?;
    let out = output.connect(&out_port, "numerals-pads-out").ok()?;
    Some(Conn {
        _input: input,
        out,
        rx,
        sku,
        name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pads_and_notes() {
        assert_eq!(pad_for_note(0x60), Some(0));
        assert_eq!(pad_for_note(0x67), Some(7));
        assert_eq!(pad_for_note(0x70), Some(8));
        assert_eq!(pad_for_note(0x77), Some(15));
        assert_eq!(pad_for_note(0x68), None);
        for i in 0..PADS {
            assert_eq!(pad_for_note(note_for_pad(i)), Some(i));
        }
    }

    #[test]
    fn parses_presses_and_layouts() {
        assert_eq!(parse(&[0x90, 0x61, 100]), Some(PadEvent::Press(1)));
        assert_eq!(parse(&[0x90, 0x61, 0]), Some(PadEvent::Release(1)));
        assert_eq!(parse(&[0x80, 0x72, 0]), Some(PadEvent::Release(10)));
        assert_eq!(parse(&[0xB6, 0x1D, 0x02]), Some(PadEvent::Layout(true)));
        assert_eq!(parse(&[0xB6, 0x1D, 0x01]), Some(PadEvent::Layout(false)));
        assert_eq!(parse(&[0x91, 0x61, 100]), None);
    }

    #[test]
    fn port_names() {
        assert!(is_daw_port("Launchkey MK4 49 DAW Out"));
        assert!(is_daw_port("MIDIIN2 (Launchkey MK4 37)"));
        assert!(!is_daw_port("Launchkey MK4 49 MIDI Out"));
        assert!(!is_daw_port("IAC Driver Bus 1"));
    }

    #[test]
    fn screen_text_is_ascii() {
        assert_eq!(screen_text("F♯m"), b"F#m".to_vec());
        assert_eq!(screen_text("♭VII"), vec![0x1D, b'V', b'I', b'I']);
        assert_eq!(screen_text("vii°"), b"viio".to_vec());
    }
}
