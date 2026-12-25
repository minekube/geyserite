//! Animals that look different in cold and warm biomes
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/TemperatureVariantAnimal.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/VariantHolder.java

use super::super::super::{Cx, EntityClass};
use super::AnimalEntity;
use crate::entity::JavaEntityType;

/// The name of the property on Bedrock
pub const TEMPERATE_VARIANT: &str = "climate_variant";
pub const TEMPERATE_VARIANTS: [&str; 3] = ["temperate", "warm", "cold"];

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
            JavaEntityType::Chicken => "chicken_variant",
            JavaEntityType::Cow => "cow_variant",
            _ => "pig_variant",
        };
        cx.set_enum_property(TEMPERATE_VARIANT, temperate_variant(cx, registry, Some(variant)));
    }
}

pub fn temperate_variant(cx: Cx, registry: &str, variant: Option<i32>) -> &'static str {
    let variant = variant.map_or(0, |variant| cx.variant(registry, variant, &TEMPERATE_VARIANTS, 0));
    TEMPERATE_VARIANTS[variant]
}

impl Cx<'_> {
    /// Finds the variant that vanilla has with the name that the server gave to this id. Bedrock
    /// doesn't know others, so these get the fallback.
    pub fn variant(self, registry: &str, id: i32, variants: &[&str], fallback: usize) -> usize {
        let registries = self.session.registry_cache().read();
        let name = registries
            .key(&format!("minecraft:{registry}"), id)
            .and_then(|entry| entry.strip_prefix("minecraft:"));
        variants.iter().position(|variant| Some(*variant) == name).unwrap_or(fallback)
    }
}
