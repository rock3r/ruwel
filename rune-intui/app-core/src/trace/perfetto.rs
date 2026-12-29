//! Perfetto's trace format: protocol buffers, by hand. The numbers of the fields are those of `protos/perfetto/trace/` in
//! <https://github.com/google/perfetto>.
use super::{Event, Piece, Trace, What};
use std::{collections::{BTreeMap, HashMap, HashSet}, process, sync::{Arc, OnceLock}, time::Instant};

/// The track of the process. The other tracks have the numbers after it.
const PROCESS: u64 = 1;
/// The packets of this file are one sequence.
const SEQUENCE: u64 = 1;

/// One message of a protocol buffer.
#[derive(Default)]
struct Message(Vec<u8>);

impl Message {
    fn varint(&mut self, mut value: u64) {
        while value >= 0x80 {
            self.0.push(value as u8 | 0x80);
            value >>= 7;
        }
        self.0.push(value as u8);
    }
    fn number(&mut self, field: u64, value: u64) -> &mut Self {
        self.varint(field << 3);
        self.varint(value);
        self
    }
    fn double(&mut self, field: u64, value: f64) -> &mut Self {
        self.varint(field << 3 | 1);
        self.0.extend(value.to_le_bytes());
        self
    }
    fn bytes(&mut self, field: u64, value: &[u8]) -> &mut Self {
        self.varint(field << 3 | 2);
        self.varint(value.len() as u64);
        self.0.extend(value);
        self
    }
    fn message(&mut self, field: u64, fill: impl FnOnce(&mut Self)) -> &mut Self {
        let mut inner = Self::default();
        fill(&mut inner);
        self.bytes(field, &inner.0)
    }
}

struct Writer { file: Message, start: Instant, next_track: u64 }

impl Writer {
    /// `Trace.packet`, with a `TracePacket`.
    fn packet(&mut self, fill: impl FnOnce(&mut Message)) {
        self.file.message(1, |p| {
            p.number(10, SEQUENCE); // trusted_packet_sequence_id
            fill(p);
        });
    }

    /// A `TrackDescriptor`. `fill` says what kind of track it is.
    fn track(&mut self, parent: Option<u64>, name: Option<&str>, fill: impl FnOnce(&mut Message)) -> u64 {
        let track = self.next_track;
        self.next_track += 1;
        self.packet(|p| {
            p.message(60, |d| {
                d.number(1, track); // uuid
                if let Some(parent) = parent { d.number(5, parent); }
                if let Some(name) = name { d.bytes(2, name.as_bytes()); }
                fill(d);
            });
        });
        track
    }

    /// A `TrackEvent`. `kind` is its `Type`.
    fn event(&mut self, event: &Event, track: u64, kind: u64, named: bool) {
        // The clock of the trace starts with the recording. A frame can have started just before it.
        let at = event.at.saturating_duration_since(self.start).as_nanos() as u64;
        self.packet(|p| {
            p.number(8, at); // timestamp
            p.message(11, |e| {
                e.number(9, kind).number(11, track);
                if named { e.bytes(23, event.name.as_bytes()); }
                if let What::Counter(value) = event.what { e.double(44, value); }
                if let Some(detail) = &event.detail {
                    e.message(4, |a| { a.bytes(10, b"detail").bytes(6, detail.as_bytes()); }); // debug_annotations: name, string_value
                }
            });
        });
    }
}

fn events((len, piece): &(usize, Arc<Piece>)) -> impl Iterator<Item = &Event> { piece.slots[..*len].iter().filter_map(OnceLock::get) }

pub fn write(trace: &Trace, app: &str) -> Vec<u8> {
    let mut threads = BTreeMap::<u64, Vec<_>>::new();
    for piece in &trace.pieces { threads.entry(piece.1.thread.number).or_default().push(piece); }

    let mut w = Writer { file: Message::default(), start: trace.start, next_track: PROCESS };
    let pid = u64::from(process::id());
    w.track(None, None, |d| { d.message(3, |p| { p.number(1, pid).bytes(6, app.as_bytes()); }); });

    // An async section can end on a thread that comes before the one it began on.
    let begun: HashSet<u64> = trace.pieces.iter().flat_map(events).filter_map(|e| match e.what {
        What::AsyncBegin(number) => Some(number),
        _ => None,
    }).collect();
    let mut asyncs = HashMap::<u64, u64>::new();
    let mut counters = HashMap::<&str, u64>::new();
    for (number, pieces) in &threads {
        let name = &pieces[0].1.thread.name;
        // The number is ours, not the system's. The names say which thread it is.
        let track = w.track(Some(PROCESS), None, |d| { d.message(4, |t| { t.number(1, pid).number(2, *number).bytes(5, name.as_bytes()); }); });
        let mut open = 0_u32;
        for event in pieces.iter().copied().flat_map(events) {
            match event.what {
                What::Begin => {
                    open += 1;
                    w.event(event, track, 1, true);
                }
                // Its start can be among the events that had to go.
                What::End => if let Some(rest) = open.checked_sub(1) {
                    open = rest;
                    w.event(event, track, 2, false);
                },
                What::Instant => w.event(event, track, 3, true),
                What::Counter(_) => {
                    let track = *counters.entry(event.name).or_insert_with(|| w.track(Some(PROCESS), Some(event.name), |d| { d.message(8, |_| {}); }));
                    w.event(event, track, 4, false);
                }
                What::AsyncBegin(number) | What::AsyncEnd(number) => {
                    if !begun.contains(&number) { continue }
                    // Each has a track of its own, because they can overlap. Perfetto puts tracks with the same name together.
                    let track = *asyncs.entry(number).or_insert_with(|| w.track(Some(PROCESS), Some(event.name), |_| {}));
                    let begins = matches!(event.what, What::AsyncBegin(_));
                    w.event(event, track, if begins { 1 } else { 2 }, begins);
                }
            }
        }
    }
    w.file.0
}
