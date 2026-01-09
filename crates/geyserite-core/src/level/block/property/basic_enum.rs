//! Basic enum property for blocks
//!
//! Ported from: org/geysermc/geyser/level/block/property/BasicEnumProperty.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/property/BasicEnumProperty.java

use super::Property;

/// Represents enums we don't need classes for in Geyser
///
/// Ported from: org/geysermc/geyser/level/block/property/BasicEnumProperty.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/property/BasicEnumProperty.java
#[derive(Debug, Clone)]
pub struct BasicEnumProperty {
    /// The property name
    name: String,
    /// The possible values
    values: Vec<String>,
}

impl BasicEnumProperty {
    /// Create a new basic enum property
    pub fn new(name: impl Into<String>, values: Vec<String>) -> Self {
        Self {
            name: name.into(),
            values,
        }
    }

    /// Create a new basic enum property from string slices
    pub fn create(name: &str, values: &[&str]) -> Self {
        Self {
            name: name.to_string(),
            values: values.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// Get the values
    pub fn values(&self) -> &[String] {
        &self.values
    }

    /// Get the value at an index
    pub fn value_at(&self, index: usize) -> Option<&str> {
        self.values.get(index).map(|s| s.as_str())
    }

    /// Get the value from a string, if it's valid
    pub fn value_of(&self, string: &str) -> Option<&str> {
        self.values.iter().find(|v| v == &string).map(|s| s.as_str())
    }
}

impl Property for BasicEnumProperty {
    fn name(&self) -> &str {
        &self.name
    }

    fn values_count(&self) -> usize {
        self.values.len()
    }

    fn index_of(&self, value: &str) -> Option<usize> {
        self.values.iter().position(|v| v == value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_enum_property() {
        let prop = BasicEnumProperty::create("facing", &["north", "south", "east", "west"]);
        
        assert_eq!(prop.name(), "facing");
        assert_eq!(prop.values_count(), 4);
        assert_eq!(prop.index_of("south"), Some(1));
        assert_eq!(prop.index_of("up"), None);
    }

    #[test]
    fn test_value_of() {
        let prop = BasicEnumProperty::create("axis", &["x", "y", "z"]);
        
        assert_eq!(prop.value_of("x"), Some("x"));
        assert_eq!(prop.value_of("w"), None);
    }
}
