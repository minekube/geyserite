//! Resource key (namespaced identifier)
//!
//! No Java counterpart: MCProtocolLib reads and writes these as the `Key` of the adventure library
//! (`MinecraftTypes.readResourceLocation`), which this type stands for.

use std::fmt;
use std::hash::{Hash, Hasher};

use bytes::{Buf, BufMut};

use crate::error::{JavaProtocolError, Result};
use crate::packet::{read_string, write_string};

/// A namespaced resource key in the format "namespace:path"
///
/// Examples: "minecraft:stone", "minecraft:convertable_to_mud"
#[derive(Debug, Clone, Eq)]
pub struct ResourceKey {
    namespace: String,
    path: String,
}

impl ResourceKey {
    /// Create a new resource key
    pub fn new(namespace: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            namespace: namespace.into(),
            path: path.into(),
        }
    }

    /// Create a resource key with the "minecraft" namespace
    pub fn minecraft(path: impl Into<String>) -> Self {
        Self::new("minecraft", path)
    }

    /// Parses "namespace:path". Without a namespace ("path", ":path") it is `minecraft`, as in the
    /// `Key.key` that MCProtocolLib reads keys with.
    pub fn parse(s: &str) -> Self {
        match s.split_once(':') {
            Some(("", path)) => Self::minecraft(path),
            Some((namespace, path)) => Self::new(namespace, path),
            None => Self::minecraft(s),
        }
    }

    /// Get the namespace
    pub fn namespace(&self) -> &str {
        &self.namespace
    }

    /// Get the path
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Read a resource key from a buffer (VarInt length + UTF-8 string). As in `Key.key`, one with
    /// characters that no key has is an error, so its packet is left out and the player stays.
    pub fn read(buf: &mut impl Buf) -> Result<Self> {
        let key = Self::parse(&read_string(buf)?);
        if key.is_valid() {
            Ok(key)
        } else {
            Err(JavaProtocolError::Decoding(format!("\"{key}\" is not a valid key")))
        }
    }

    fn is_valid(&self) -> bool {
        let common = |c: char| matches!(c, 'a'..='z' | '0'..='9' | '_' | '-' | '.');
        self.namespace != ".." && self.namespace.chars().all(common) && self.path.chars().all(|c| common(c) || c == '/')
    }

    /// Write a resource key to a buffer
    pub fn write(&self, buf: &mut impl BufMut) {
        write_string(buf, &self.to_string());
    }
}

impl PartialEq for ResourceKey {
    fn eq(&self, other: &Self) -> bool {
        self.namespace == other.namespace && self.path == other.path
    }
}

impl Hash for ResourceKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.namespace.hash(state);
        self.path.hash(state);
    }
}

impl fmt::Display for ResourceKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.namespace, self.path)
    }
}

impl From<&str> for ResourceKey {
    fn from(s: &str) -> Self {
        Self::parse(s)
    }
}

impl From<String> for ResourceKey {
    fn from(s: String) -> Self {
        Self::parse(&s)
    }
}

#[cfg(test)]
mod tests {
    use bytes::BytesMut;

    use super::*;

    #[test]
    fn a_key_without_a_namespace_is_one_of_minecraft() {
        for (text, key) in [
            ("foo", "minecraft:foo"),
            (":foo", "minecraft:foo"),
            ("minecraft:foo", "minecraft:foo"),
            ("server:foo", "server:foo"),
        ] {
            assert_eq!(ResourceKey::parse(text).to_string(), key);
        }
    }

    #[test]
    fn a_key_with_other_characters_is_not_read() {
        let read = |text: &str| {
            let mut buf = BytesMut::new();
            write_string(&mut buf, text);
            ResourceKey::read(&mut buf.freeze())
        };
        for text in ["a-b_c.1:d-e_f.2/g", "foo", "", "...:foo"] {
            assert!(read(text).is_ok(), "{text}");
        }
        for text in ["Foo", "Server:foo", "a/b:foo", "a:b:c", "a b", "ü", "..:foo"] {
            assert!(read(text).is_err(), "{text}");
        }
    }
}
