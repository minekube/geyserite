//! Chests and everything that looks like one
//!
//! Ported from: org/geysermc/geyser/translator/inventory/chest/ChestInventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/chest/SingleChestInventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/chest/DoubleChestInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/inventory/chest

use std::collections::HashMap;

use bedrock_protocol_rs::packet::{ContainerClosePacket, ContainerType, UpdateBlockPacket};

use super::base::{InventoryTranslator, Placement, SlotTranslator};
use super::block::{storage_slots, BlockTranslator};
use crate::inventory::holder::block::{
    block_at, block_identifier, block_state_id, clicked_block, find_available_world_space,
    show_block, BlockPos,
};
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::{BedrockContainerSlot, ContainerSlotType, InventoryHolder};
use crate::level::block::property::ChestType;
use crate::level::physics::{Axis, Direction};
use crate::registry::BlockRegistries;
use crate::session::GeyserSession;
use crate::util::block_entity_utils::update_block_entity;

const DEFAULT_STATE: &str = "minecraft:chest[facing=north,type=single,waterlogged=false]";
const ROW: i32 = 9;

fn chest_holder() -> BlockInventoryHolder {
    BlockInventoryHolder::new(
        DEFAULT_STATE,
        ContainerType::Container,
        // There are no double ender chests or barrels
        &["minecraft:ender_chest", "minecraft:barrel"],
    )
    .with_block_check(is_single_chest)
}

/// Bedrock only knows chests with 27 or 54 slots
fn updater(rows: i32) -> Updater {
    Updater::Chest { padded_size: if rows <= 3 { 27 } else { 54 } }
}

/// Whether an item would be placed in, or come from, the slots Java doesn't have
fn is_outside(placement: &Placement, size: i32) -> bool {
    let outside = |container, slot: Option<i32>| {
        matches!(container, ContainerSlotType::LevelEntity | ContainerSlotType::Barrel)
            && slot.is_some_and(|slot| slot >= size)
    };
    outside(placement.source, placement.source_slot)
        || outside(placement.destination, placement.destination_slot)
}

pub struct SingleChestTranslator(BlockTranslator);

/// For up to three rows
pub fn single(rows: i32) -> SingleChestTranslator {
    SingleChestTranslator(BlockTranslator {
        closes_with_packet: true,
        ..BlockTranslator::new(
            chest_holder(),
            updater(rows),
            storage_slots(ContainerSlotType::LevelEntity, rows * ROW),
        )
    })
}

impl SlotTranslator for SingleChestTranslator {
    fn size(&self) -> i32 {
        self.0.size()
    }
    fn own_slots(&self) -> &[BedrockContainerSlot] {
        self.0.own_slots()
    }
    fn rejects_item_place(&self, placement: &Placement) -> bool {
        is_outside(placement, self.size())
    }
}

impl InventoryTranslator for SingleChestTranslator {
    fn updater(&self) -> Updater {
        self.0.updater
    }
    fn block_holder(&self) -> Option<&BlockInventoryHolder> {
        self.0.block_holder()
    }
    fn closes_with_packet(&self) -> bool {
        true
    }
}

fn is_single_chest(session: &GeyserSession, (x, y, z): BlockPos, identifier: &str, state: i32) -> bool {
    if BlockRegistries::chest_type().get(&state) != Some(ChestType::Single) {
        return false;
    }
    let Some(facing) = BlockRegistries::chest_horizontal_facing().get(&state) else {
        return false;
    };
    // On 1.21.110 and above the client likes to merge single chests next to each other, even
    // when we tell the client not to. So, check for chests left and right of this chest. If
    // there is a chest facing the same way, there is a chance the client has merged them, and we
    // can't use this block.
    !directions_beside(facing).into_iter().any(|direction| {
        let offset = direction.unit_vector();
        let neighbor = block_at(session, (x + offset.x, y + offset.y, z + offset.z));
        block_identifier(neighbor).as_deref() == Some(identifier)
            && BlockRegistries::chest_horizontal_facing().get(&neighbor) == Some(facing)
    })
}

fn directions_beside(facing: Direction) -> [Direction; 2] {
    if facing.axis() == Axis::X {
        [Direction::South, Direction::North]
    } else {
        [Direction::West, Direction::East]
    }
}

pub struct DoubleChestTranslator {
    block: BlockInventoryHolder,
    updater: Updater,
    slots: Vec<BedrockContainerSlot>,
}

/// For four to six rows
pub fn double(rows: i32) -> DoubleChestTranslator {
    DoubleChestTranslator {
        block: chest_holder(),
        updater: updater(rows),
        slots: storage_slots(ContainerSlotType::LevelEntity, rows * ROW),
    }
}

impl SlotTranslator for DoubleChestTranslator {
    fn size(&self) -> i32 {
        self.slots.len() as i32
    }
    fn own_slots(&self) -> &[BedrockContainerSlot] {
        &self.slots
    }
    fn rejects_item_place(&self, placement: &Placement) -> bool {
        is_outside(placement, self.size())
    }
}

impl InventoryTranslator for DoubleChestTranslator {
    fn updater(&self) -> Updater {
        self.updater
    }

    fn block_holder(&self) -> Option<&BlockInventoryHolder> {
        Some(&self.block)
    }

    fn prepare_inventory(&self, session: &GeyserSession, holder: &InventoryHolder) -> bool {
        if use_real_block(session, holder) {
            return true;
        }
        let Some(position) = find_available_world_space(session) else {
            return false;
        };
        let pair = beside(position);
        let state = block_state_id(DEFAULT_STATE);

        let mut inventory = holder.inventory_mut();
        for (position, pair, leads) in [(position, pair, false), (pair, position, true)] {
            show_block(session, position, state);
            let tag = chest_tag(position, inventory.title(), (pair.0, pair.2), Some(leads));
            update_block_entity(session, &tag, position);
        }
        inventory.set_holder_position(position);
        log_double_chest_prepare(position, inventory.title().len());
        true
    }

    fn close_inventory(&self, session: &GeyserSession, holder: &InventoryHolder, _: bool) {
        let inventory = holder.inventory();
        // No need to reset a block since we didn't change any blocks. But send a container close
        // packet because we aren't destroying the original.
        if inventory.is_displayed() {
            session.send_packet(&ContainerClosePacket::server_close_with_type(
                inventory.bedrock_id() as i8,
                ContainerType::Container,
            ));
        }
        if !inventory.is_using_real_block() {
            let position = inventory.holder_position();
            for position in [position, beside(position)] {
                let block = session.bedrock_block_id(block_at(session, position));
                let (x, y, z) = position;
                session.send_packet(&UpdateBlockPacket::new(x, y, z, block));
            }
        }
    }
}

/// Fake double chests always extend to the east
fn beside((x, y, z): BlockPos) -> BlockPos {
    (x + 1, y, z)
}

/// See [`BlockInventoryHolder`]: same concept there, except that this is about a specific state
fn use_real_block(session: &GeyserSession, holder: &InventoryHolder) -> bool {
    let Some((position, state)) = clicked_block(session) else {
        return false;
    };
    let chest_type = BlockRegistries::chest_type().get(&state);
    let facing = BlockRegistries::chest_horizontal_facing().get(&state);
    let (Some(chest_type), Some(facing)) = (chest_type, facing) else {
        return false;
    };
    if chest_type == ChestType::Single {
        return false;
    }

    let mut inventory = holder.inventory_mut();
    inventory.set_holder_position(position);
    inventory.use_real_block("minecraft:chest");
    let is_left = chest_type == ChestType::Left;
    let pair = pair_position(position.0, position.2, facing, is_left);
    let tag = chest_tag(position, inventory.title(), pair, (!is_left).then_some(true));
    update_block_entity(session, &tag, position);
    true
}

/// The tag of one half of a double chest. `leads` is only set if it matters which one it is.
fn chest_tag(
    (x, y, z): BlockPos,
    title: &str,
    (pair_x, pair_z): (i32, i32),
    leads: Option<bool>,
) -> nbtx::Value {
    let int = nbtx::Value::Int;
    let mut tag = HashMap::from([
        ("id".to_string(), nbtx::Value::String("Chest".to_string())),
        ("x".to_string(), int(x)),
        ("y".to_string(), int(y)),
        ("z".to_string(), int(z)),
        ("pairx".to_string(), int(pair_x)),
        ("pairz".to_string(), int(pair_z)),
        ("CustomName".to_string(), nbtx::Value::String(title.to_string())),
    ]);
    if let Some(leads) = leads {
        tag.insert("pairlead".to_string(), nbtx::Value::Byte(i8::from(leads)));
    }
    nbtx::Value::Compound(tag)
}

/// Where the other half of a double chest is.
///
/// Ported from: `DoubleChestBlockEntityTranslator.translateChestValue`
fn pair_position(x: i32, z: i32, facing: Direction, is_left: bool) -> (i32, i32) {
    let offset = if is_left { 1 } else { -1 };
    match facing {
        Direction::East => (x, z + offset),
        Direction::South => (x - offset, z),
        Direction::West => (x, z - offset),
        Direction::North => (x + offset, z),
        Direction::Up | Direction::Down => (x, z),
    }
}

/// Inventory titles are free-form components and must not be rendered in diagnostics.
pub(crate) fn log_double_chest_prepare(position: BlockPos, title_len: usize) {
    tracing::debug!("Fake double chest at {position:?} (title_len={title_len})");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_other_half_depends_on_where_the_chest_faces() {
        let left = |facing| pair_position(5, 10, facing, true);
        let right = |facing| pair_position(5, 10, facing, false);
        assert_eq!((left(Direction::East), right(Direction::East)), ((5, 11), (5, 9)));
        assert_eq!((left(Direction::West), right(Direction::West)), ((5, 9), (5, 11)));
        assert_eq!((left(Direction::South), right(Direction::South)), ((4, 10), (6, 10)));
        assert_eq!((left(Direction::North), right(Direction::North)), ((6, 10), (4, 10)));
    }

    #[test]
    fn items_stay_out_of_slots_that_java_lacks() {
        let place = |destination, slot| Placement {
            source: ContainerSlotType::Cursor,
            source_slot: None,
            destination,
            destination_slot: Some(slot),
            item: None,
        };
        let chest = single(1);
        assert!(!chest.rejects_item_place(&place(ContainerSlotType::LevelEntity, 8)));
        assert!(chest.rejects_item_place(&place(ContainerSlotType::LevelEntity, 9)));
        assert!(chest.rejects_item_place(&place(ContainerSlotType::Barrel, 26)));
        assert!(!chest.rejects_item_place(&place(ContainerSlotType::Inventory, 30)));
    }

    #[test]
    fn neighbors_are_searched_beside_the_chest() {
        assert_eq!(directions_beside(Direction::East), [Direction::South, Direction::North]);
        assert_eq!(directions_beside(Direction::North), [Direction::West, Direction::East]);
    }
}
