//! Boolean property for blocks
//!
//! Ported from: org/geysermc/geyser/level/block/property/BooleanProperty.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/property/BooleanProperty.java

use super::Property;

/// Represents a boolean property for blocks
///
/// Ported from: org/geysermc/geyser/level/block/property/BooleanProperty.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/property/BooleanProperty.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BooleanProperty {
    /// The property name
    name: String,
}

impl BooleanProperty {
    /// Create a new boolean property
    pub fn create(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
        }
    }

    /// Get the index of a boolean value (true = 0, false = 1)
    pub fn index_of_value(&self, value: bool) -> usize {
        if value { 0 } else { 1 }
    }

    /// Get the boolean value from a string, if it's valid
    pub fn value_of(&self, string: &str) -> Option<bool> {
        match string {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }
}

impl Property for BooleanProperty {
    fn name(&self) -> &str {
        &self.name
    }

    fn values_count(&self) -> usize {
        2
    }

    fn index_of(&self, value: &str) -> Option<usize> {
        self.value_of(value).map(|v| self.index_of_value(v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_boolean_property() {
        let prop = BooleanProperty::create("powered");

        assert_eq!(prop.name(), "powered");
        assert_eq!(prop.values_count(), 2);
    }

    #[test]
    fn test_index_of_value() {
        let prop = BooleanProperty::create("lit");

        assert_eq!(prop.index_of_value(true), 0);
        assert_eq!(prop.index_of_value(false), 1);
    }

    #[test]
    fn test_value_of() {
        let prop = BooleanProperty::create("open");

        assert_eq!(prop.value_of("true"), Some(true));
        assert_eq!(prop.value_of("false"), Some(false));
        assert_eq!(prop.value_of("yes"), None);
        assert_eq!(prop.value_of("no"), None);
        assert_eq!(prop.value_of("1"), None);
        assert_eq!(prop.value_of("0"), None);
    }

    #[test]
    fn test_index_of() {
        let prop = BooleanProperty::create("waterlogged");

        assert_eq!(prop.index_of("true"), Some(0));
        assert_eq!(prop.index_of("false"), Some(1));
        assert_eq!(prop.index_of("invalid"), None);
    }
}
