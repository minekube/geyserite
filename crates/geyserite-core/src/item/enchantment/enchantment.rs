//! Enchantment data for items
//!
//! Ported from: org/geysermc/geyser/item/enchantment/Enchantment.java

use std::collections::HashSet;

use crate::inventory::BedrockEnchantment;
use crate::item::enchantment_component::EnchantmentComponent;
use crate::registry::java::reader::Context;
use crate::registry::java::{JavaRegistries, RegistryUnit};
use crate::session::cache::tags::GeyserHolderSet;
use crate::util::nbt_map::{Compound, NbtMapExt};

#[derive(Debug, Clone)]
pub struct Enchantment {
    pub effects: HashSet<EnchantmentComponent>,
    /// The items this enchantment can be applied to
    pub supported_items: GeyserHolderSet<RegistryUnit>,
    pub max_level: i32,
    /// A component in JSON, only for enchantments that Bedrock doesn't have
    pub description: Option<String>,
    /// Also the factor of the rarity
    pub anvil_cost: i32,
    /// The enchantments that an item can't have together with this one
    pub exclusive_set: GeyserHolderSet<Enchantment>,
    pub bedrock_enchantment: Option<BedrockEnchantment>,
}

impl Enchantment {
    pub fn read(context: &Context) -> Result<Self, String> {
        let data = context.data_as_map()?;
        let registries = context.registries;
        let bedrock_enchantment = context.key.and_then(BedrockEnchantment::from_java_identifier);
        let description = match bedrock_enchantment {
            Some(_) => None,
            None => Some(context.parse_description()?),
        };
        Ok(Self {
            effects: data.compound("effects").map(read_components).unwrap_or_default(),
            supported_items: GeyserHolderSet::read(
                registries,
                JavaRegistries::ITEM,
                data.get("supported_items"),
            )?,
            max_level: data.int("max_level"),
            description,
            anvil_cost: data.int("anvil_cost"),
            exclusive_set: GeyserHolderSet::read(
                registries,
                JavaRegistries::ENCHANTMENT,
                data.get("exclusive_set"),
            )?,
            bedrock_enchantment,
        })
    }

    /// The ID on Bedrock, or -1 if it doesn't have the enchantment
    pub fn bedrock_id(&self) -> i32 {
        self.bedrock_enchantment.map_or(-1, |enchantment| enchantment.id() as i32)
    }
}

/// Ported from: `Enchantment.readEnchantmentComponents`
fn read_components(effects: &Compound) -> HashSet<EnchantmentComponent> {
    let prevents_change = effects.contains_key("minecraft:prevent_armor_change");
    prevents_change.then_some(EnchantmentComponent::PreventArmorChange).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use nbtx::Value;

    use super::*;
    use crate::session::cache::registry::JavaRegistryTagCache;

    fn text(text: &str) -> Value {
        Value::String(text.to_string())
    }

    fn compound(entries: &[(&str, Value)]) -> Value {
        Value::Compound(entries.iter().map(|(key, value)| (key.to_string(), value.clone())).collect())
    }

    #[test]
    fn enchantments_name_items_and_other_enchantments() {
        let curse = compound(&[
            ("effects", compound(&[("minecraft:prevent_armor_change", compound(&[]))])),
            ("supported_items", text("minecraft:stone")),
            ("max_level", Value::Int(3)),
            ("anvil_cost", Value::Int(8)),
            // This one comes later in the registry
            ("exclusive_set", text("other:late")),
            ("description", compound(&[("text", text("Curse"))])),
        ]);
        let broken = compound(&[("exclusive_set", text("other:missing"))]);
        let cache = JavaRegistryTagCache::default();
        cache.set_for_test(&[(
            JavaRegistries::ENCHANTMENT.name,
            &[
                ("other:curse", Some(curse)),
                ("other:broken", Some(broken)),
                ("other:late", None),
                ("minecraft:sharpness", None),
            ],
        )]);
        let registries = cache.get();
        let enchantments = registries.registry(JavaRegistries::ENCHANTMENT);

        let curse = enchantments.get(0).unwrap();
        assert!(curse.effects.contains(&EnchantmentComponent::PreventArmorChange));
        assert!(curse.supported_items.contains(&registries, 1));
        assert!(curse.exclusive_set.contains(&registries, 2));
        assert_eq!((curse.max_level, curse.anvil_cost, curse.bedrock_id()), (3, 8, -1));
        assert!(curse.description.as_ref().unwrap().contains("Curse"));

        assert!(enchantments.get(1).is_none());
        assert_eq!(enchantments.key(1), Some("other:broken"));
        // The server leaves out what Java knows
        let sharpness = enchantments.get(3).unwrap();
        assert_eq!((sharpness.max_level, sharpness.bedrock_id(), &sharpness.description), (5, 9, &None));
    }
}
