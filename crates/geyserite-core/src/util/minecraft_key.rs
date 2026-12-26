//! Minecraft key (resource location) utilities
//!
//! Ported from: org/geysermc/geyser/util/MinecraftKey.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/MinecraftKey.java
//!
//! A Minecraft key is a namespaced identifier like "minecraft:stone" or "geyser:custom_item".

use std::borrow::Cow;
use std::fmt;

/// A Minecraft resource key (namespace:path)
///
/// This is the Rust equivalent of Minecraft's ResourceLocation / Adventure's Key.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MinecraftKey {
    /// The namespace (e.g., "minecraft")
    namespace: String,
    /// The path (e.g., "stone")
    path: String,
}

impl MinecraftKey {
    /// The default namespace
    pub const MINECRAFT_NAMESPACE: &'static str = "minecraft";

    /// Create a new MinecraftKey
    pub fn new(namespace: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            namespace: namespace.into(),
            path: path.into(),
        }
    }

    /// Create a key in the minecraft namespace
    pub fn minecraft(path: impl Into<String>) -> Self {
        Self::new(Self::MINECRAFT_NAMESPACE, path)
    }

    /// Create a key in the geyser namespace
    pub fn geyser(path: impl Into<String>) -> Self {
        Self::new("geyser", path)
    }

    /// Parse a key from a string
    ///
    /// If no namespace is specified, defaults to "minecraft".
    /// Example: "stone" -> "minecraft:stone"
    /// Example: "geyser:custom" -> "geyser:custom"
    pub fn parse(s: &str) -> Self {
        if let Some((namespace, path)) = s.split_once(':') {
            Self {
                namespace: namespace.to_string(),
                path: path.to_string(),
            }
        } else {
            Self::minecraft(s)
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

    /// Check if this is in the minecraft namespace
    pub fn is_minecraft(&self) -> bool {
        self.namespace == Self::MINECRAFT_NAMESPACE
    }

    /// Convert to string format "namespace:path"
    pub fn as_string(&self) -> String {
        format!("{}:{}", self.namespace, self.path)
    }
}

/// A key as text. Only keys of Minecraft may lack their namespace.
pub fn with_namespace<'a>(key: impl Into<Cow<'a, str>>) -> Cow<'a, str> {
    let key = key.into();
    if key.contains(':') {
        key
    } else {
        Cow::Owned([MinecraftKey::MINECRAFT_NAMESPACE, ":", &key].concat())
    }
}

impl fmt::Display for MinecraftKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.namespace, self.path)
    }
}

impl From<&str> for MinecraftKey {
    fn from(s: &str) -> Self {
        Self::parse(s)
    }
}

impl From<String> for MinecraftKey {
    fn from(s: String) -> Self {
        Self::parse(&s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_with_namespace() {
        let key = MinecraftKey::parse("geyser:custom");
        assert_eq!(key.namespace(), "geyser");
        assert_eq!(key.path(), "custom");
    }

    #[test]
    fn test_parse_without_namespace() {
        let key = MinecraftKey::parse("stone");
        assert_eq!(key.namespace(), "minecraft");
        assert_eq!(key.path(), "stone");
    }

    #[test]
    fn test_minecraft_key() {
        let key = MinecraftKey::minecraft("diamond");
        assert_eq!(key.to_string(), "minecraft:diamond");
        assert!(key.is_minecraft());
    }

    #[test]
    fn test_geyser_key() {
        let key = MinecraftKey::geyser("custom_item");
        assert_eq!(key.to_string(), "geyser:custom_item");
        assert!(!key.is_minecraft());
    }

    #[test]
    fn test_display() {
        let key = MinecraftKey::new("test", "path");
        assert_eq!(format!("{}", key), "test:path");
    }
}
