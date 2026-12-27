//! A text component in JSON that borrows its texts from the message
//!
//! No Java counterpart: Java has the components of Adventure. A `serde_json::Value` copies every text and
//! every key, which was most of the work for a changed line of the sidebar.

use std::borrow::Cow;
use std::fmt;

use geyserite_protocol_java::data::component_from_json;
use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Number, Value};

#[derive(Debug, PartialEq)]
pub(crate) enum Node<'a> {
    Null,
    Bool(bool),
    Number(Number),
    String(Cow<'a, str>),
    Array(Vec<Node<'a>>),
    Object(Fields<'a>),
}

/// The fields of a component, which has only a few
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Fields<'a>(Vec<(Cow<'a, str>, Node<'a>)>);

impl<'a> Fields<'a> {
    /// Of a key that is there twice only the last one counts, as in `serde_json`
    pub fn get(&self, key: &str) -> Option<&Node<'a>> {
        self.0.iter().rev().find(|(other, _)| other == key).map(|(_, value)| value)
    }

    pub fn insert(&mut self, key: &'a str, value: Node<'a>) {
        self.0.push((key.into(), value));
    }
}

impl<'a> Node<'a> {
    /// A text that isn't JSON is the text of the component, see `text::parse_component`
    pub fn parse(message: &'a str) -> Self {
        let is_json = message.starts_with(['{', '[', '"']);
        let parsed = if is_json { component_from_json(message) } else { None };
        parsed.unwrap_or(Node::String(message.into()))
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Node::String(text) => Some(text),
            _ => None,
        }
    }

    /// The value of a field, if it has any
    pub fn get(&self, key: &str) -> Option<&Node<'a>> {
        match self {
            Node::Object(fields) => fields.get(key),
            _ => None,
        }
    }
}

impl<'a> From<&'a Value> for Node<'a> {
    fn from(value: &'a Value) -> Self {
        match value {
            Value::Null => Node::Null,
            Value::Bool(value) => Node::Bool(*value),
            Value::Number(value) => Node::Number(value.clone()),
            Value::String(value) => Node::String(value.into()),
            Value::Array(values) => Node::Array(values.iter().map(Node::from).collect()),
            Value::Object(fields) => {
                Node::Object(Fields(fields.iter().map(|(key, value)| (key.into(), value.into())).collect()))
            }
        }
    }
}

/// Borrows a text if it has no escapes
struct Text<'a>(Cow<'a, str>);

impl<'de> Deserialize<'de> for Text<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Node::deserialize(deserializer)? {
            Node::String(text) => Ok(Text(text)),
            _ => Err(D::Error::custom("not a text")),
        }
    }
}

impl<'de> Deserialize<'de> for Node<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(NodeVisitor)
    }
}

struct NodeVisitor;

impl<'de> Visitor<'de> for NodeVisitor {
    type Value = Node<'de>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a text component")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Node<'de>, E> {
        Ok(Node::Bool(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Node<'de>, E> {
        Ok(Node::Number(value.into()))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Node<'de>, E> {
        Ok(Node::Number(value.into()))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Node<'de>, E> {
        Ok(Number::from_f64(value).map_or(Node::Null, Node::Number))
    }

    fn visit_str<E>(self, value: &str) -> Result<Node<'de>, E> {
        Ok(Node::String(value.to_owned().into()))
    }

    fn visit_borrowed_str<E>(self, value: &'de str) -> Result<Node<'de>, E> {
        Ok(Node::String(value.into()))
    }

    fn visit_string<E>(self, value: String) -> Result<Node<'de>, E> {
        Ok(Node::String(value.into()))
    }

    fn visit_unit<E>(self) -> Result<Node<'de>, E> {
        Ok(Node::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut values: A) -> Result<Node<'de>, A::Error> {
        let mut nodes = Vec::new();
        while let Some(value) = values.next_element()? {
            nodes.push(value);
        }
        Ok(Node::Array(nodes))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<Node<'de>, A::Error> {
        let mut nodes = Vec::new();
        while let Some((Text(key), value)) = fields.next_entry()? {
            nodes.push((key, value));
        }
        Ok(Node::Object(Fields(nodes)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The other direction, as the order of the fields doesn't matter
    fn to_value(node: Node) -> Value {
        match node {
            Node::Null => Value::Null,
            Node::Bool(value) => value.into(),
            Node::Number(value) => value.into(),
            Node::String(value) => value.into(),
            Node::Array(values) => values.into_iter().map(to_value).collect(),
            Node::Object(Fields(fields)) => {
                Value::Object(fields.into_iter().map(|(key, value)| (key.into(), to_value(value))).collect())
            }
        }
    }

    #[test]
    fn it_reads_what_a_value_reads() {
        for message in [
            r#"{"text":"a","color":"red","extra":["b",{"text":"c","bold":1,"italic":false}]}"#,
            r#"{"text":"\u00a7a \"quoted\" \n","a\tkey":-1.5e3,"b":[null,true,18446744073709551615,-3]}"#,
            r#""just a text""#,
            r#"[["a"],{},[]]"#,
            // Not JSON, or not only
            "{broken",
            "[1,]",
            r#"{"text":"a"} b"#,
            r#"{"text":1e999}"#,
            "plain",
            "",
            "12",
            "true",
        ] {
            let value = crate::translator::text::parse_component(message);
            assert_eq!(to_value(Node::parse(message)), value, "{message}");
            assert_eq!(to_value(Node::from(&value)), value);
        }
        let nested = |depth: usize| "[".repeat(depth) + &"]".repeat(depth);
        for depth in [100, 127, 128, 129, 10_000] {
            let value = crate::translator::text::parse_component(&nested(depth));
            assert_eq!(to_value(Node::parse(&nested(depth))), value, "{depth}");
        }
    }

    #[test]
    fn the_last_of_equal_keys_counts() {
        let message = r#"{"text":"a","bold":true,"text":"b"}"#;
        let value: Value = serde_json::from_str(message).unwrap();
        assert_eq!(Node::parse(message).get("text"), Node::from(&value).get("text"));
        assert_eq!(Node::parse(message).get("text").and_then(Node::as_str), Some("b"));
        assert_eq!(Node::parse(message).get("extra"), None);
    }

    #[test]
    fn texts_are_only_copied_for_escapes() {
        let is_borrowed = |message| matches!(Node::parse(message), Node::String(Cow::Borrowed(_)));
        assert!(is_borrowed(r#""§aCoins""#) && is_borrowed("Coins"));
        assert!(!is_borrowed(r#""a\"b""#));
    }
}
