//! The app's MIDI ports. Keyboards are heard as they are plugged in; notes go out on a virtual
//! source named "Numerals" (for other apps) and to every connected device. A controller's DAW
//! port is left alone here: the editor drives it.

use midir::os::unix::VirtualOutput;
use midir::{MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use numerals::embedded::Midi;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::time::{Duration, Instant};

const NAME: &str = "Numerals";
const SCAN_EVERY: Duration = Duration::from_secs(2);
/// More than a block ever holds; beyond it messages are dropped rather than waited for.
const QUEUE: usize = 1024;

type Note = (bool, u8, f32);

/// The audio thread's ends of the two queues.
pub struct Ports {
    notes: Receiver<Note>,
    out: SyncSender<[u8; 3]>,
}

impl Midi for Ports {
    fn input(&mut self) -> Option<Note> {
        self.notes.try_recv().ok()
    }

    fn output(&mut self, message: [u8; 3]) {
        let _ = self.out.try_send(message);
    }
}

pub fn client() -> Option<MidiInput> {
    MidiInput::new(NAME).ok()
}

pub fn start() -> Ports {
    let (note_tx, notes) = sync_channel(QUEUE);
    let (out, out_rx) = sync_channel(QUEUE);
    let spawned = std::thread::Builder::new()
        .name("numerals-midi".into())
        .spawn(move || run(&note_tx, &out_rx));
    if let Err(e) = spawned {
        eprintln!("no MIDI: {e}");
    }
    Ports { notes, out }
}

/// Ours to read from or write to: not our own source, and not a DAW port.
fn plain(name: &str) -> bool {
    name != NAME && !name.contains("DAW")
}

/// Send what the engine plays, and follow devices coming and going.
fn run(notes: &SyncSender<Note>, out: &Receiver<[u8; 3]>) {
    let mut source = MidiOutput::new(NAME)
        .ok()
        .and_then(|o| match o.create_virtual(NAME) {
            Ok(c) => Some(c),
            Err(e) => {
                eprintln!("no virtual MIDI source: {e}");
                None
            }
        });
    let mut inputs: HashMap<String, MidiInputConnection<()>> = HashMap::new();
    let mut outputs: HashMap<String, MidiOutputConnection> = HashMap::new();
    let mut scanned: Option<Instant> = None;
    loop {
        if scanned.is_none_or(|t| t.elapsed() >= SCAN_EVERY) {
            scan_inputs(&mut inputs, notes);
            scan_outputs(&mut outputs);
            scanned = Some(Instant::now());
        }
        match out.recv_timeout(SCAN_EVERY) {
            Ok(message) => {
                for port in source.iter_mut().chain(outputs.values_mut()) {
                    let _ = port.send(&message);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            // The audio stream is gone, so nothing more will be played.
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn scan_inputs(open: &mut HashMap<String, MidiInputConnection<()>>, notes: &SyncSender<Note>) {
    let Ok(scan) = MidiInput::new(NAME) else {
        return;
    };
    let ports = scan.ports();
    open.retain(|id, _| ports.iter().any(|p| p.id() == *id));
    for port in ports {
        let id = port.id();
        if open.contains_key(&id) || !scan.port_name(&port).is_ok_and(|n| plain(&n)) {
            continue;
        }
        let Ok(input) = MidiInput::new(NAME) else {
            continue;
        };
        let notes = notes.clone();
        let heard = move |_: u64, raw: &[u8], _: &mut ()| {
            // One packet can carry several messages.
            for m in raw.windows(3) {
                let velocity = f32::from(m[2]) / 127.0;
                let note = match m[0] & 0xF0 {
                    0x90 => (m[2] > 0, m[1], velocity),
                    0x80 => (false, m[1], 0.0),
                    _ => continue,
                };
                if m[1] < 128 && m[2] < 128 {
                    let _ = notes.try_send(note);
                }
            }
        };
        match input.connect(&port, "numerals-keys", heard, ()) {
            Ok(c) => {
                open.insert(id, c);
            }
            Err(e) => eprintln!("MIDI input: {e}"),
        }
    }
}

fn scan_outputs(open: &mut HashMap<String, MidiOutputConnection>) {
    let Ok(scan) = MidiOutput::new(NAME) else {
        return;
    };
    let ports = scan.ports();
    open.retain(|id, _| ports.iter().any(|p| p.id() == *id));
    for port in ports {
        let id = port.id();
        if open.contains_key(&id) || !scan.port_name(&port).is_ok_and(|n| plain(&n)) {
            continue;
        }
        let Ok(output) = MidiOutput::new(NAME) else {
            continue;
        };
        match output.connect(&port, "numerals-play") {
            Ok(c) => {
                open.insert(id, c);
            }
            Err(e) => eprintln!("MIDI output: {e}"),
        }
    }
}
