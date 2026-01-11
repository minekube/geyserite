//! Enum property for blocks
//!
//! Ported from: org/geysermc/geyser/level/block/property/EnumProperty.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/property/EnumProperty.java

use super::Property;

/// Represents an enum property for blocks with typed values
///
/// Ported from: org/geysermc/geyser/level/block/property/EnumProperty.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/property/EnumProperty.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumProperty<T: Copy + PartialEq> {
    /// The property name
    name: String,
    /// All possible values
    values: Vec<T>,
    /// String representations of the values
    value_names: Vec<String>,
}

impl<T: Copy + PartialEq> EnumProperty<T> {
    /// Create a new enum property
    ///
    /// The values are paired with their lowercase string names
    pub fn create(name: impl Into<String>, values: &[(T, &str)]) -> Self {
        Self {
            name: name.into(),
            values: values.iter().map(|(v, _)| *v).collect(),
            value_names: values.iter().map(|(_, n)| n.to_lowercase()).collect(),
        }
    }

    /// Get the index of a value
    pub fn index_of_value(&self, value: T) -> Option<usize> {
        self.values.iter().position(|v| *v == value)
    }

    /// Get the value from a string, if it's valid
    pub fn value_of_typed(&self, string: &str) -> Option<T> {
        let lower = string.to_lowercase();
        self.value_names
            .iter()
            .position(|name| name == &lower)
            .map(|idx| self.values[idx])
    }

    /// Get all values
    pub fn values(&self) -> &[T] {
        &self.values
    }
}

impl<T: Copy + PartialEq> Property for EnumProperty<T> {
    fn name(&self) -> &str {
        &self.name
    }

    fn values_count(&self) -> usize {
        self.values.len()
    }

    fn index_of(&self, value: &str) -> Option<usize> {
        let lower = value.to_lowercase();
        self.value_names.iter().position(|name| name == &lower)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum TestEnum {
        ValueA,
        ValueB,
        ValueC,
    }

    #[test]
    fn test_enum_property() {
        let prop = EnumProperty::create(
            "test",
            &[
                (TestEnum::ValueA, "value_a"),
                (TestEnum::ValueB, "value_b"),
                (TestEnum::ValueC, "value_c"),
            ],
        );

        assert_eq!(prop.name(), "test");
        assert_eq!(prop.values_count(), 3);
    }

    #[test]
    fn test_index_of_value() {
        let prop = EnumProperty::create(
            "mode",
            &[
                (TestEnum::ValueA, "a"),
                (TestEnum::ValueB, "b"),
                (TestEnum::ValueC, "c"),
            ],
        );

        assert_eq!(prop.index_of_value(TestEnum::ValueA), Some(0));
        assert_eq!(prop.index_of_value(TestEnum::ValueB), Some(1));
        assert_eq!(prop.index_of_value(TestEnum::ValueC), Some(2));
    }

    #[test]
    fn test_value_of_typed() {
        let prop = EnumProperty::create(
            "type",
            &[
                (TestEnum::ValueA, "alpha"),
                (TestEnum::ValueB, "beta"),
                (TestEnum::ValueC, "gamma"),
            ],
        );

        assert_eq!(prop.value_of_typed("alpha"), Some(TestEnum::ValueA));
        assert_eq!(prop.value_of_typed("ALPHA"), Some(TestEnum::ValueA)); // Case insensitive
        assert_eq!(prop.value_of_typed("beta"), Some(TestEnum::ValueB));
        assert_eq!(prop.value_of_typed("gamma"), Some(TestEnum::ValueC));
        assert_eq!(prop.value_of_typed("invalid"), None);
    }

    #[test]
    fn test_index_of() {
        let prop = EnumProperty::create(
            "facing",
            &[
                (TestEnum::ValueA, "north"),
                (TestEnum::ValueB, "south"),
                (TestEnum::ValueC, "west"),
            ],
        );

        assert_eq!(prop.index_of("north"), Some(0));
        assert_eq!(prop.index_of("NORTH"), Some(0)); // Case insensitive
        assert_eq!(prop.index_of("south"), Some(1));
        assert_eq!(prop.index_of("west"), Some(2));
        assert_eq!(prop.index_of("east"), None);
    }
}
