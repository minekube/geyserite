//! Animals that look different in cold and warm biomes
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/TemperatureVariantAnimal.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/VariantHolder.java

use super::super::super::{Cx, EntityClass};
use super::AnimalEntity;
use crate::entity::class::variants;
use crate::entity::JavaEntityType;
use crate::registry::java::JavaRegistries;

/// The name of the property on Bedrock
pub const TEMPERATE_VARIANT: &str = "climate_variant";

#[derive(Default)]
pub struct TemperatureVariantAnimal {
    parent: AnimalEntity,
}

impl EntityClass for TemperatureVariantAnimal {
    inherit!();
}

impl TemperatureVariantAnimal {
    pub fn set_variant(&self, cx: Cx, variant: i32) {
        let registry = match cx.java_type() {
            JavaEntityType::Chicken => JavaRegistries::CHICKEN_VARIANT,
            JavaEntityType::Cow => JavaRegistries::COW_VARIANT,
            _ => JavaRegistries::PIG_VARIANT,
        };
        if let Some(variant) = cx.variant(registry, variant) {
            cx.set_enum_property(TEMPERATE_VARIANT, variants::TEMPERATURE[variant]);
        }
    }
}
