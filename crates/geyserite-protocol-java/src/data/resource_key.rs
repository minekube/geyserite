//! Resource key (namespaced identifier)
//!
//! No Java counterpart: MCProtocolLib packets read/write namespaced identifiers
//! as plain `String`s inline (VarInt length + UTF-8, "namespace:path" format, default namespace
//! "minecraft") rather than through a dedicated wrapper type - see e.g. how
//! `org/geysermc/mcprotocollib/protocol/data/game/RegistryEntry.java` handles registry keys.
//! This type exists on the Rust side purely to give that string convention a typed, reusable
//! home instead of repeating the parse/format logic at every call site.

use std::fmt;
use std::hash::{Hash, Hasher};

use bytes::{Buf, BufMut};

use crate::error::Result;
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

    /// Parse a resource key from a string like "namespace:path" or just "path" (uses minecraft namespace)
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

    /// Read a resource key from a buffer (VarInt length + UTF-8 string)
    pub fn read(buf: &mut impl Buf) -> Result<Self> {
        let s = read_string(buf)?;
        Ok(Self::parse(&s))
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
