//! Integer property for blocks
//!
//! Ported from: org/geysermc/geyser/level/block/property/IntegerProperty.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/property/IntegerProperty.java

use super::Property;

/// Represents an integer property for blocks
///
/// Ported from: org/geysermc/geyser/level/block/property/IntegerProperty.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/property/IntegerProperty.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegerProperty {
    /// The property name
    name: String,
    /// The low value (inclusive)
    offset: i32,
    /// The count of values
    values_count: i32,
}

impl IntegerProperty {
    /// Create a new integer property
    pub fn create(name: impl Into<String>, low: i32, high: i32) -> Self {
        Self {
            name: name.into(),
            offset: low,
            values_count: high - low,
        }
    }

    /// Get the low value (inclusive)
    pub fn low(&self) -> i32 {
        self.offset
    }

    /// Get the high value (inclusive)
    pub fn high(&self) -> i32 {
        self.offset + self.values_count
    }

    /// Get the index of a value
    pub fn index_of_value(&self, value: i32) -> i32 {
        value - self.offset
    }

    /// Get the value from a string, if it's valid
    pub fn value_of(&self, string: &str) -> Option<i32> {
        match string.parse::<i32>() {
            Ok(value) if value >= self.low() && value <= self.high() => Some(value),
            _ => None,
        }
    }
}

impl Property for IntegerProperty {
    fn name(&self) -> &str {
        &self.name
    }

    fn values_count(&self) -> usize {
        self.values_count as usize
    }

    fn index_of(&self, value: &str) -> Option<usize> {
        self.value_of(value).map(|v| self.index_of_value(v) as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_integer_property() {
        let prop = IntegerProperty::create("age", 0, 15);

        assert_eq!(prop.name(), "age");
        assert_eq!(prop.low(), 0);
        assert_eq!(prop.high(), 15);
        assert_eq!(prop.values_count(), 15);
        assert_eq!(prop.index_of_value(5), 5);
        assert_eq!(prop.index_of_value(0), 0);
    }

    #[test]
    fn test_value_of() {
        let prop = IntegerProperty::create("level", 1, 8);

        assert_eq!(prop.value_of("3"), Some(3));
        assert_eq!(prop.value_of("1"), Some(1));
        assert_eq!(prop.value_of("8"), Some(8));
        assert_eq!(prop.value_of("0"), None); // Below range
        assert_eq!(prop.value_of("9"), None); // Above range
        assert_eq!(prop.value_of("abc"), None); // Not a number
    }

    #[test]
    fn test_index_of() {
        let prop = IntegerProperty::create("distance", 1, 7);

        assert_eq!(prop.index_of("1"), Some(0));
        assert_eq!(prop.index_of("4"), Some(3));
        assert_eq!(prop.index_of("7"), Some(6));
        assert_eq!(prop.index_of("0"), None);
        assert_eq!(prop.index_of("8"), None);
    }
}
