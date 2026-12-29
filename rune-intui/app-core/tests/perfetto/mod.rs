//! Reads Perfetto's format back, without the code that writes it.
use std::collections::HashMap;

#[derive(Clone, Debug)]
enum Field { Number(u64), Double(f64), Bytes(Vec<u8>) }

fn varint(bytes: &mut &[u8]) -> u64 {
    let (mut value, mut shift) = (0, 0);
    loop {
        let byte = bytes[0];
        *bytes = &bytes[1..];
        value |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 { return value }
        shift += 7;
    }
}

fn fields(mut bytes: &[u8]) -> Vec<(u64, Field)> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let key = varint(&mut bytes);
        out.push((key >> 3, match key & 7 {
            0 => Field::Number(varint(&mut bytes)),
            1 => {
                let (value, rest) = bytes.split_at(8);
                bytes = rest;
                Field::Double(f64::from_le_bytes(value.try_into().unwrap()))
            }
            2 => {
                let len = varint(&mut bytes) as usize;
                let (value, rest) = bytes.split_at(len);
                bytes = rest;
                Field::Bytes(value.to_vec())
            }
            other => panic!("wire type {other}"),
        }));
    }
    out
}

fn number(message: &[(u64, Field)], field: u64) -> Option<u64> { message.iter().find_map(|(f, v)| match v { Field::Number(n) if *f == field => Some(*n), _ => None }) }
fn double(message: &[(u64, Field)], field: u64) -> Option<f64> { message.iter().find_map(|(f, v)| match v { Field::Double(n) if *f == field => Some(*n), _ => None }) }
fn bytes(message: &[(u64, Field)], field: u64) -> Option<Vec<u8>> { message.iter().find_map(|(f, v)| match v { Field::Bytes(b) if *f == field => Some(b.clone()), _ => None }) }
fn string(message: &[(u64, Field)], field: u64) -> Option<String> { bytes(message, field).map(|b| String::from_utf8(b).unwrap()) }

#[derive(Debug, Default)]
pub struct Read { pub process: String, pub tracks: HashMap<u64, String>, pub events: Vec<Event> }

#[derive(Clone, Debug)]
pub struct Event { pub at: u64, pub kind: u64, pub track: u64, pub name: Option<String>, pub value: Option<f64>, pub detail: Option<String> }

pub fn read(file: &[u8]) -> Read {
    let mut read = Read::default();
    for (field, packet) in fields(file) {
        let Field::Bytes(packet) = packet else { panic!("a packet") };
        assert_eq!(field, 1);
        let packet = fields(&packet);
        assert_eq!(number(&packet, 10), Some(1), "each packet says its sequence");
        if let Some(track) = bytes(&packet, 60).map(|b| fields(&b)) {
            let uuid = number(&track, 1).unwrap();
            let process = bytes(&track, 3).map(|b| fields(&b));
            if let Some(process) = &process { read.process = string(process, 6).unwrap(); }
            let thread = bytes(&track, 4).and_then(|b| string(&fields(&b), 5));
            let name = thread.or_else(|| string(&track, 2)).unwrap_or_default();
            assert_eq!(number(&track, 5), process.is_none().then_some(1), "all tracks belong to the process");
            assert!(read.tracks.insert(uuid, name).is_none(), "track {uuid} comes once");
        } else {
            let event = fields(&bytes(&packet, 11).unwrap());
            let track = number(&event, 11).unwrap();
            assert!(read.tracks.contains_key(&track), "the track comes before its events");
            let detail = bytes(&event, 4).map(|b| fields(&b)).map(|a| {
                assert_eq!(string(&a, 10).as_deref(), Some("detail"));
                string(&a, 6).unwrap()
            });
            read.events.push(Event { at: number(&packet, 8).unwrap(), kind: number(&event, 9).unwrap(), track, name: string(&event, 23), value: double(&event, 44), detail });
        }
    }
    read
}

impl Read {
    /// The events of the tracks with this name, such as `+Load`, `-`, `!Click` and `=3`.
    pub fn on(&self, name: &str) -> Vec<String> {
        self.events.iter().filter(|e| self.tracks[&e.track] == name).map(|e| {
            let name = e.name.clone().unwrap_or_default();
            let detail = e.detail.as_ref().map_or(String::new(), |d| format!("({d})"));
            match e.kind { 1 => format!("+{name}{detail}"), 2 => "-".into(), 3 => format!("!{name}{detail}"), 4 => format!("={}", e.value.unwrap()), other => panic!("kind {other}") }
        }).collect()
    }
}
