//! The debug text of a packet, in which the entries of maps have one order
//!
//! Java writes a hash map in whatever order it has, and the same one can have another order in the next run. So bytes
//! that differ say nothing yet, but these texts do. The order of everything that isn't a map stays.

use std::collections::BTreeMap;

use bytes::Bytes;

use super::quote;

/// Lists that are a map or a set in Java, with the place there
const UNORDERED: [(&str, &str); 6] = [
    // The values of a map, and we have `help` before them on purpose, see `add_help_first`
    ("AvailableCommandsPacket", "commands"),
    // The file with these blocks is a compound, and ours reads it in the order of their names
    ("StartGamePacket", "block_properties"),
    // The values of `ItemMappings.itemDefinitions`
    ("ItemComponentPacket", "items"),
    // `SetHudPacket.elements` is a set
    ("SetHudPacket", "elements"),
    // `InventoryTranslator.makeContainerEntries` has a map of the containers and a set of the slots
    ("ItemStackResponsePacket", "containers"),
    ("ItemStackResponsePacket", "items"),
];

/// Where the block entities of a chunk begin, which are at its end
fn block_entities(chunk: &[u8]) -> usize {
    // A compound without a name, and the type and name of its first entry
    let starts = |rest: &[u8]| match rest {
        [10, 0, 3, 1, b'x'..=b'z', ..] => true,
        [10, 0, 1..=10, length @ 2..=30, name @ ..] => name.iter().take(*length as usize).all(u8::is_ascii_alphabetic),
        _ => false,
    };
    (0..chunk.len()).find(|&at| starts(&chunk[at..])).unwrap_or(chunk.len())
}

/// The bytes of a chunk before its block entities, and each of these in the order of their texts
pub fn chunk(packet: &[u8]) -> (&[u8], Option<Vec<String>>) {
    let (blocks, mut rest) = packet.split_at(block_entities(packet));
    let mut entities = Vec::new();
    // The packet has one more value after them
    while rest.len() > 1 {
        let mut reader = Nbt { rest, is_network: true };
        let Some(entity) = reader.root() else { return (blocks, None) };
        entities.push(entity);
        rest = reader.rest;
    }
    entities.push(format!("{rest:?}"));
    entities.sort();
    (blocks, Some(entities))
}

/// Reads NBT and writes it as `Oracle.nbt` does, with sorted compounds and the types of empty lists
struct Nbt<'a> {
    rest: &'a [u8],
    /// Whether numbers have a variable length
    is_network: bool,
}

impl<'a> Nbt<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.rest.split_at_checked(length)?;
        self.rest = rest;
        Some(taken)
    }

    fn number<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn unsigned(&mut self) -> Option<u64> {
        let mut number = 0;
        for shift in (0..64).step_by(7) {
            let [byte] = self.number()?;
            number |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(number);
            }
        }
        None
    }

    fn signed(&mut self) -> Option<i64> {
        self.unsigned().map(|number| (number >> 1) as i64 ^ -((number & 1) as i64))
    }

    fn int(&mut self) -> Option<i64> {
        if self.is_network {
            self.signed()
        } else {
            self.number().map(|it| i32::from_le_bytes(it).into())
        }
    }

    fn long(&mut self) -> Option<i64> {
        if self.is_network {
            self.signed()
        } else {
            self.number().map(i64::from_le_bytes)
        }
    }

    fn length(&mut self) -> Option<usize> {
        // Each entry has at least one byte
        self.int()?.try_into().ok().filter(|length| *length <= self.rest.len())
    }

    fn text(&mut self) -> Option<String> {
        let length =
            if self.is_network { self.unsigned()? as usize } else { u16::from_le_bytes(self.number()?).into() };
        Some(String::from_utf8_lossy(self.take(length)?).into_owned())
    }

    /// The first compound, which has an empty name
    fn root(&mut self) -> Option<String> {
        let [kind] = self.number()?;
        (kind == 10 && self.text()?.is_empty()).then(|| self.tag(10))?
    }

    fn tag(&mut self, kind: u8) -> Option<String> {
        let mut list = |kind: &str, next: fn(&mut Self) -> Option<i64>| {
            let numbers: Option<Vec<_>> = (0..self.length()?).map(|_| next(self)).collect();
            Some(format!("{kind}{:?}", numbers?).replace(' ', ""))
        };
        Some(match kind {
            1 => format!("{}b", i8::from_le_bytes(self.number()?)),
            2 => format!("{}s", i16::from_le_bytes(self.number()?)),
            3 => format!("{}i", self.int()?),
            4 => format!("{}l", self.long()?),
            5 => format!("{:x}f", u32::from_le_bytes(self.number()?)),
            6 => format!("{:x}d", u64::from_le_bytes(self.number()?)),
            7 => list("B", |it| it.number().map(|it| i8::from_le_bytes(it).into()))?,
            8 => quote(&self.text()?),
            9 => {
                let [kind] = self.number()?;
                match self.length()? {
                    0 => format!("[]{kind}"),
                    length => {
                        let entries: Option<Vec<_>> = (0..length).map(|_| self.tag(kind)).collect();
                        format!("[{}]", entries?.join(","))
                    }
                }
            }
            10 => {
                let mut entries = BTreeMap::new();
                loop {
                    let [kind] = self.number()?;
                    if kind == 0 {
                        break;
                    }
                    let name = self.text()?;
                    let mut tag = self.tag(kind)?;
                    // The same item has another one after each start of Java
                    if name == "GeyserHash" {
                        tag = "hash".to_string();
                    }
                    entries.insert(name, tag);
                }
                let entries: Vec<_> = entries.iter().map(|(name, tag)| format!("{}:{tag}", quote(name))).collect();
                format!("{{{}}}", entries.join(","))
            }
            11 => list("I", Self::int)?,
            12 => list("L", Self::long)?,
            _ => return None,
        })
    }
}

/// The text of bytes that are NBT: in the format of the network, or in that of the items
pub fn nbt(bytes: &[u8]) -> Option<String> {
    [true, false].into_iter().find_map(|is_network| {
        let mut reader = Nbt { rest: bytes, is_network };
        reader.root().filter(|_| reader.rest.is_empty())
    })
}

/// Reads a debug text and writes it again
struct Text<'a> {
    rest: &'a str,
    packet: &'a str,
}

pub fn canonical(text: &str) -> String {
    let packet = text.split(' ').next().unwrap();
    let mut reader = Text { rest: text, packet };
    let canonical = reader.value("");
    assert!(reader.rest.is_empty(), "{text}: what is {}", reader.rest);
    canonical
}

impl<'a> Text<'a> {
    fn skip(&mut self, start: &str) -> bool {
        self.rest.strip_prefix(start).inspect(|rest| self.rest = rest).is_some()
    }

    fn take(&mut self, length: usize) -> &'a str {
        let (taken, rest) = self.rest.split_at(length);
        self.rest = rest;
        taken
    }

    fn quoted(&mut self) -> &'a str {
        let mut is_escaped = false;
        let end = self.rest[1..].find(|character| {
            let ends = character == '"' && !is_escaped;
            is_escaped = character == '\\' && !is_escaped;
            ends
        });
        self.take(end.unwrap() + 2)
    }

    /// The value of a field with this name
    fn value(&mut self, field: &str) -> String {
        if self.rest.starts_with('"') {
            let text = self.quoted();
            let is_form = ["ModalFormRequestPacket", "ServerSettingsResponsePacket"].contains(&self.packet)
                && field == "form_data";
            return if is_form { json(text) } else { text.to_string() };
        }
        if self.rest.starts_with("b\"") {
            self.take(1);
            let bytes = self.quoted();
            return nbt(&unescape(&bytes[1..bytes.len() - 1])).unwrap_or_else(|| format!("b{bytes}"));
        }
        let name = self.take(self.rest.find([' ', ',', ':', '(', ')', '[', ']', '{', '}']).unwrap_or(self.rest.len()));
        let has_space = self.rest.starts_with(" {") && self.skip(" ");
        let (open, close) = match self.rest.chars().next() {
            Some('{') => ('{', '}'),
            Some('[') => ('[', ']'),
            Some('(') => ('(', ')'),
            _ => return name.to_string(),
        };
        self.take(1);
        let mut entries = Vec::new();
        loop {
            self.skip(" ");
            if self.skip(&close.to_string()) {
                break;
            }
            let first = self.value("");
            entries.push(if self.skip(": ") { format!("{first}: {}", self.value(&first)) } else { first });
            self.skip(",");
        }
        if open == '[' && entries.first().is_some_and(|first| first == "10") {
            let bytes: Option<Vec<u8>> = entries.iter().map(|entry| entry.parse().ok()).collect();
            if let Some(nbt) = bytes.and_then(|bytes| nbt(&bytes)) {
                return nbt;
            }
        }
        // A map has no name, but a struct has one
        if open == '{' && name.is_empty() || open == '[' && UNORDERED.contains(&(self.packet, field)) {
            entries.sort();
        }
        format!("{name}{}{open}{}{close}", if has_space { " " } else { "" }, entries.join(", "))
    }
}

/// The text in this debug text is JSON, in which objects have no order. If it isn't any, that is a difference to show.
fn json(text: &str) -> String {
    let json = String::from_utf8(unescape(&text[1..text.len() - 1]).into()).unwrap();
    let Ok(mut json) = serde_json::from_str::<serde_json::Value>(&json) else { return format!("not JSON: {text}") };
    json.sort_all_objects();
    json.to_string()
}

/// The bytes of the debug text of [`Bytes`]
fn unescape(text: &str) -> Bytes {
    let mut bytes = Vec::new();
    let mut characters = text.bytes();
    while let Some(byte) = characters.next() {
        bytes.push(if byte != b'\\' {
            byte
        } else {
            match characters.next().unwrap() {
                b'n' => b'\n',
                b'r' => b'\r',
                b't' => b'\t',
                b'0' => 0,
                b'x' => {
                    let digits = [characters.next().unwrap(), characters.next().unwrap()];
                    u8::from_str_radix(std::str::from_utf8(&digits).unwrap(), 16).unwrap()
                }
                // The debug text of a string has these for characters that nobody would see
                b'u' => {
                    let digits: Vec<_> = characters.by_ref().take_while(|digit| *digit != b'}').skip(1).collect();
                    let character = u32::from_str_radix(std::str::from_utf8(&digits).unwrap(), 16).unwrap();
                    bytes.extend(char::from_u32(character).unwrap().encode_utf8(&mut [0; 4]).bytes());
                    continue;
                }
                quoted => quoted,
            }
        });
    }
    bytes.into()
}

#[test]
fn only_maps_have_no_order() {
    let item = |nbt: &[u8]| {
        canonical(&format!("Packet {{ items: [Item {{ nbt: {nbt:?}, name: \"a }} b\" }}], uuid: Some(1-2) }}"))
    };
    // {a: 1b, b: 2b} in both formats, and the same with the values swapped
    let ab = item(&[10, 0, 1, 1, b'a', 1, 1, 1, b'b', 2, 0]);
    assert_eq!(ab, item(&[10, 0, 1, 1, b'b', 2, 1, 1, b'a', 1, 0]));
    assert_eq!(ab, item(&[10, 0, 0, 1, 1, 0, b'b', 2, 1, 1, 0, b'a', 1, 0]));
    assert_ne!(ab, item(&[10, 0, 1, 1, b'a', 2, 1, 1, b'b', 1, 0]));
    // An empty list of strings, and one of ints
    assert_ne!(item(&[10, 0, 9, 1, b'a', 8, 0, 0]), item(&[10, 0, 9, 1, b'a', 3, 0, 0]));

    assert_eq!(canonical("Packet { map: {2: B(1, 2), 1: A} }"), canonical("Packet { map: {1: A, 2: B(1, 2)} }"));
    assert_ne!(canonical("Packet { list: [2, 1] }"), canonical("Packet { list: [1, 2] }"));
    assert_ne!(canonical("SetHudPacket { other: [2, 1] }"), canonical("SetHudPacket { other: [1, 2] }"));
    assert_eq!(canonical("SetHudPacket { elements: [B, A] }"), canonical("SetHudPacket { elements: [A, B] }"));
    let form = |json: &str| canonical(&format!("ModalFormRequestPacket {{ form_data: {json:?} }}"));
    assert_eq!(form(r#"{"b": "\u003da\u200b", "a": [1, 2]}"#), form("{\"a\": [1, 2], \"b\": \"=a\u{200b}\"}"));
    assert_ne!(form(r#"{"a": [1, 2]}"#), form(r#"{"a": [2, 1]}"#));
}
