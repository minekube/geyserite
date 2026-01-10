//! Enum property for entity properties
//!
//! Ported from: org/geysermc/geyser/entity/properties/type/EnumProperty.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/type/EnumProperty.java

use geyserite_api::Identifier;

/// An enum-based entity property
///
/// Ported from: org/geysermc/geyser/entity/properties/type/EnumProperty.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/type/EnumProperty.java
pub trait EnumEntityProperty: Send + Sync {
    /// Get the property identifier
    fn identifier(&self) -> &Identifier;

    /// Get all bedrock value strings
    fn all_bedrock_values(&self) -> Vec<String>;

    /// Get the default index
    fn default_index(&self) -> usize;
}

/// Concrete enum property implementation
#[derive(Debug, Clone)]
pub struct EnumProperty {
    identifier: Identifier,
    values: Vec<String>,
    default_index: usize,
}

impl EnumProperty {
    /// Create a new enum property
    pub fn new(identifier: Identifier, values: Vec<String>, default_index: usize) -> Self {
        Self {
            identifier,
            values,
            default_index,
        }
    }

    /// Create from an enum type's values
    pub fn from_enum<E>(identifier: Identifier, default_value: E) -> Self
    where
        E: EnumValues,
    {
        let values = E::all_values()
            .iter()
            .map(|v| v.to_lowercase())
            .collect();
        let default_index = default_value.ordinal();
        Self {
            identifier,
            values,
            default_index,
        }
    }

    /// Get the values
    pub fn values(&self) -> &[String] {
        &self.values
    }

    /// Get index of a value
    pub fn index_of(&self, value: &str) -> Option<usize> {
        self.values
            .iter()
            .position(|v| v.eq_ignore_ascii_case(value))
    }
}

impl EnumEntityProperty for EnumProperty {
    fn identifier(&self) -> &Identifier {
        &self.identifier
    }

    fn all_bedrock_values(&self) -> Vec<String> {
        self.values.clone()
    }

    fn default_index(&self) -> usize {
        self.default_index
    }
}

/// Trait for enum types that can be used as properties
pub trait EnumValues: Copy {
    /// Get all string values
    fn all_values() -> &'static [&'static str];

    /// Get the ordinal index
    fn ordinal(&self) -> usize;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_enum_property() {
        let prop = EnumProperty::new(
            Identifier::new("minecraft", "test").unwrap(),
            vec!["a".to_string(), "b".to_string(), "c".to_string()],
            1,
        );
        assert_eq!(prop.default_index(), 1);
        assert_eq!(prop.index_of("b"), Some(1));
        assert_eq!(prop.all_bedrock_values(), vec!["a", "b", "c"]);
    }
}
