//! What the states of blocks mean for physics
//!
//! Ported from: org/geysermc/geyser/level/block/BlockStateValues.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/BlockStateValues.java

use std::sync::OnceLock;

use super::{BlockClass, BlockState, Fluid, JavaBlock};
use super::java_block::NonVanillaBlocks;
use crate::level::physics::PistonBehavior;

const NUM_FLUID_LEVELS: f64 = 9.0;

/// Whether the block sticks to other blocks, as slime and honey do
///
/// Ported from: `BlockStateValues.isBlockSticky`
pub fn is_block_sticky(state: i32) -> bool {
    let state = BlockState::from_java_id(state);
    state.is("slime_block") || state.is("honey_block")
}

/// Whether two blocks next to each other move together. Slime and honey don't stick to each other.
///
/// Ported from: `BlockStateValues.isBlockAttached`
pub fn is_block_attached(first: i32, second: i32) -> bool {
    let (first_sticky, second_sticky) = (is_block_sticky(first), is_block_sticky(second));
    if first_sticky && second_sticky {
        let id = |state| BlockState::from_java_id(state).block().map(JavaBlock::registry_id);
        return id(first) == id(second);
    }
    first_sticky || second_sticky
}

/// Ported from: `BlockStateValues.canPistonDestroyBlock`
pub fn can_piston_destroy_block(state: i32) -> bool {
    BlockState::from_java_id(state)
        .block()
        .is_some_and(|block| block.push_reaction() == PistonBehavior::Popped)
}

/// Ported from: `BlockStateValues.canPistonMoveBlock`
pub fn can_piston_move_block(state: i32, is_pushing: bool) -> bool {
    let state = BlockState::from_java_id(state);
    // States this version of Java doesn't have are shown as air
    let Some(block) = state.block() else { return true };
    match block.id() {
        "air" => return true,
        // Hardcoded in Java as well
        "obsidian" | "crying_obsidian" | "respawn_anchor" | "reinforced_deepslate" => return false,
        _ => {}
    }
    if block.class() == BlockClass::PistonBlock {
        return !state.is_true("extended");
    }
    // Bedrock, end portal frames, etc. can't be moved
    if block.destroy_time() == -1.0 {
        return false;
    }
    match block.push_reaction() {
        PistonBehavior::Immoveable | PistonBehavior::Popped => false,
        PistonBehavior::Push => is_pushing,
        // Pistons can't move block entities
        PistonBehavior::PushPull | PistonBehavior::IgnoreEntity => block.block_entity_type().is_none(),
    }
}

/// Whether Bedrock needs water in the second layer of the block
///
/// Ported from: `BlockRegistries.WATERLOGGED`
pub fn is_waterlogged(state: i32) -> bool {
    static WATERLOGGED: OnceLock<Vec<bool>> = OnceLock::new();
    let states = WATERLOGGED.get_or_init(|| {
        let always = ["bubble_column", "kelp", "kelp_plant", "seagrass", "tall_seagrass"];
        JavaBlock::all()
            .iter()
            .flat_map(|block| {
                let always = always.contains(&block.id());
                block.states().map(move |state| always || state.is_true("waterlogged"))
            })
            .collect()
    });
    let vanilla = usize::try_from(state).ok().and_then(|state| states.get(state));
    vanilla.copied().unwrap_or_else(|| NonVanillaBlocks::is_waterlogged(state))
}

/// The level of water, or `None` if the block isn't water. Waterlogged blocks aren't.
///
/// Ported from: `BlockStateValues.getWaterLevel`
pub fn get_water_level(state: i32) -> Option<i32> {
    level_of("water", state)
}

/// Ported from: `BlockStateValues.getLavaLevel`
pub fn get_lava_level(state: i32) -> Option<i32> {
    level_of("lava", state)
}

fn level_of(fluid: &str, state: i32) -> Option<i32> {
    let state = BlockState::from_java_id(state);
    state.is(fluid).then(|| state.number("level")).flatten()
}

/// How high the water in a block is, -1 if it has none
///
/// Ported from: `BlockStateValues.getWaterHeight`
pub fn get_water_height(state: i32) -> f64 {
    height(if is_waterlogged(state) { Some(0) } else { get_water_level(state) })
}

/// Ported from: `BlockStateValues.getLavaHeight`
pub fn get_lava_height(state: i32) -> f64 {
    height(get_lava_level(state))
}

fn height(level: Option<i32>) -> f64 {
    match level {
        None => -1.0,
        // A falling fluid is a full block
        Some(8..) => 1.0,
        Some(level) => 1.0 - f64::from(level + 1) / NUM_FLUID_LEVELS,
    }
}

/// Which fluid is in a block, also in a waterlogged one
///
/// Ported from: `BlockStateValues.getFluid`
pub fn get_fluid(state: i32) -> Fluid {
    if get_water_height(state) >= 0.0 {
        Fluid::Water
    } else if get_lava_level(state).is_some() {
        Fluid::Lava
    } else {
        Fluid::Empty
    }
}

/// How far things slide on the block
///
/// Ported from: `BlockStateValues.getSlipperiness`
pub fn get_slipperiness(state: i32) -> f32 {
    match BlockState::from_java_id(state).block().map(JavaBlock::id) {
        Some("slime_block") => 0.8,
        Some("ice" | "packed_ice") => 0.98,
        Some("blue_ice") => 0.989,
        _ => 0.6,
    }
}

#[cfg(test)]
mod tests {
    use super::super::java_block::state;
    use super::*;

    fn id(block: &str, properties: &[(&str, &str)]) -> i32 {
        state(block, properties).java_id()
    }

    #[test]
    fn fluids_have_their_level_and_height() {
        assert_eq!(get_water_level(id("water", &[("level", "3")])), Some(3));
        assert_eq!(get_water_level(id("lava", &[("level", "3")])), None);
        assert_eq!(get_lava_level(id("lava", &[("level", "5")])), Some(5));
        assert_eq!(get_water_height(id("water", &[("level", "0")])), 1.0 - 1.0 / 9.0);
        assert_eq!(get_water_height(id("water", &[("level", "3")])), 1.0 - 4.0 / 9.0);
        assert_eq!(get_water_height(id("water", &[("level", "8")])), 1.0);
        assert_eq!(get_lava_height(id("lava", &[("level", "5")])), 1.0 - 6.0 / 9.0);
        assert_eq!(get_water_height(id("stone", &[])), -1.0);
        assert_eq!(get_lava_height(id("stone", &[])), -1.0);
        assert_eq!(get_water_height(1_000_000), -1.0);
    }

    #[test]
    fn waterlogged_blocks_hold_a_source() {
        let slab = |value| id("oak_slab", &[("waterlogged", value)]);
        assert!(is_waterlogged(slab("true")));
        assert!(!is_waterlogged(slab("false")));
        assert!(is_waterlogged(id("kelp", &[])));
        assert!(is_waterlogged(id("bubble_column", &[])));
        assert!(!is_waterlogged(id("water", &[])));
        assert_eq!(get_water_level(slab("true")), None);
        assert_eq!(get_water_height(slab("true")), 1.0 - 1.0 / 9.0);
    }

    #[test]
    fn pistons_move_what_java_lets_them_move() {
        let moves = |block, properties: &[(&str, &str)]| {
            let state = id(block, properties);
            (can_piston_move_block(state, true), can_piston_move_block(state, false))
        };
        assert_eq!(moves("air", &[]), (true, true));
        assert_eq!(moves("stone", &[]), (true, true));
        assert_eq!(moves("red_glazed_terracotta", &[]), (true, false));
        assert_eq!(moves("piston", &[("extended", "false")]), (true, true));
        assert_eq!(moves("sticky_piston", &[("extended", "true")]), (false, false));
        for immovable in
            ["obsidian", "respawn_anchor", "bedrock", "moving_piston", "chest", "oak_sapling", "piston_head"]
        {
            assert_eq!(moves(immovable, &[]), (false, false), "{immovable}");
        }
        assert!(can_piston_destroy_block(id("oak_sapling", &[])));
        assert!(!can_piston_destroy_block(id("obsidian", &[])));
    }

    #[test]
    fn slime_and_honey_stick_to_everything_but_each_other() {
        let [slime, honey, stone] = ["slime_block", "honey_block", "stone"].map(|it| id(it, &[]));
        assert!(is_block_attached(slime, stone));
        assert!(is_block_attached(stone, honey));
        assert!(is_block_attached(slime, slime));
        assert!(!is_block_attached(slime, honey));
        assert!(!is_block_attached(stone, stone));
    }

    #[test]
    fn ice_is_slippery() {
        let slipperiness = |block| get_slipperiness(id(block, &[]));
        assert_eq!(slipperiness("packed_ice"), 0.98);
        assert_eq!(slipperiness("blue_ice"), 0.989);
        assert_eq!(slipperiness("slime_block"), 0.8);
        assert_eq!(slipperiness("frosted_ice"), 0.6);
    }
}
