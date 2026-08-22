//! Anvil repair/merge/enchant level-cost calculation and repair-cost NBT patching.
//!
//! Ported from: org/geysermc/geyser/inventory/updater/AnvilInventoryUpdater.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/updater/AnvilInventoryUpdater.java

/// The maximum level cost Bedrock will display - Java items can still exceed this to rename.
///
/// Ported from: `AnvilInventoryUpdater.MAX_LEVEL_COST`.
pub const MAX_LEVEL_COST: i32 = 40;

/// Calculates the levels needed to repair `input` with `material` copies of its repair
/// material (e.g. iron_sword + iron_ingot).
///
/// `damage`/`material_amount` come from the input/material item stacks; `default_max_damage`
/// is `input`'s *item type* default max damage (`Item.defaultMaxDamage()`), not the stack's own
/// (possibly datapack-patched) `max_damage()` - Java always uses the type default here.
///
/// Returns the number of levels needed, or `-1` if there is no damage to repair.
///
/// Ported from: `AnvilInventoryUpdater.calcRepairLevelCost(GeyserItemStack, GeyserItemStack)`.
pub fn calc_repair_level_cost(damage: i32, material_amount: i32, default_max_damage: i32) -> i32 {
    let mut new_damage = damage;
    let mut unit_repair = new_damage.min(default_max_damage / 4);
    if unit_repair <= 0 {
        return -1;
    }
    for i in 0..material_amount {
        new_damage -= unit_repair;
        unit_repair = new_damage.min(default_max_damage / 4);
        if unit_repair <= 0 {
            return i + 1;
        }
    }
    material_amount
}

/// Calculates the level cost for repairing an item by combining two of the same item.
///
/// `input_damage`/`material_damage` are the two stacks' current damage; `material_default_max_damage`
/// is the *material* item's type default max damage.
///
/// Ported from: `AnvilInventoryUpdater.calcMergeRepairCost(GeyserItemStack, GeyserItemStack)`.
pub fn calc_merge_repair_cost(
    input_damage: i32,
    material_damage: i32,
    material_default_max_damage: i32,
) -> i32 {
    // If the material item is damaged 112% or more, then the input item will not be repaired.
    if input_damage > 0 && material_damage < (material_default_max_damage * 112 / 100) {
        2
    } else {
        0
    }
}

/// Whether `item_stack` is `minecraft:enchanted_book`.
///
/// Ported from: `AnvilInventoryUpdater.isEnchantedBook(GeyserItemStack)` (`itemStack.is(Items.ENCHANTED_BOOK)`).
fn is_enchanted_book(
    session: &crate::session::GeyserSession,
    item_stack: &crate::inventory::GeyserItemStack,
) -> bool {
    session
        .item_mappings()
        .get_mapping(item_stack.java_id())
        .is_some_and(|mapping| mapping.java_identifier == "minecraft:enchanted_book")
}

/// Reads `item_stack`'s enchantments (`STORED_ENCHANTMENTS` for enchanted books,
/// `ENCHANTMENTS` otherwise) into a map of enchantment registry ID to level. Unknown
/// enchantment IDs are silently dropped, matching Java's `if (enchantment == null) continue`.
///
/// Ported from: `AnvilInventoryUpdater.getEnchantments(GeyserSession, GeyserItemStack)`. Keyed by
/// registry ID rather than the resolved `Enchantment` object itself (which this port's
/// `Enchantment` doesn't implement `Hash`/`Eq` for, unlike Java's) - the ID uniquely identifies
/// an enchantment within a session either way.
fn get_enchantments(
    session: &crate::session::GeyserSession,
    item_stack: &crate::inventory::GeyserItemStack,
) -> std::collections::HashMap<i32, i32> {
    use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};

    let Some(java_identifier) = session
        .item_mappings()
        .get_mapping(item_stack.java_id())
        .map(|mapping| mapping.java_identifier.clone())
    else {
        return std::collections::HashMap::new();
    };

    let component_type = if is_enchanted_book(session, item_stack) {
        DataComponentType::StoredEnchantments
    } else {
        DataComponentType::Enchantments
    };

    let component_cache = session.component_cache().read();
    match item_stack.get_component(&java_identifier, &component_cache, component_type) {
        Some(DataComponentValue::Enchantments(enchantments)) => {
            let registry_cache = session.registry_cache().read();
            enchantments
                .enchantments
                .iter()
                .filter(|entry| registry_cache.enchantment_by_id(entry.id).is_some())
                .map(|entry| (entry.id, entry.level))
                .collect()
        }
        _ => std::collections::HashMap::new(),
    }
}

/// Calculates the levels needed for combining the enchantments of two items.
///
/// `bedrock` is `true` to count enchantments like Bedrock (exclusive-set conflicts silently
/// drop the conflicting enchantment and only count level *deltas*), `false` to count like Java
/// (conflicts still apply but add 1 level to the cost each, and the full new level counts, not
/// just the delta - also lets creative-mode players ignore supported-item/conflict
/// restrictions).
///
/// Returns the number of levels needed, or `-1` if no enchantments could be applied at all.
///
/// Ported from: `AnvilInventoryUpdater.calcMergeEnchantmentCost(GeyserSession, GeyserItemStack, GeyserItemStack, boolean)`.
pub fn calc_merge_enchantment_cost(
    session: &crate::session::GeyserSession,
    input: &crate::inventory::GeyserItemStack,
    material: &crate::inventory::GeyserItemStack,
    bedrock: bool,
) -> i32 {
    use crate::inventory::BedrockEnchantment;

    let mut has_compatible = false;
    let mut combined_enchantments = get_enchantments(session, input);
    let mut cost = 0;

    let material_enchantments = get_enchantments(session, material);
    // Iterate in a stable order (sorted by ID) so the result is deterministic - Java's
    // Object2IntOpenHashMap iteration order is insertion order, which for a component-decoded
    // map matches ascending registry ID order in practice for this port's decoder too.
    let mut material_entries: Vec<(i32, i32)> = material_enchantments.into_iter().collect();
    material_entries.sort_by_key(|&(id, _)| id);

    for (enchantment_id, level) in material_entries {
        let registry_cache = session.registry_cache().read();
        let Some(enchantment) = registry_cache.enchantment_by_id(enchantment_id) else {
            continue;
        };

        let mut can_apply = is_enchanted_book(session, input)
            || enchantment
                .supported_items()
                .contains_id(session.tag_cache(), input.java_id());

        let incompatible_ids = enchantment
            .exclusive_set()
            .resolve_raw(session.tag_cache())
            .unwrap_or_default();
        for incompatible_id in incompatible_ids {
            if incompatible_id != enchantment_id && combined_enchantments.contains_key(&incompatible_id) {
                can_apply = false;
                if !bedrock {
                    cost += 1;
                }
            }
        }

        if can_apply || (!bedrock && session.game_mode() == geyserite_protocol_java::packets::common::GameMode::Creative as u32) {
            let current_level = *combined_enchantments.get(&enchantment_id).unwrap_or(&0);
            let mut new_level = level;
            if new_level == current_level {
                new_level += 1;
            }
            new_level = new_level.max(current_level);
            if new_level > enchantment.max_level() {
                new_level = enchantment.max_level();
            }
            combined_enchantments.insert(enchantment_id, new_level);

            let mut rarity_multiplier = enchantment.anvil_cost();
            if is_enchanted_book(session, material) && rarity_multiplier > 1 {
                rarity_multiplier /= 2;
            }
            if bedrock {
                if new_level > current_level {
                    has_compatible = true;
                }
                if enchantment.bedrock_enchantment() == Some(BedrockEnchantment::Impaling) {
                    rarity_multiplier /= 2;
                } else if enchantment.bedrock_enchantment().is_none() {
                    rarity_multiplier = 0;
                }
                cost += rarity_multiplier * (new_level - current_level);
            } else {
                has_compatible = true;
                cost += rarity_multiplier * new_level;
            }
        }
    }

    if !has_compatible {
        -1
    } else {
        cost
    }
}

/// Whether `input` and `material` are being combined (as opposed to `material` being used to
/// repair `input`'s durability) - an enchanted book always combines (its enchantments merge into
/// `input`); otherwise the two items must be the same damageable item type.
///
/// Ported from: `AnvilInventoryUpdater.isCombining(GeyserItemStack, GeyserItemStack)`.
pub fn is_combining(
    session: &crate::session::GeyserSession,
    input: &crate::inventory::GeyserItemStack,
    material: &crate::inventory::GeyserItemStack,
) -> bool {
    is_enchanted_book(session, material) || (input.is_same_item(material) && input.is_damageable())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calc_repair_level_cost_returns_negative_one_when_undamaged() {
        assert_eq!(calc_repair_level_cost(0, 5, 100), -1);
    }

    #[test]
    fn calc_repair_level_cost_matches_hand_computed_iron_sword_example() {
        // Iron sword: default max damage 250, unit repair = min(damage, 250/4=62).
        // Damage 100: unit_repair = min(100, 62) = 62. After 1 material: newDamage = 38,
        // unit_repair = min(38, 62) = 38 (still > 0). After 2 materials: newDamage = 0,
        // unit_repair = min(0, 62) = 0 -> stop, returns i+1 = 2.
        assert_eq!(calc_repair_level_cost(100, 5, 250), 2);
    }

    #[test]
    fn calc_repair_level_cost_caps_at_material_amount_when_never_fully_repaired() {
        // Damage far exceeds what a single material item can repair.
        assert_eq!(calc_repair_level_cost(1_000_000, 3, 250), 3);
    }

    #[test]
    fn calc_merge_repair_cost_is_two_when_input_damaged_and_material_not_too_damaged() {
        // Material default max damage 250; 112% of 250 = 280. Material damage 100 < 280.
        assert_eq!(calc_merge_repair_cost(50, 100, 250), 2);
    }

    #[test]
    fn calc_merge_repair_cost_is_zero_when_input_undamaged() {
        assert_eq!(calc_merge_repair_cost(0, 100, 250), 0);
    }

    #[test]
    fn calc_merge_repair_cost_is_zero_when_material_damaged_112_percent_or_more() {
        // 112% of 250 = 280. Material damage >= 280 means material won't help.
        assert_eq!(calc_merge_repair_cost(50, 280, 250), 0);
    }
}
