//! Minecraft identifier (namespaced key)
//!
//! Ported from: org/geysermc/geyser/api/util/Identifier.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/util/Identifier.java
//!
//! An identifying object for representing unique objects in Minecraft.

use std::fmt;
use std::str::FromStr;

/// The default namespace (minecraft)
pub const DEFAULT_NAMESPACE: &str = "minecraft";

/// A Minecraft identifier consisting of a namespace and path
///
/// Examples:
/// - `minecraft:stone`
/// - `geysermc:custom_item`
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Identifier {
    namespace: String,
    path: String,
}

impl Identifier {
    /// Create a new identifier with explicit namespace and path
    pub fn new(namespace: impl Into<String>, path: impl Into<String>) -> Result<Self, IdentifierError> {
        let namespace = namespace.into();
        let path = path.into();
        
        if namespace.is_empty() {
            return Err(IdentifierError::EmptyNamespace);
        }
        if path.is_empty() {
            return Err(IdentifierError::EmptyPath);
        }
        if path.contains(':') {
            return Err(IdentifierError::ColonInPath);
        }
        // The rules of `net.kyori.adventure.key.Key`
        let is_valid = |c: char| matches!(c, 'a'..='z' | '0'..='9' | '_' | '-' | '.');
        if !namespace.chars().all(is_valid) || !path.chars().all(|c| is_valid(c) || c == '/') {
            return Err(IdentifierError::InvalidCharacter);
        }

        Ok(Self { namespace, path })
    }

    /// Create an identifier for something of an extension. Its id is taken as it is, as extensions
    /// may have ids that are no valid namespace.
    ///
    /// Ported from: org/geysermc/geyser/impl/ExtensionIdentifierImpl.java
    pub fn of_extension(extension_id: impl Into<String>, path: impl Into<String>) -> Self {
        Self { namespace: extension_id.into(), path: path.into() }
    }

    /// Create a new identifier with the default minecraft namespace
    pub fn minecraft(path: impl Into<String>) -> Result<Self, IdentifierError> {
        Self::new(DEFAULT_NAMESPACE, path)
    }

    /// Parse an identifier from a string
    ///
    /// Accepts formats:
    /// - `namespace:path`
    /// - `path` (assumes minecraft namespace)
    pub fn parse(s: &str) -> Result<Self, IdentifierError> {
        let parts: Vec<&str> = s.split(':').collect();
        match parts.len() {
            1 => Self::new(DEFAULT_NAMESPACE, parts[0]),
            2 => Self::new(parts[0], parts[1]),
            _ => Err(IdentifierError::ColonInPath),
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

    /// Check if this identifier is in the vanilla minecraft namespace
    pub fn is_vanilla(&self) -> bool {
        self.namespace == DEFAULT_NAMESPACE
    }

    /// Convert to a string in the format `namespace:path`
    pub fn as_string(&self) -> String {
        format!("{}:{}", self.namespace, self.path)
    }
}

impl fmt::Display for Identifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.namespace, self.path)
    }
}

impl FromStr for Identifier {
    type Err = IdentifierError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Error type for identifier parsing
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentifierError {
    /// The namespace was empty
    EmptyNamespace,
    /// The path was empty
    EmptyPath,
    /// The path contained a colon character
    ColonInPath,
    /// Only lowercase letters, digits, `_`, `-` and `.` are allowed, and `/` in the path
    InvalidCharacter,
}

impl fmt::Display for IdentifierError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IdentifierError::EmptyNamespace => write!(f, "namespace cannot be empty"),
            IdentifierError::EmptyPath => write!(f, "path cannot be empty"),
            IdentifierError::ColonInPath => write!(f, "path cannot contain ':'"),
            IdentifierError::InvalidCharacter => write!(f, "identifier has an invalid character"),
        }
    }
}

impl std::error::Error for IdentifierError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new() {
        let id = Identifier::new("minecraft", "stone").unwrap();
        assert_eq!(id.namespace(), "minecraft");
        assert_eq!(id.path(), "stone");
    }

    #[test]
    fn test_minecraft() {
        let id = Identifier::minecraft("diamond").unwrap();
        assert_eq!(id.namespace(), "minecraft");
        assert_eq!(id.path(), "diamond");
        assert!(id.is_vanilla());
    }

    #[test]
    fn test_parse() {
        let id1 = Identifier::parse("minecraft:stone").unwrap();
        assert_eq!(id1.namespace(), "minecraft");
        assert_eq!(id1.path(), "stone");

        let id2 = Identifier::parse("gold").unwrap();
        assert_eq!(id2.namespace(), "minecraft");
        assert_eq!(id2.path(), "gold");

        let id3 = Identifier::parse("custom:item").unwrap();
        assert_eq!(id3.namespace(), "custom");
        assert_eq!(id3.path(), "item");
    }

    #[test]
    fn test_parse_error() {
        assert!(Identifier::parse("a:b:c").is_err());
        assert!(Identifier::parse("custom_1.x:some-item/a.b").is_ok());
        for invalid in ["Stone", "with space", "my/space:item", "custom:ä"] {
            assert_eq!(Identifier::parse(invalid), Err(IdentifierError::InvalidCharacter));
        }
    }

    #[test]
    fn test_display() {
        let id = Identifier::new("geyser", "test").unwrap();
        assert_eq!(id.to_string(), "geyser:test");
    }

    #[test]
    fn test_is_vanilla() {
        let vanilla = Identifier::minecraft("stone").unwrap();
        assert!(vanilla.is_vanilla());

        let custom = Identifier::new("custom", "item").unwrap();
        assert!(!custom.is_vanilla());
    }
}
