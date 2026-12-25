//! The blocks that Bedrock needs before it shows the inventory in them
//!
//! Ported from: org/geysermc/geyser/inventory/holder/BlockInventoryHolder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/holder/BlockInventoryHolder.java
//!
//! A real block is used if the player just clicked one. Otherwise a fake one is shown near the
//! player as long as the inventory is open.

use std::collections::HashMap;

use bedrock_protocol_rs::packet::{
    ContainerClosePacket, ContainerOpenPacket, ContainerType, UpdateBlockPacket,
};

use crate::inventory::{Inventory, InventoryHolder};
use crate::level::block::{BlockClass, BlockState, JavaBlock};
use crate::registry::populator::CustomBlockRegistryPopulator;
use crate::registry::BlockRegistries;
use crate::session::GeyserSession;
use crate::util::block_entity_utils::update_block_entity;

pub type BlockPos = (i32, i32, i32);

/// Whether a block can hold the inventory, given its position, its identifier and its state
pub type BlockCheck = fn(&GeyserSession, BlockPos, &str, i32) -> bool;

pub struct BlockInventoryHolder {
    /// The Java block state that is shown as a fake block
    default_state: &'static str,
    container_type: ContainerType,
    /// Java identifiers of the blocks whose inventory this is
    valid_blocks: &'static [&'static str],
    valid_block: Option<BlockCheck>,
    /// Without a real block there is no inventory
    real_block_only: bool,
}

/// The Java identifier of a block state, without its properties
pub fn block_identifier(state: i32) -> Option<String> {
    BlockState::from_java_id(state).block().map(JavaBlock::identifier)
}

/// The state id of a full state identifier such as `minecraft:hopper[enabled=true,facing=down]`
pub fn block_state_id(identifier: &str) -> i32 {
    BlockRegistries::java_block_state_identifier_to_id()
        .get()
        .and_then(|states| states.get(identifier).copied())
        .unwrap_or_else(|| {
            tracing::error!("Unknown block state {identifier}");
            0
        })
}

pub fn block_at(session: &GeyserSession, (x, y, z): BlockPos) -> i32 {
    session.chunk_cache().read().get_block_at(x, y, z)
}

/// Shows a Java block state at the position, whether it is there or not
pub fn show_block(session: &GeyserSession, (x, y, z): BlockPos, state: i32) {
    let block = session.bedrock_block_id(state);
    session.send_packet(&UpdateBlockPacket::with_flag_all_priority(x, y, z, block));
}

/// The block the player last clicked, unless they moved away from it or it looks like another
pub fn clicked_block(session: &GeyserSession) -> Option<(BlockPos, i32)> {
    let last = session.last_interaction_player_position();
    let current = session.player_entity().base().position();
    if !is_within_interaction_range((current.x, current.y, current.z), last) {
        return None;
    }
    usable_block(session)
}

fn usable_block(session: &GeyserSession) -> Option<(BlockPos, i32)> {
    let position = session.last_interaction_block_position();
    let state = block_at(session, position);
    (!CustomBlockRegistryPopulator::has_vanilla_state_override(state)).then_some((position, state))
}

fn is_within_interaction_range(current: (f32, f32, f32), last: (f32, f32, f32)) -> bool {
    let square = |a: f32, b: f32| f64::from(a - b).powi(2);
    square(current.0, last.0) + square(current.1, last.1) + square(current.2, last.2) < 4.0
}

/// The position of the player's head, as blocks are counted
pub fn player_block_position(session: &GeyserSession) -> BlockPos {
    let position = session.player_entity().bedrock_position(session);
    (position.x.floor() as i32, position.y.floor() as i32, position.z.floor() as i32)
}

/// Finds a usable block space in the world to place a fake inventory block
///
/// Ported from: `InventoryUtils.findAvailableWorldSpace`
pub fn find_available_world_space(session: &GeyserSession) -> Option<BlockPos> {
    let (min_y, max_y) = {
        let chunks = session.chunk_cache().read();
        (chunks.min_y(), chunks.min_y() + chunks.height_y())
    };
    let player = player_block_position(session);
    choose_world_space(player, min_y, max_y, |position| {
        // Block entities require more data to be restored, so avoid these positions
        !block_identifier(block_at(session, position)).is_some_and(|block| has_block_entity(&block))
    })
}

fn choose_world_space(
    (x, y, z): BlockPos,
    min_y: i32,
    max_y: i32,
    usable: impl Fn(BlockPos) -> bool,
) -> Option<BlockPos> {
    let above = (x, y + 1, z);
    if above.1 < min_y {
        return None;
    }
    [above, (x, y - 3, z)].into_iter().find(|position| position.1 < max_y && usable(*position))
}

/// Whether Java stores more than the state of this block
///
/// Ported from: the `setBlockEntity` calls in org/geysermc/geyser/level/block/Blocks.java
fn has_block_entity(identifier: &str) -> bool {
    const FAMILIES: [&str; 9] = [
        "_sign", "_banner", "_shelf", "shulker_box", "_skull", "_golem_statue", "command_block",
        "chest", "sculk_sensor",
    ];
    const SINGLE: [&str; 48] = [
        "suspicious_sand", "suspicious_gravel", "dispenser", "moving_piston", "chiseled_bookshelf",
        "spawner", "creaking_heart", "furnace", "jukebox", "enchanting_table", "brewing_stand",
        "end_portal", "beacon", "zombie_head", "zombie_wall_head", "player_head", "player_wall_head",
        "creeper_head", "creeper_wall_head", "dragon_head", "dragon_wall_head", "piglin_head",
        "piglin_wall_head", "comparator", "daylight_detector", "hopper", "dropper", "end_gateway",
        "conduit", "barrel", "smoker", "blast_furnace", "lectern", "bell", "campfire",
        "soul_campfire", "structure_block", "jigsaw", "test_block", "test_instance_block",
        "bee_nest", "beehive", "potent_sulfur", "sculk_catalyst", "sculk_shrieker",
        "decorated_pot", "crafter", "trial_spawner",
    ];
    let name = identifier.strip_prefix("minecraft:").unwrap_or(identifier);
    name == "vault" || SINGLE.contains(&name) || FAMILIES.iter().any(|family| name.ends_with(family))
}

/// The tag that gives a block the title of its inventory
fn custom_name_tag((x, y, z): BlockPos, title: &str, state: i32) -> nbtx::Value {
    let mut tag = HashMap::from([
        ("x".to_string(), nbtx::Value::Int(x)),
        ("y".to_string(), nbtx::Value::Int(y)),
        ("z".to_string(), nbtx::Value::Int(z)),
        ("CustomName".to_string(), nbtx::Value::String(title.to_string())),
    ]);
    // Don't reset the direction of shulker boxes
    let state = BlockState::from_java_id(state);
    let is_shulker_box = state.block().is_some_and(|block| block.class() == BlockClass::ShulkerBoxBlock);
    if let Some(facing) = state.facing().filter(|_| is_shulker_box) {
        tag.insert("facing".to_string(), nbtx::Value::Byte(facing as i8));
    }
    nbtx::Value::Compound(tag)
}

impl BlockInventoryHolder {
    pub const fn new(
        default_state: &'static str,
        container_type: ContainerType,
        valid_blocks: &'static [&'static str],
    ) -> Self {
        Self { default_state, container_type, valid_blocks, valid_block: None, real_block_only: false }
    }

    /// Accepts real blocks by more than their identifier
    pub const fn with_block_check(mut self, check: BlockCheck) -> Self {
        self.valid_block = Some(check);
        self
    }

    /// For inventories that can't be shown anywhere but in the real block
    pub const fn real_block_only(mut self) -> Self {
        self.real_block_only = true;
        self
    }

    /// If the type is incorrect, the client refuses to open a real block
    fn container_type(&self, inventory: &Inventory) -> ContainerType {
        if self.container_type == ContainerType::Dispenser && inventory.is_dropper() {
            ContainerType::Dropper
        } else {
            self.container_type
        }
    }

    pub fn default_state(&self) -> &'static str {
        self.default_state
    }

    /// Whether the previous inventory of the same type, size and title can stay as it is.
    ///
    /// Real blocks could be used again, but some plugins open the same menu several times with
    /// another title. Those have to be opened anew for the title to appear, and the delay of a
    /// virtual block hides the first one.
    pub fn can_reuse_container(&self, session: &GeyserSession, previous: &Inventory) -> bool {
        !previous.is_using_real_block()
            && find_available_world_space(session) == Some(previous.holder_position())
    }

    /// Returns false if there is no place for the inventory
    pub fn prepare_inventory(&self, session: &GeyserSession, holder: &InventoryHolder) -> bool {
        if self.use_real_block(session, holder) {
            return true;
        }
        if self.real_block_only {
            return false;
        }
        let Some(position) = find_available_world_space(session) else {
            return false;
        };
        let state = block_state_id(self.default_state);
        show_block(session, position, state);

        let mut inventory = holder.inventory_mut();
        inventory.set_holder_position(position);
        log_fake_block_inventory(position, inventory.title().len());
        update_block_entity(session, &custom_name_tag(position, inventory.title(), state), position);
        true
    }

    fn use_real_block(&self, session: &GeyserSession, holder: &InventoryHolder) -> bool {
        // Since there is no virtual inventory to fall back to, make opening the real one easier
        let block = if self.real_block_only { usable_block(session) } else { clicked_block(session) };
        let Some((position, state)) = block else {
            return false;
        };
        let Some(identifier) = block_identifier(state) else {
            return false;
        };
        if !self.is_valid_block(session, position, &identifier, state) {
            return false;
        }

        let mut inventory = holder.inventory_mut();
        inventory.set_holder_position(position);
        inventory.use_real_block(&identifier);
        update_block_entity(session, &custom_name_tag(position, inventory.title(), state), position);
        true
    }

    fn is_valid_block(&self, session: &GeyserSession, position: BlockPos, identifier: &str, state: i32) -> bool {
        self.valid_blocks.contains(&identifier)
            || self.valid_block.is_some_and(|check| check(session, position, identifier, state))
    }

    pub fn open_inventory(&self, session: &GeyserSession, holder: &InventoryHolder) {
        let inventory = holder.inventory();
        let (x, y, z) = inventory.holder_position();
        session.send_packet(&ContainerOpenPacket {
            id: inventory.bedrock_id() as i8,
            container_type: self.container_type(&inventory),
            block_position_x: x,
            block_position_y: y,
            block_position_z: z,
            unique_entity_id: inventory.holder_id(),
        });
    }

    /// Closes the window, and shows what is really at the position of its block.
    ///
    /// The client ignores the packet for some blocks, so those have to go for a moment.
    pub fn close_inventory(
        &self,
        session: &GeyserSession,
        holder: &InventoryHolder,
        closes_with_packet: bool,
    ) {
        let (id, position, displayed, real_block, lectern, container_type) = {
            let inventory = holder.inventory();
            (
                inventory.bedrock_id() as i8,
                inventory.holder_position(),
                inventory.is_displayed(),
                inventory.is_using_real_block(),
                inventory.is_lectern(),
                self.container_type(&inventory),
            )
        };
        if displayed && !lectern {
            session.send_packet(&ContainerClosePacket::server_close_with_type(id, container_type));

            if real_block {
                if closes_with_packet {
                    // The block doesn't need to be reset since it wasn't changed
                    return;
                }
                let air = session.block_mappings().map_or(0, |mappings| mappings.bedrock_air.runtime_id as u32);
                let (x, y, z) = position;
                session.send_packet(&UpdateBlockPacket::with_flag_all_priority(x, y, z, air));
            }
        }
        show_block(session, position, block_at(session, position));
    }
}

/// Inventory titles are free-form components and must not be rendered in diagnostics.
pub(crate) fn log_fake_block_inventory(position: BlockPos, title_len: usize) {
    tracing::debug!("Fake block for an inventory at {position:?} (title_len={title_len})");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_is_out_of_reach_after_two_steps() {
        let start = (0.0, 64.0, 0.0);
        assert!(is_within_interaction_range(start, start));
        assert!(is_within_interaction_range((1.9, 64.0, 0.0), start));
        assert!(!is_within_interaction_range((2.0, 64.0, 0.0), start));
        assert!(!is_within_interaction_range((1.5, 65.5, 0.0), start));
    }

    #[test]
    fn fake_blocks_go_above_the_player_or_else_below() {
        let everywhere = |_| true;
        assert_eq!(choose_world_space((1, 65, 2), -64, 320, everywhere), Some((1, 66, 2)));
        assert_eq!(
            choose_world_space((1, 65, 2), -64, 320, |position| position.1 != 66),
            Some((1, 62, 2)),
            "a chest above the player can't be replaced"
        );
        assert_eq!(choose_world_space((0, 319, 0), -64, 320, everywhere), Some((0, 316, 0)));
        assert_eq!(choose_world_space((0, 400, 0), -64, 320, everywhere), None);
        assert_eq!(choose_world_space((0, -70, 0), -64, 320, everywhere), None);
        assert_eq!(choose_world_space((0, 65, 0), -64, 320, |_| false), None);
    }

    #[test]
    fn blocks_with_contents_are_not_replaced() {
        for block in [
            "chest", "waxed_oxidized_copper_chest", "oak_hanging_sign", "light_blue_shulker_box",
            "bamboo_shelf", "sculk_sensor", "calibrated_sculk_sensor", "vault", "barrel",
            "repeating_command_block", "wither_skeleton_wall_skull",
        ] {
            assert!(has_block_entity(&format!("minecraft:{block}")), "{block}");
        }
        for block in ["stone", "air", "bookshelf", "crafting_table", "smithing_table", "anvil", "loom"] {
            assert!(!has_block_entity(&format!("minecraft:{block}")), "{block}");
        }
    }
}
