use std::fmt::{Debug, Write};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Cursor;
use std::iter::Peekable;
use std::str::Lines;

use nbtx::Value;

use crate::client::read_nbt;

/// The longest bytes that are written out in a report
const SHORT_BYTES: usize = 32;

/// The fields of a packet
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Tree {
    Leaf(String),
    List(Vec<Tree>),
    /// The type, which maps do not have, and the fields
    Map(String, Vec<(String, Tree)>),
}

impl Default for Tree {
    fn default() -> Self {
        Self::List(Vec::new())
    }
}

impl Tree {
    /// Reads the fields out of the debug output, which every packet has. NBT in bytes becomes readable.
    pub fn of(value: &dyn Debug) -> Self {
        let text = format!("{value:#?}");
        let mut lines = text.lines().peekable();
        let first = lines.next().unwrap_or_default();
        Self::parse(first, &mut lines)
    }

    pub fn leaf(value: impl ToString) -> Self {
        Self::Leaf(value.to_string())
    }

    fn parse(first: &str, lines: &mut Peekable<Lines>) -> Self {
        let first = first.trim().trim_end_matches(',');
        if first.starts_with('"') {
            return Self::leaf(first);
        }
        if let Some(text) = first.strip_prefix("b\"").and_then(|it| it.strip_suffix('"')) {
            let bytes = escaped_bytes(text);
            let list = || Self::List(bytes.iter().map(Self::leaf).collect());
            return if bytes.len() > 2 { Self::bytes(&bytes).unwrap_or_else(list) } else { list() };
        }
        match first {
            "[]" => return Self::List(Vec::new()),
            "{}" => return Self::Map(String::new(), Vec::new()),
            _ => {}
        }
        if first == "[" {
            return Self::list(Self::until("]", lines, Self::parse));
        }
        if let Some(name) = first.strip_suffix('(') {
            let mut values = Self::until(")", lines, Self::parse);
            if values.len() == 1 && name == "Some" {
                return values.remove(0);
            }
            return Self::Map(name.to_owned(), (0..).map(|index: usize| index.to_string()).zip(values).collect());
        }
        if let Some(name) = first.strip_suffix('{') {
            let name = name.trim().to_owned();
            let mut fields = Self::until("}", lines, |line, lines| {
                let (key, value) = split_key(line.trim());
                match value {
                    Some(value) => (key.to_owned(), Self::parse(value, lines)),
                    None => (key.trim_end_matches(',').to_owned(), Self::parse("()", lines)),
                }
            });
            if name.is_empty() {
                // The order of a hash map means nothing
                fields.sort_by(|a, b| a.0.cmp(&b.0));
            }
            return Self::Map(name, fields);
        }
        Self::leaf(first)
    }

    fn until<T>(
        end: &str,
        lines: &mut Peekable<Lines>,
        mut read: impl FnMut(&str, &mut Peekable<Lines>) -> T,
    ) -> Vec<T> {
        let mut values = Vec::new();
        while let Some(line) = lines.next() {
            if line.trim().trim_end_matches(',') == end {
                break;
            }
            values.push(read(line, lines));
        }
        values
    }

    fn list(values: Vec<Self>) -> Self {
        let byte = |value: &Self| match value {
            Self::Leaf(value) => value.parse::<u8>().ok(),
            _ => None,
        };
        let bytes: Option<Vec<u8>> = values.iter().map(byte).collect();
        match bytes {
            Some(bytes) if bytes.len() > 2 => Self::bytes(&bytes).unwrap_or(Self::List(values)),
            _ => Self::List(values),
        }
    }

    fn bytes(bytes: &[u8]) -> Option<Self> {
        const COMPOUND: u8 = 10;
        if bytes[0] == COMPOUND {
            if let Ok(nbt) = read_nbt(bytes) {
                return Some(Self::nbt_map(nbt.iter()));
            }
            let mut reader = Cursor::new(bytes);
            let nbt = nbtx::from_le_bytes::<std::collections::HashMap<String, Value>, _>(&mut reader);
            if let (Ok(nbt), true) = (nbt, reader.position() == bytes.len() as u64) {
                return Some(Self::nbt_map(nbt.iter()));
            }
        }
        (bytes.len() > SHORT_BYTES).then(|| Self::Leaf(format!("{} bytes #{:08x}", bytes.len(), hash(&bytes) as u32)))
    }

    pub fn nbt(value: &Value) -> Self {
        match value {
            Value::Compound(map) => Self::nbt_map(map.iter()),
            Value::List(values) => Self::List(values.iter().map(Self::nbt).collect()),
            // The type is a part of the value, a client does not find a short where it expects an int
            other => {
                let text = format!("{other:?}");
                let (kind, value) = text.split_once('(').unwrap_or((&text, ")"));
                let value = value.trim_end_matches(')');
                Self::Leaf(if kind == "String" { value.to_owned() } else { format!("{value} {}", kind.to_lowercase()) })
            }
        }
    }

    /// The order of the fields in a JSON object does not count.
    pub fn json(value: &serde_json::Value) -> Self {
        match value {
            serde_json::Value::Object(fields) => {
                let mut fields: Vec<_> = fields.iter().map(|(name, value)| (name.clone(), Self::json(value))).collect();
                fields.sort_by(|a, b| a.0.cmp(&b.0));
                Self::Map(String::new(), fields)
            }
            serde_json::Value::Array(values) => Self::List(values.iter().map(Self::json).collect()),
            value => Self::leaf(value),
        }
    }

    fn nbt_map<'a>(entries: impl Iterator<Item = (&'a String, &'a Value)>) -> Self {
        // Items that differ in something Bedrock can not show have different ones. It does not matter which.
        let is_hash = |key: &str| key == "GeyserHash";
        let of = |key: &str, value| if is_hash(key) { Self::Leaf("a hash".to_owned()) } else { Self::nbt(value) };
        let mut fields: Vec<_> = entries.map(|(key, value)| (key.clone(), of(key, value))).collect();
        fields.sort_by(|a, b| a.0.cmp(&b.0));
        Self::Map("NBT".to_owned(), fields)
    }

    pub fn get(&self, field: &str) -> Option<&Self> {
        match self {
            Self::Map(_, fields) => fields.iter().find(|(name, _)| name == field).map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, field: &str) -> Option<&mut Self> {
        match self {
            Self::Map(_, fields) => fields.iter_mut().find(|(name, _)| name == field).map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn as_leaf(&self) -> Option<&str> {
        match self {
            Self::Leaf(value) => Some(value),
            _ => None,
        }
    }

    pub fn hash(&self) -> u64 {
        hash(self)
    }

    fn is_nothing(&self) -> bool {
        match self {
            Self::Leaf(value) => matches!(&**value, "0" | "0.0" | "false" | "None" | "\"\""),
            Self::List(values) => values.is_empty(),
            Self::Map(name, fields) => {
                name != "NBT" && !fields.is_empty() && fields.iter().all(|(_, value)| value.is_nothing())
            }
        }
    }

    fn write(&self, text: &mut String) {
        let separated = |text: &mut String, first: &mut bool| {
            if !std::mem::take(first) {
                text.push_str(", ");
            }
        };
        let mut first = true;
        match self {
            Self::Leaf(value) => text.push_str(value),
            Self::List(values) => {
                text.push('[');
                for value in values {
                    separated(text, &mut first);
                    value.write(text);
                }
                text.push(']');
            }
            Self::Map(name, fields) => {
                let _ = write!(text, "{name}{{");
                for (name, value) in fields.iter().filter(|(_, value)| !value.is_nothing()) {
                    separated(text, &mut first);
                    let _ = write!(text, "{name}: ");
                    value.write(text);
                }
                text.push('}');
            }
        }
    }
}

/// On one line, without what is zero or empty
impl std::fmt::Display for Tree {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut text = String::new();
        self.write(&mut text);
        formatter.write_str(&text)
    }
}

/// What `Bytes` shows as text
fn escaped_bytes(text: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        if byte != b'\\' {
            bytes.push(byte);
            continue;
        }
        bytes.push(match rest.next() {
            Some(b'n') => b'\n',
            Some(b'r') => b'\r',
            Some(b't') => b'\t',
            Some(b'0') => 0,
            Some(b'x') => {
                let digits: String = rest.by_ref().take(2).map(char::from).collect();
                u8::from_str_radix(&digits, 16).expect("two digits follow")
            }
            other => other.expect("something follows"),
        });
    }
    bytes
}

/// The name of a field and what follows it. A key of a map can be a text with a colon in it.
fn split_key(line: &str) -> (&str, Option<&str>) {
    let mut quoted = false;
    let mut escaped = false;
    for (index, character) in line.char_indices() {
        match character {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            ':' if !quoted && line[index..].starts_with(": ") => return (&line[..index], Some(&line[index + 2..])),
            _ => {}
        }
    }
    (line, None)
}

fn hash(value: &(impl Hash + ?Sized)) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[derive(Debug)]
    #[expect(dead_code, reason = "only the text of it counts")]
    struct Packet {
        name: String,
        count: Option<i32>,
        nothing: Option<i32>,
        kind: Kind,
        nbt: Vec<u8>,
        data: Vec<u8>,
        few: Vec<u8>,
        words: HashMap<String, (i32, f32)>,
    }

    #[derive(Debug)]
    #[expect(dead_code, reason = "only the text of it counts")]
    enum Kind {
        Named { id: u32 },
        Pair(u32, u32),
    }

    fn packet(kind: Kind) -> Packet {
        Packet {
            name: "a: {\n\"b\" [".to_owned(),
            count: Some(3),
            nothing: None,
            kind,
            // {a: 2b} with the lengths of the network
            nbt: vec![10, 0, 1, 1, b'a', 2, 0],
            data: vec![7; 100],
            few: vec![1, 2],
            words: HashMap::from([("x: 1".to_owned(), (1, 2.5)), ("b".to_owned(), (0, 0.0))]),
        }
    }

    #[test]
    fn reads_every_kind_of_field() {
        let tree = Tree::of(&packet(Kind::Named { id: 7 }));
        assert_eq!(tree.get("name"), Some(&Tree::leaf(r#""a: {\n\"b\" [""#)));
        assert_eq!(tree.get("count"), Some(&Tree::leaf(3)));
        assert_eq!(tree.get("nothing"), Some(&Tree::leaf("None")));
        assert_eq!(tree.get("kind").and_then(|it| it.get("id")), Some(&Tree::leaf(7)));
        assert_eq!(tree.get("nbt").and_then(|it| it.get("a")), Some(&Tree::leaf("2 byte")));
        assert!(tree.get("data").and_then(Tree::as_leaf).unwrap().starts_with("100 bytes #"));
        assert_eq!(tree.get("few"), Some(&Tree::List(vec![Tree::leaf(1), Tree::leaf(2)])));
        let Some(Tree::Map(_, words)) = tree.get("words") else { panic!("the words are a map") };
        assert_eq!(words.iter().map(|(key, _)| &**key).collect::<Vec<_>>(), [r#""b""#, r#""x: 1""#]);
        assert_eq!(words[1].1.to_string(), "{0: 1, 1: 2.5}");
    }

    #[test]
    fn shared_bytes_are_read_as_well() {
        let all: Vec<u8> = (0..=u8::MAX).collect();
        let shown = format!("{:?}", bytes::Bytes::from(all.clone()));
        assert_eq!(escaped_bytes(&shown[2..shown.len() - 1]), all);
        let nbt = bytes::Bytes::from_static(&[10, 0, 1, 1, b'a', 2, 0]);
        assert_eq!(Tree::of(&nbt).get("a"), Some(&Tree::leaf("2 byte")));
        assert_eq!(Tree::of(&bytes::Bytes::from_static(&[1, 2])), Tree::List(vec![Tree::leaf(1), Tree::leaf(2)]));
    }

    #[test]
    fn a_line_only_has_what_is_set() {
        let text = Tree::of(&packet(Kind::Pair(0, 4))).to_string();
        assert!(text.contains("kind: Pair{1: 4}, nbt: NBT{a: 2 byte}"), "{text}");
        assert!(!text.contains("nothing"), "{text}");
    }
}
