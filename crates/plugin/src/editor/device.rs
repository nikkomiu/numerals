//! The connection to a MIDI controller, driven by its [`Profile`]: find its ports, send its
//! start-up messages, hand back what its controls send, and light its pads.
//!
//! For a Novation Launchkey MK4 this is the DAW port: DAW mode on and off is `9F 0C 7F` and
//! `9F 0C 00`; the pad layout is reported and selected with `B6 1D <mode>` (`02` is the DAW
//! layout); pad colours are SysEx; the screen takes text SysEx (see Novation's "Launchkey MK4
//! Programmer's Reference Guide" v2). All of that is in the profile except the screen text.

use crate::midi_profile::{Message, Profile, Screen, pick};
#[cfg(not(target_os = "android"))]
use midir::{MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
#[cfg(target_os = "android")]
use no_midi::{MidiInputConnection, MidiOutputConnection};

/// Android has no MIDI backend here (midir has none): a controller is never found.
#[cfg(target_os = "android")]
mod no_midi {
    pub struct MidiInputConnection<T>(std::marker::PhantomData<T>);
    pub struct MidiOutputConnection;
    impl MidiOutputConnection {
        pub fn send(&mut self, _msg: &[u8]) -> Result<(), ()> {
            Ok(())
        }
    }
}
use crate::host::RepaintNotifier;
use std::collections::HashMap;
#[cfg(not(target_os = "android"))]
use std::sync::mpsc::channel;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

const SCAN_EVERY: Duration = Duration::from_secs(2);

/// An RGB colour with components in `0..=127`.
pub type LedColor = [u8; 3];

/// Text for a controller's screen: ASCII, with ♭ as the Launchkey's own flat symbol.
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
    out: Option<MidiOutputConnection>,
    rx: Receiver<Message>,
    port: String,
    profile: Profile,
    sku: u8,
}

impl Conn {
    fn send(&mut self, msg: &[u8]) {
        if let Some(o) = &mut self.out {
            let _ = o.send(msg);
        }
    }

    /// A Launchkey screen message: `F0 00 20 29 02 <sku> <body> F7`.
    fn launchkey_sysex(&mut self, body: &[u8]) {
        let mut m = vec![0xF0, 0x00, 0x20, 0x29, 0x02, self.sku];
        m.extend_from_slice(body);
        m.push(0xF7);
        self.send(&m);
    }
}

/// What was asked for when the connection was made, to notice a change.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Wanted {
    profile: Option<String>,
    port: Option<String>,
}

/// The controller connection.
#[derive(Default)]
pub struct Device {
    conn: Option<Conn>,
    wanted: Option<Wanted>,
    last_scan: Option<Instant>,
    /// Input ports seen on the last scan.
    ports: Vec<String>,
    /// Colours last sent, by control id, so only changes go out.
    shown: HashMap<u8, LedColor>,
    /// The pads are on the layout we light.
    layout_ours: bool,
    /// The last message from the controller, and when.
    pub last: Option<(Message, Instant)>,
}

impl Device {
    /// The connected controller's profile and port name.
    pub fn connected(&self) -> Option<(&Profile, &str)> {
        self.conn.as_ref().map(|c| (&c.profile, c.port.as_str()))
    }

    /// Whether the pads show our colours right now.
    pub fn active(&self) -> bool {
        self.conn.is_some() && self.layout_ours
    }

    /// The input ports seen on the last scan.
    pub fn ports(&self) -> &[String] {
        &self.ports
    }

    /// Look at the ports now, if it has not been done lately. Settings uses this while it shows
    /// the port list.
    pub fn refresh_ports(&mut self) {
        if self.last_scan.is_none_or(|t| t.elapsed() >= SCAN_EVERY) {
            self.scan();
        }
    }

    #[cfg(target_os = "android")]
    fn scan(&mut self) {
        self.last_scan = Some(Instant::now());
    }

    #[cfg(not(target_os = "android"))]
    fn scan(&mut self) {
        self.last_scan = Some(Instant::now());
        if let Ok(input) = MidiInput::new("Numerals scan") {
            self.ports = input
                .ports()
                .iter()
                .filter_map(|p| input.port_name(p).ok())
                .collect();
        }
    }

    /// Connect or disconnect as `enabled` says (looking for a controller every two seconds) and
    /// return what its controls sent since the last call. `chosen` is the profile's id, or
    /// `None` to find one by its ports; `port` is the port to use for a profile that does not
    /// find its own.
    pub fn poll(
        &mut self,
        enabled: bool,
        profiles: &[Profile],
        chosen: Option<&str>,
        port: Option<&str>,
        repaint: Option<&RepaintNotifier>,
    ) -> Vec<Message> {
        if !enabled {
            self.close();
            return Vec::new();
        }
        let wanted = Wanted {
            profile: chosen.map(str::to_string),
            port: port.map(str::to_string),
        };
        if self.wanted.as_ref() != Some(&wanted) {
            self.close();
            self.wanted = Some(wanted);
        }
        if self.conn.is_none() && self.last_scan.is_none_or(|t| t.elapsed() >= SCAN_EVERY) {
            self.scan();
            let found = pick(profiles, chosen, &self.ports)
                .and_then(|p| connect(p, port, repaint.cloned()));
            if let Some(mut c) = found {
                for m in c.profile.init.clone() {
                    c.send(&m);
                }
                if c.profile.screen == Some(Screen::LaunchkeyMk4) {
                    c.launchkey_sysex(&[0x04, 0x22, 0x01]);
                    let mut name = vec![0x06, 0x22, 0x00];
                    name.extend(screen_text("Numerals"));
                    c.launchkey_sysex(&name);
                }
                self.layout_ours = true;
                self.shown.clear();
                self.conn = Some(c);
            }
        }
        let mut msgs = Vec::new();
        let mut lost = false;
        if let Some(c) = &self.conn {
            loop {
                match c.rx.try_recv() {
                    Ok(m) => msgs.push(m),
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
        if let Some(c) = &self.conn
            && let Some(w) = c.profile.layout
        {
            for m in &msgs {
                if m.source == w.source {
                    let ours = m.value == w.ours;
                    if ours && !self.layout_ours {
                        // Back from another layout: the pads need their colours again.
                        self.shown.clear();
                    }
                    self.layout_ours = ours;
                }
            }
        }
        if let Some(m) = msgs.last() {
            self.last = Some((*m, Instant::now()));
        }
        msgs
    }

    /// Light the control with this id (changes only).
    pub fn light(&mut self, id: u8, rgb: LedColor) {
        if !self.layout_ours {
            return;
        }
        let Some(c) = &mut self.conn else { return };
        let Some(led) = c.profile.led.clone() else {
            return;
        };
        if self.shown.get(&id) != Some(&rgb) {
            let m = led.message(c.sku, id, rgb);
            c.send(&m);
            self.shown.insert(id, rgb);
        }
    }

    /// Show two lines on the screen for a moment, such as a numeral and its chord symbol.
    pub fn flash_text(&mut self, title: &str, value: &str) {
        let Some(c) = &mut self.conn else { return };
        if c.profile.screen != Some(Screen::LaunchkeyMk4) {
            return;
        }
        // Global temporary display, arrangement 1 (name and value), then fill it and bring it up.
        c.launchkey_sysex(&[0x04, 0x21, 0x01]);
        for (field, text) in [(0u8, title), (1, value)] {
            let mut m = vec![0x06, 0x21, field];
            m.extend(screen_text(text));
            c.launchkey_sysex(&m);
        }
        c.launchkey_sysex(&[0x04, 0x21, 0x7F]);
    }

    /// Hand the controller back: lights off, then its exit messages.
    pub fn close(&mut self) {
        if let Some(mut c) = self.conn.take() {
            if let Some(led) = c.profile.led.clone() {
                for id in self.shown.keys() {
                    let m = led.message(c.sku, *id, [0, 0, 0]);
                    c.send(&m);
                }
            }
            for m in c.profile.exit.clone() {
                c.send(&m);
            }
        }
        self.shown.clear();
        self.last_scan = None;
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(target_os = "android")]
fn connect(
    _profile: &Profile,
    _port: Option<&str>,
    _repaint: Option<RepaintNotifier>,
) -> Option<Conn> {
    None
}

#[cfg(not(target_os = "android"))]
fn connect(
    profile: &Profile,
    port: Option<&str>,
    repaint: Option<RepaintNotifier>,
) -> Option<Conn> {
    let input = MidiInput::new("Numerals controller").ok()?;
    let output = MidiOutput::new("Numerals controller").ok()?;
    let wants = |name: &str| {
        if profile.auto() {
            profile.matches_port(name)
        } else {
            port.is_some_and(|p| p == name)
        }
    };
    let (in_port, name) = input.ports().into_iter().find_map(|p| {
        let n = input.port_name(&p).ok()?;
        wants(&n).then_some((p, n))
    })?;
    // The matching output, if the controller has one (the pads' lights and screen need it).
    let out_port = output
        .ports()
        .into_iter()
        .find(|p| output.port_name(p).is_ok_and(|n| wants(&n)));
    let sku = profile.led.as_ref().map_or(0, |l| l.sku_for(&name));
    let (tx, rx) = channel();
    let input = input
        .connect(
            &in_port,
            "numerals-controller-in",
            move |_, raw, _| {
                if let Some(m) = Message::parse(raw) {
                    let _ = tx.send(m);
                    if let Some(r) = &repaint {
                        r.request_repaint();
                    }
                }
            },
            (),
        )
        .ok()?;
    let out = out_port.and_then(|p| output.connect(&p, "numerals-controller-out").ok());
    Some(Conn {
        _input: input,
        out,
        rx,
        port: name,
        profile: profile.clone(),
        sku,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_text_is_ascii() {
        assert_eq!(screen_text("F♯m"), b"F#m".to_vec());
        assert_eq!(screen_text("♭VII"), vec![0x1D, b'V', b'I', b'I']);
        assert_eq!(screen_text("vii°"), b"viio".to_vec());
    }
}
