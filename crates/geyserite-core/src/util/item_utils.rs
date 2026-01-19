//! Item utility functions
//!
//! Ported from: org/geysermc/geyser/util/ItemUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/ItemUtils.java

use crate::inventory::enchantment::BedrockEnchantment;
use crate::inventory::GeyserItemStack;
use crate::item::r#type::FishingRodItem;
use crate::item::Item;
use crate::session::GeyserSession;

/// Utility functions for item operations
pub struct ItemUtils;

impl ItemUtils {
    /// Get the level of a specific Bedrock enchantment on an item
    ///
    /// # Deprecation Note
    /// This method looks up enchantments by matching their Bedrock enchantment type.
    /// The proper solution is to use `has_effect()` which checks for specific
    /// enchantment effects (e.g., EnchantmentComponent::Knockback) rather than
    /// relying on Bedrock enchantment type matching.
    #[deprecated(note = "Use hasEffect for proper enchantment effect checking")]
    #[allow(deprecated)]
    pub fn get_enchantment_level(
        session: &GeyserSession,
        item: Option<&GeyserItemStack>,
        bedrock_enchantment: BedrockEnchantment,
    ) -> i32 {
        let Some(item) = item else {
            return 0;
        };

        if item.is_empty() {
            return 0;
        }

        let Some(components) = item.components() else {
            return 0;
        };

        let Some(ref enchantments) = components.enchantments else {
            return 0;
        };

        // Look up each enchantment and check if it matches the Bedrock enchantment
        let registry_cache = session.registry_cache().read();
        for enchant in enchantments {
            if let Some(enchantment_data) = registry_cache.enchantment_by_id(enchant.id) {
                if enchantment_data.bedrock_enchantment == Some(bedrock_enchantment) {
                    return enchant.level;
                }
            }
        }
        0
    }

    /// Get the correct Bedrock durability for an item
    ///
    /// Some items have different durabilities between Java and Bedrock.
    /// Currently handles fishing rod (Java: 64, Bedrock: 384, ratio: 6x).
    pub fn get_correct_bedrock_durability(item: &Item, original: i32) -> i32 {
        // Check if this is a fishing rod by identifier
        if item.java_identifier == "minecraft:fishing_rod" {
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
        // Create a mock item with fishing rod identifier
        let item = Item::new("minecraft:fishing_rod");

        // Test durability conversion
        // Java damage of 32 should become Bedrock damage of 192
        assert_eq!(ItemUtils::get_correct_bedrock_durability(&item, 32), 192);

        // Java damage of 0 should stay 0
        assert_eq!(ItemUtils::get_correct_bedrock_durability(&item, 0), 0);

        // Java damage of 64 (max) should become 384 (Bedrock max)
        assert_eq!(ItemUtils::get_correct_bedrock_durability(&item, 64), 384);
    }

    #[test]
    fn test_non_fishing_rod_durability() {
        // Create a mock item that's not a fishing rod
        let item = Item::new("minecraft:diamond_sword");

        // Durability should be unchanged
        assert_eq!(ItemUtils::get_correct_bedrock_durability(&item, 100), 100);
    }
}
