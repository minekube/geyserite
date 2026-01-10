//! Boolean entity property
//!
//! Ported from: org/geysermc/geyser/api/entity/property/type/GeyserBooleanEntityProperty.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/entity/property/type/GeyserBooleanEntityProperty.java

use geyserite_api::Identifier;

/// A boolean entity property
///
/// Ported from: org/geysermc/geyser/api/entity/property/type/GeyserBooleanEntityProperty.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/entity/property/type/GeyserBooleanEntityProperty.java
pub trait BooleanEntityProperty: Send + Sync {
    /// Get the property identifier
    fn identifier(&self) -> &Identifier;

    /// Get the default value
    fn default_value(&self) -> bool;
}

/// Concrete boolean property implementation
#[derive(Debug, Clone)]
pub struct GeyserBooleanEntityProperty {
    identifier: Identifier,
    default_value: bool,
}

impl GeyserBooleanEntityProperty {
    /// Create a new boolean property
    pub fn new(identifier: Identifier, default_value: bool) -> Self {
        Self {
            identifier,
            default_value,
        }
    }
}

impl BooleanEntityProperty for GeyserBooleanEntityProperty {
    fn identifier(&self) -> &Identifier {
        &self.identifier
    }

    fn default_value(&self) -> bool {
        self.default_value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_boolean_property() {
        let prop = GeyserBooleanEntityProperty::new(
            Identifier::new("minecraft", "is_baby").unwrap(),
            false,
        );
        assert!(!prop.default_value());
    }
}
