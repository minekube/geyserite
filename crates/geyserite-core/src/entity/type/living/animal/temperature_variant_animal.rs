//! Temperature variant animal entity
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/TemperatureVariantAnimal.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/TemperatureVariantAnimal.java

use crate::entity::living::animal::AnimalEntity;
use crate::session::GeyserSession;
use uuid::Uuid;

/// Abstract base for animals with temperature-based variants
///
/// Animals like pigs, cows, and chickens have different appearances based on
/// the biome temperature where they spawn (temperate, warm, or cold).
pub struct TemperatureVariantAnimal {
    /// Base animal entity data
    pub animal: AnimalEntity,

    /// Current variant
    pub variant: BuiltInVariant,
}

/// Built-in temperature variants for animals
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuiltInVariant {
    /// Temperate (normal) biome variant
    Temperate,

    /// Warm biome variant
    Warm,

    /// Cold biome variant
    Cold,
}

impl BuiltInVariant {
    /// Gets the variant identifier
    pub fn identifier(&self) -> &'static str {
        match self {
            BuiltInVariant::Temperate => "temperate",
            BuiltInVariant::Warm => "warm",
            BuiltInVariant::Cold => "cold",
        }
    }

    /// Parses a variant from a string identifier
    pub fn from_identifier(id: &str) -> Option<Self> {
        match id.to_lowercase().as_str() {
            "temperate" => Some(BuiltInVariant::Temperate),
            "warm" => Some(BuiltInVariant::Warm),
            "cold" => Some(BuiltInVariant::Cold),
            _ => None,
        }
    }
}

impl Default for BuiltInVariant {
    fn default() -> Self {
        BuiltInVariant::Temperate
    }
}

impl TemperatureVariantAnimal {
    /// Creates a new temperature variant animal
    pub fn new(
        _session: &GeyserSession,
        _entity_id: i32,
        _geyser_id: i64,
        _uuid: Uuid,
        animal: AnimalEntity,
    ) -> Self {
        Self {
            animal,
            variant: BuiltInVariant::Temperate,
        }
    }

    /// Sets the Bedrock variant for this animal
    ///
    /// This method updates the internal variant state. In the full entity system,
    /// this should also:
    /// 1. Apply the property to the entity's property manager via
    ///    `TEMPERATE_VARIANT_PROPERTY.apply(property_manager, variant)`
    /// 2. Call `update_bedrock_entity_properties()` to send the update
    ///
    /// The property manager integration is handled at the entity definition level
    /// when entities are created with `.property(TEMPERATE_VARIANT_PROPERTY)`.
    ///
    /// Based on Java's TemperatureVariantAnimal.setBedrockVariant()
    pub fn set_bedrock_variant(&mut self, variant: BuiltInVariant) {
        self.variant = variant;
        // Property application is handled by the entity's property manager
        // when this entity is properly integrated with the entity definition system.
        // See EntityDefinitions for .property() registration.
        tracing::debug!("Set temperature variant to {:?}", variant);
    }

    /// Gets the current variant
    pub fn variant(&self) -> BuiltInVariant {
        self.variant
    }

    /// Gets the base animal entity
    pub fn animal(&self) -> &AnimalEntity {
        &self.animal
    }

    /// Gets mutable access to the base animal entity
    pub fn animal_mut(&mut self) -> &mut AnimalEntity {
        &mut self.animal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_variant_identifiers() {
        assert_eq!(BuiltInVariant::Temperate.identifier(), "temperate");
        assert_eq!(BuiltInVariant::Warm.identifier(), "warm");
        assert_eq!(BuiltInVariant::Cold.identifier(), "cold");
    }

    #[test]
    fn test_parse_variant() {
        assert_eq!(
            BuiltInVariant::from_identifier("temperate"),
            Some(BuiltInVariant::Temperate)
        );
        assert_eq!(
            BuiltInVariant::from_identifier("WARM"),
            Some(BuiltInVariant::Warm)
        );
        assert_eq!(
            BuiltInVariant::from_identifier("Cold"),
            Some(BuiltInVariant::Cold)
        );
        assert_eq!(BuiltInVariant::from_identifier("invalid"), None);
    }

    #[test]
    fn test_default_variant() {
        assert_eq!(BuiltInVariant::default(), BuiltInVariant::Temperate);
    }
}
