//! Item utility functions
//!
//! Ported from: org/geysermc/geyser/util/ItemUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/ItemUtils.java

use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};

use crate::inventory::GeyserItemStack;
use crate::item::enchantment_component::EnchantmentComponent;
use crate::item::r#type::FishingRodItem;
use crate::registry::java::{JavaRegistries, JavaRegistryProvider};

/// Utility functions for item operations
pub struct ItemUtils;

impl ItemUtils {
    /// Whether an enchantment of the item, also one it has by default, does this
    pub fn has_effect(
        registries: &JavaRegistryProvider,
        item: &GeyserItemStack,
        component: EnchantmentComponent,
    ) -> bool {
        let component_value = item.component(DataComponentType::Enchantments);
        let Some(DataComponentValue::Enchantments(enchantments)) = component_value.as_deref() else {
            return false;
        };
        let known = registries.registry(JavaRegistries::ENCHANTMENT);
        enchantments
            .enchantments
            .iter()
            .filter_map(|entry| known.get(entry.id))
            .any(|enchantment| enchantment.effects.contains(&component))
    }

    /// Get the correct Bedrock durability for an item
    ///
    /// Some items have different durabilities between Java and Bedrock.
    /// Currently handles fishing rod (Java: 64, Bedrock: 384, ratio: 6x).
    pub fn get_correct_bedrock_durability(java_identifier: &str, original: i32) -> i32 {
        // Check if this is a fishing rod by identifier
        if java_identifier == "minecraft:fishing_rod" {
            // Java durability: 64, Bedrock durability: 384
            // 384 / 64 = 6
            return FishingRodItem::get_bedrock_damage(original);
        }
        original
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fishing_rod_durability_conversion() {
        let item = "minecraft:fishing_rod";

        // Test durability conversion
        // Java damage of 32 should become Bedrock damage of 192
        assert_eq!(ItemUtils::get_correct_bedrock_durability(item, 32), 192);

        // Java damage of 0 should stay 0
        assert_eq!(ItemUtils::get_correct_bedrock_durability(item, 0), 0);

        // Java damage of 64 (max) should become 384 (Bedrock max)
        assert_eq!(ItemUtils::get_correct_bedrock_durability(item, 64), 384);
    }

    #[test]
    fn test_non_fishing_rod_durability() {
        let item = "minecraft:diamond_sword";

        // Durability should be unchanged
        assert_eq!(ItemUtils::get_correct_bedrock_durability(item, 100), 100);
    }
}
