//! Block utility functions
//!
//! Ported from: org/geysermc/geyser/util/BlockUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/BlockUtils.java
//!
//! Utilities for block mining calculations, position manipulation,
//! and identifier parsing.

/// Direction enumeration for block faces
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Direction {
    /// Create from ordinal (matches Java Direction.ordinal())
    pub fn from_ordinal(ordinal: i32) -> Option<Self> {
        match ordinal {
            0 => Some(Direction::Down),
            1 => Some(Direction::Up),
            2 => Some(Direction::North),
            3 => Some(Direction::South),
            4 => Some(Direction::West),
            5 => Some(Direction::East),
            _ => None,
        }
    }

    /// Get ordinal value
    pub fn ordinal(&self) -> i32 {
        match self {
            Direction::Down => 0,
            Direction::Up => 1,
            Direction::North => 2,
            Direction::South => 3,
            Direction::West => 4,
            Direction::East => 5,
        }
    }

    /// Get the opposite direction
    pub fn opposite(&self) -> Self {
        match self {
            Direction::Down => Direction::Up,
            Direction::Up => Direction::Down,
            Direction::North => Direction::South,
            Direction::South => Direction::North,
            Direction::West => Direction::East,
            Direction::East => Direction::West,
        }
    }

    /// Check if this is a horizontal direction
    pub fn is_horizontal(&self) -> bool {
        matches!(
            self,
            Direction::North | Direction::South | Direction::East | Direction::West
        )
    }

    /// Check if this is a vertical direction
    pub fn is_vertical(&self) -> bool {
        matches!(self, Direction::Up | Direction::Down)
    }
}

/// Block position with integer coordinates
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    /// Create a new block position
    pub fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// Get position with direction offset applied
    pub fn offset(&self, direction: Direction) -> Self {
        match direction {
            Direction::Down => Self::new(self.x, self.y - 1, self.z),
            Direction::Up => Self::new(self.x, self.y + 1, self.z),
            Direction::North => Self::new(self.x, self.y, self.z - 1),
            Direction::South => Self::new(self.x, self.y, self.z + 1),
            Direction::West => Self::new(self.x - 1, self.y, self.z),
            Direction::East => Self::new(self.x + 1, self.y, self.z),
        }
    }

    /// Add offset
    pub fn add(&self, x: i32, y: i32, z: i32) -> Self {
        Self::new(self.x + x, self.y + y, self.z + z)
    }

    /// Subtract offset
    pub fn sub(&self, x: i32, y: i32, z: i32) -> Self {
        Self::new(self.x - x, self.y - y, self.z - z)
    }

    /// Convert to float coordinates
    pub fn to_float(&self) -> (f32, f32, f32) {
        (self.x as f32, self.y as f32, self.z as f32)
    }
}

impl From<(i32, i32, i32)> for BlockPos {
    fn from((x, y, z): (i32, i32, i32)) -> Self {
        Self::new(x, y, z)
    }
}

/// Get the block position if placing on a face of another block
///
/// Given a position, return the position if a block were located on the specified block face.
pub fn get_block_position_on_face(pos: BlockPos, face: Direction) -> BlockPos {
    pos.offset(face)
}

/// Extract the clean block identifier from a full Java identifier
///
/// Takes in a complete Java block state identifier and outputs just the block ID
/// without the states.
///
/// # Examples
/// ```
/// use geyserite_core::util::block_utils::get_clean_identifier;
/// assert_eq!(get_clean_identifier("minecraft:oak_log[axis=x]"), "minecraft:oak_log");
/// assert_eq!(get_clean_identifier("minecraft:stone"), "minecraft:stone");
/// ```
pub fn get_clean_identifier(full_identifier: &str) -> &str {
    full_identifier
        .find('[')
        .map(|i| &full_identifier[..i])
        .unwrap_or(full_identifier)
}

/// Calculate reciprocal for mining progress
pub fn reciprocal(progress: f64) -> f64 {
    (1.0 / progress).ceil()
}

/// Get mining speed amplification from effect levels
pub fn get_mining_speed_amplification(haste_level: i32, conduit_power_level: i32) -> i32 {
    haste_level.max(conduit_power_level)
}

/// Calculate mining slowdown from mining fatigue effect
pub fn get_mining_fatigue_slowdown(fatigue_level: i32) -> f32 {
    match fatigue_level {
        0 => 1.0,
        1 => 0.3,
        2 => 0.09,
        3 => 0.0027,
        _ => 8.1e-4,
    }
}

/// Calculate mining progress per tick
///
/// Returns the mining progress added by mining the block in a single tick
pub fn get_block_mining_progress_per_tick(
    destroy_time: f32,
    has_correct_tool: bool,
    destroy_speed: f32,
) -> f32 {
    if destroy_time == -1.0 {
        return 0.0;
    }

    let speed_multiplier = if has_correct_tool { 30 } else { 100 };
    destroy_speed / destroy_time / speed_multiplier as f32
}

/// Whether `stack` is the correct tool to get drops from `block`.
///
/// Ported from: `BlockUtils.hasCorrectTool`.
pub fn has_correct_tool(
    session: &crate::session::GeyserSession,
    block: &crate::level::block::Block,
    stack: &crate::inventory::GeyserItemStack,
) -> bool {
    !block.requires_correct_tool_for_drops() || is_correct_item_for_drops(session, block, stack)
}

/// Ported from: `BlockUtils.isCorrectItemForDrops`.
fn is_correct_item_for_drops(
    session: &crate::session::GeyserSession,
    block: &crate::level::block::Block,
    stack: &crate::inventory::GeyserItemStack,
) -> bool {
    use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};

    let Some(java_identifier) = session
        .item_mappings()
        .get_mapping(stack.java_id())
        .map(|mapping| mapping.java_identifier.clone())
    else {
        return false;
    };
    let component_cache = session.component_cache().read();
    let Some(DataComponentValue::Tool(tool)) =
        stack.get_component(&java_identifier, &component_cache, DataComponentType::Tool)
    else {
        return false;
    };

    for rule in &tool.rules {
        if let Some(correct_for_drops) = rule.correct_for_drops {
            if block.is(session, &rule.blocks) {
                return correct_for_drops;
            }
        }
    }
    false
}

/// Ported from: `BlockUtils.getItemDestroySpeed`.
fn get_item_destroy_speed(
    session: &crate::session::GeyserSession,
    block: &crate::level::block::Block,
    stack: &crate::inventory::GeyserItemStack,
) -> f32 {
    use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};

    let Some(java_identifier) = session
        .item_mappings()
        .get_mapping(stack.java_id())
        .map(|mapping| mapping.java_identifier.clone())
    else {
        return 1.0;
    };
    let component_cache = session.component_cache().read();
    let Some(DataComponentValue::Tool(tool)) =
        stack.get_component(&java_identifier, &component_cache, DataComponentType::Tool)
    else {
        return 1.0;
    };

    for rule in &tool.rules {
        if let Some(speed) = rule.speed {
            if block.is(session, &rule.blocks) {
                return speed;
            }
        }
    }
    tool.default_mining_speed
}

/// Ported from: `BlockUtils.getPlayerDestroySpeed`.
fn get_player_destroy_speed(
    session: &crate::session::GeyserSession,
    block: &crate::level::block::Block,
    item_in_hand: &crate::inventory::GeyserItemStack,
) -> f32 {
    use crate::entity::player::AttributeType;

    let mut destroy_speed = get_item_destroy_speed(session, block, item_in_hand);

    if destroy_speed > 1.0 {
        destroy_speed += session.player_entity().attribute_value(AttributeType::MiningEfficiency);
    }

    let effect_cache = session.effect_cache().read();
    let mining_speed_multiplier = get_mining_speed_amplification(effect_cache.haste(), effect_cache.conduit_power());
    if mining_speed_multiplier > 0 {
        destroy_speed *= 1.0 + mining_speed_multiplier as f32 * 0.2;
    }

    let fatigue = effect_cache.mining_fatigue();
    if fatigue != 0 {
        destroy_speed *= get_mining_fatigue_slowdown(fatigue);
    }
    drop(effect_cache);

    destroy_speed *= session.player_entity().attribute_value(AttributeType::BlockBreakSpeed);
    if crate::level::physics::CollisionManager::is_water_in_eyes(session) {
        destroy_speed *= session.player_entity().attribute_value(AttributeType::SubmergedMiningSpeed);
    }

    if !session.player_entity().base().is_on_ground() {
        destroy_speed /= 5.0;
    }

    destroy_speed
}

/// Returns the mining progress added by mining `block` (held by `session`'s player, using
/// `item_in_hand`) in a single tick.
///
/// Ported from: `BlockUtils.getBlockMiningProgressPerTick(GeyserSession, Block, GeyserItemStack)`.
pub fn calculate_block_mining_progress_per_tick(
    session: &crate::session::GeyserSession,
    block: &crate::level::block::Block,
    item_in_hand: &crate::inventory::GeyserItemStack,
) -> f32 {
    let destroy_speed = get_player_destroy_speed(session, block, item_in_hand);
    let has_correct_tool = has_correct_tool(session, block, item_in_hand);
    get_block_mining_progress_per_tick(block.destroy_time(), has_correct_tool, destroy_speed)
}

/// Java block state ID for air's default state. Matches `Block.JAVA_AIR_ID`
/// (`org/geysermc/geyser/level/block/type/Block.java`) - air is always registered first, so its
/// default state is global palette ID `0`.
pub const JAVA_AIR_STATE_ID: i32 = 0;

/// Resolves a Java block state ID to its registered `Block` (hardness/tool-rule data), via the
/// state's clean Java identifier. Ported from: `BlockState.block()`.
pub fn resolve_block(java_state_id: i32) -> Option<crate::level::block::Block> {
    let identifier = crate::registry::BlockRegistryPopulator::java_identifier_for_state(java_state_id)?;
    crate::level::block::blocks::get_block(&identifier)
}

/// Whether the block state at `java_state_id` matches a single `CanBreak`/`CanPlaceOn`
/// `BlockPredicate` (the `blocks` `HolderSet` refinement).
///
/// Ported from: `BlockUtils.blockMatchesPredicate`. That method also refines by `properties`
/// (`AdventureModePredicate.PropertyMatcher`, keyed against `state.block().propertyKeys()`) -
/// this port does not model Java's per-block vanilla `Property<T>` schema (a separate, large
/// subsystem: ~100 property definitions plus per-block-state value decoding), so a predicate's
/// `properties` refinement is not evaluated here; only its `blocks` check is. A predicate that
/// Java would reject purely on a property mismatch is therefore treated as matching by this
/// port - the same, deliberately narrower scope already accepted for `nbt`/`data_components` (see
/// `geyserite_protocol_java::data::component::BlockPredicate`'s doc comment).
pub fn block_matches_predicate(
    session: &crate::session::GeyserSession,
    java_state_id: i32,
    predicate: &geyserite_protocol_java::data::component::BlockPredicate,
) -> bool {
    if let Some(blocks) = &predicate.blocks {
        let Some(block) = resolve_block(java_state_id) else {
            return false;
        };
        if !block.is(session, blocks) {
            return false;
        }
    }
    true
}

/// Send the directional block-breaking particle burst. Ported from:
/// `BlockUtils.spawnBlockBreakParticles`.
pub fn spawn_block_break_particles(
    session: &crate::session::GeyserSession,
    direction: Direction,
    position: BlockPos,
    java_block_state: i32,
) {
    use bedrock_protocol_rs::packet::{level_events, LevelEventPacket};
    use bedrock_protocol_rs::types::Vector3f;

    let event_type = match direction {
        Direction::Up => level_events::PARTICLE_BREAK_BLOCK_UP,
        Direction::Down => level_events::PARTICLE_BREAK_BLOCK_DOWN,
        Direction::North => level_events::PARTICLE_BREAK_BLOCK_NORTH,
        Direction::East => level_events::PARTICLE_BREAK_BLOCK_EAST,
        Direction::South => level_events::PARTICLE_BREAK_BLOCK_SOUTH,
        Direction::West => level_events::PARTICLE_BREAK_BLOCK_WEST,
    };
    let (x, y, z) = position.to_float();
    let runtime_id = session.get_bedrock_block(java_block_state).runtime_id;
    let packet = LevelEventPacket::new(event_type, Vector3f::new(x, y, z), runtime_id);
    session.send_packet(&packet);
}

/// Ported from: `BlockUtils.sendBedrockStopBlockBreak`.
pub fn send_bedrock_stop_block_break(session: &crate::session::GeyserSession, position: BlockPos) {
    use bedrock_protocol_rs::packet::{level_events, LevelEventPacket};
    use bedrock_protocol_rs::types::Vector3f;

    let (x, y, z) = position.to_float();
    let packet = LevelEventPacket::new(level_events::BLOCK_STOP_BREAK, Vector3f::new(x, y, z), 0);
    session.send_packet(&packet);
}

/// Ported from: `BlockUtils.sendBedrockBlockDestroy`.
pub fn send_bedrock_block_destroy(session: &crate::session::GeyserSession, position: BlockPos, java_block_state: i32) {
    use bedrock_protocol_rs::packet::{level_events, LevelEventPacket};
    use bedrock_protocol_rs::types::Vector3f;

    let (x, y, z) = position.to_float();
    let runtime_id = session.get_bedrock_block(java_block_state).runtime_id;
    let packet = LevelEventPacket::new(level_events::PARTICLE_DESTROY_BLOCK, Vector3f::new(x, y, z), runtime_id);
    session.send_packet(&packet);
}

/// Restores the Bedrock client's view of a block (and its waterlogged layer) to match the real
/// Java block state, then re-syncs the given hotbar slot to correct any "missing item" ghosting
/// from a rejected speculative action.
///
/// Ported from: `BlockUtils.restoreCorrectBlockAndItem`.
pub fn restore_correct_block_and_item(
    session: &crate::session::GeyserSession,
    position: BlockPos,
    java_block_state: i32,
    hotbar_slot: i32,
) {
    use bedrock_protocol_rs::packet::UpdateBlockPacket;

    // Java additionally substitutes a custom skull's `BlockDefinition` (a resource-pack-driven
    // per-skull-texture custom block) here when one is registered for this position
    // (`SkullCache.Skull.getBlockDefinition()`). This crate's `session::cache::skull_cache`
    // tracks only the Java block state per skull, not a Bedrock custom-block override, so that
    // substitution has no equivalent to perform yet (a narrower, separate pre-existing gap -
    // custom skull textures-as-blocks - not introduced by this port).
    let runtime_id = session.get_bedrock_block(java_block_state).runtime_id as u32;

    let update_packet = UpdateBlockPacket::new(position.x, position.y, position.z, runtime_id);
    session.send_packet(&update_packet);

    let is_waterlogged = crate::registry::BlockRegistries::waterlogged_states()
        .get(&java_block_state)
        .unwrap_or(false);
    let water_runtime_id = session.block_mappings().map_or(0, |mappings| {
        if is_waterlogged {
            mappings.bedrock_water_id
        } else {
            mappings.bedrock_air.runtime_id
        }
    }) as u32;
    let update_water_packet = UpdateBlockPacket::waterlog(position.x, position.y, position.z, water_runtime_id);
    session.send_packet(&update_water_packet);

    // Reset the item in hand to prevent "missing" blocks.
    let offset = session.player_inventory().read().offset_for_hotbar(hotbar_slot as usize);
    if let Some(holder) = session.get_inventory(0) {
        holder.update_slot(session, offset);
    }
}

/// Ported from: `BlockUtils.restoreCorrectBlock(session, Vector3i, BlockState)` - restores using
/// the player's currently held hotbar slot.
pub fn restore_correct_block(session: &crate::session::GeyserSession, position: BlockPos, java_block_state: i32) {
    let slot = session.held_item_slot();
    restore_correct_block_and_item(session, position, java_block_state, slot);
}

/// Ported from: `BlockUtils.stopBreakAndRestoreBlock`.
pub fn stop_break_and_restore_block(session: &crate::session::GeyserSession, position: BlockPos, java_block_state: i32) {
    send_bedrock_stop_block_break(session, position);
    restore_correct_block(session, position, java_block_state);
}

/// BlockUtils struct for Java-style static method access
pub struct BlockUtils;

impl BlockUtils {
    /// Get collision for a Java block state ID
    ///
    /// Returns None if the block has no collision (air, passthrough blocks)
    pub fn get_collision(block_id: i32) -> Option<crate::translator::collision::block_collision::BlockCollision> {
        crate::registry::BlockRegistries::get_collision(block_id)
    }

    pub fn get_block_position_on_face(pos: BlockPos, face: Direction) -> BlockPos {
        get_block_position_on_face(pos, face)
    }

    pub fn get_clean_identifier(full_identifier: &str) -> &str {
        get_clean_identifier(full_identifier)
    }

    pub fn reciprocal(progress: f64) -> f64 {
        reciprocal(progress)
    }

    pub fn get_mining_speed_amplification(haste_level: i32, conduit_power_level: i32) -> i32 {
        get_mining_speed_amplification(haste_level, conduit_power_level)
    }

    pub fn get_mining_fatigue_slowdown(fatigue_level: i32) -> f32 {
        get_mining_fatigue_slowdown(fatigue_level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_direction() {
        assert_eq!(Direction::from_ordinal(0), Some(Direction::Down));
        assert_eq!(Direction::from_ordinal(5), Some(Direction::East));
        assert_eq!(Direction::from_ordinal(6), None);
    }

    #[test]
    fn test_direction_opposite() {
        assert_eq!(Direction::Up.opposite(), Direction::Down);
        assert_eq!(Direction::North.opposite(), Direction::South);
    }

    #[test]
    fn test_block_pos() {
        let pos = BlockPos::new(10, 64, -20);
        assert_eq!(pos.offset(Direction::Up), BlockPos::new(10, 65, -20));
        assert_eq!(pos.offset(Direction::North), BlockPos::new(10, 64, -21));
    }

    #[test]
    fn test_clean_identifier() {
        assert_eq!(
            get_clean_identifier("minecraft:oak_log[axis=x]"),
            "minecraft:oak_log"
        );
        assert_eq!(
            get_clean_identifier("minecraft:stone_brick_wall[east=low,north=tall]"),
            "minecraft:stone_brick_wall"
        );
        assert_eq!(get_clean_identifier("minecraft:stone"), "minecraft:stone");
    }

    #[test]
    fn test_mining_fatigue() {
        assert!((get_mining_fatigue_slowdown(0) - 1.0).abs() < f32::EPSILON);
        assert!((get_mining_fatigue_slowdown(1) - 0.3).abs() < f32::EPSILON);
    }
}
