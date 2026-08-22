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
