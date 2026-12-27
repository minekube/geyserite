//! Chests and everything that looks like one
//!
//! Ported from: org/geysermc/geyser/translator/inventory/chest/ChestInventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/chest/SingleChestInventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/chest/DoubleChestInventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/chest/JukeboxInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/inventory/chest

use std::collections::HashMap;

use bedrock_protocol_rs::packet::{ContainerClosePacket, ContainerType, UpdateBlockPacket};

use super::base::{InventoryTranslator, Placement, SlotTranslator};
use super::block::{storage_slots, BlockTranslator};
use crate::inventory::holder::block::{
    block_at, block_identifier, block_state_id, clicked_block, find_available_world_space,
    show_fake_block, BlockPos,
};
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::{BedrockContainerSlot, ContainerSlotType, InventoryHolder};
use crate::level::block::BlockClass;
use crate::level::block::BlockState;
use crate::level::physics::{Axis, Direction};
use crate::session::GeyserSession;
use crate::translator::level::block::entity::{bedrock_id, constant_tag, pair_position, BlockEntityType};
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
    fn update_property(&self, session: &GeyserSession, holder: &InventoryHolder, key: i32, value: i32) {
        self.0.update_property(session, holder, key, value);
    }
}

/// The place of the disc that is played, negative for none
const PLAYLIST_POSITION_KEY: i32 = 0;

/// A chest on top of a jukebox, which plays the discs in it
///
/// Ported from: `JukeboxInventoryTranslator`
pub fn jukebox() -> SingleChestTranslator {
    let chest = single(3).0;
    SingleChestTranslator(BlockTranslator { update_property: update_jukebox, ..chest })
}

/// Updates the jukebox below the chest
fn update_jukebox(session: &GeyserSession, holder: &InventoryHolder, key: i32, value: i32) {
    let (is_real, (x, y, z)) = {
        let inventory = holder.inventory();
        (inventory.is_using_real_block(), inventory.holder_position())
    };
    if key != PLAYLIST_POSITION_KEY || !is_real {
        return;
    }
    let jukebox = (x, y - 1, z);
    let mut tag = constant_tag(&bedrock_id(BlockEntityType::Jukebox), jukebox);
    if value >= 0 {
        tag.insert("PlaylistPosition".to_string(), nbtx::Value::Int(value));
    }
    update_block_entity(session, &nbtx::Value::Compound(tag), jukebox);
}

fn is_single_chest(session: &GeyserSession, (x, y, z): BlockPos, identifier: &str, state: i32) -> bool {
    let Some(("single", facing)) = chest_type_and_facing(state) else {
        return false;
    };
    // On 1.21.110 and above the client likes to merge single chests next to each other, even
    // when we tell the client not to. So, check for chests left and right of this chest. If
    // there is a chest facing the same way, there is a chance the client has merged them, and we
    // can't use this block.
    !directions_beside(facing).into_iter().any(|direction| {
        let offset = direction.unit_vector();
        let neighbor = block_at(session, (x + offset.x, y + offset.y, z + offset.z));
        block_identifier(neighbor) == Some(identifier)
            && BlockState::from_java_id(neighbor).facing() == Some(facing)
    })
}

/// `single`, `left` or `right` and where the chest faces, if it is one that can be double
fn chest_type_and_facing(state: i32) -> Option<(&'static str, Direction)> {
    let state = BlockState::from_java_id(state);
    state.block().filter(|block| block.class() == BlockClass::ChestBlock)?;
    Some((state.value("type")?, state.facing()?))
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
            show_fake_block(session, position, state);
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
                session.send_packet(&UpdateBlockPacket::new(x, y, z, block).without_flags());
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
    let Some((half @ ("left" | "right"), facing)) = chest_type_and_facing(state) else {
        return false;
    };

    let mut inventory = holder.inventory_mut();
    inventory.set_holder_position(position);
    inventory.use_real_block("minecraft:chest");
    let is_left = half == "left";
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

/// Inventory titles are free-form components and must not be rendered in diagnostics.
pub(crate) fn log_double_chest_prepare(position: BlockPos, title_len: usize) {
    tracing::debug!("Fake double chest at {position:?} (title_len={title_len})");
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use bedrock_protocol_rs::Connection;

    use super::*;
    use crate::inventory::Inventory;
    use crate::registry::populator::block::mappings_with_blocks;
    use crate::registry::BlockRegistries;
    use crate::translator::inventory::InventoryTranslatorRegistry;

    #[tokio::test]
    async fn a_custom_chest_is_not_shown_for_a_menu_without_a_block() {
        const PROTOCOL: i32 = 9100;
        const CUSTOM: i32 = 8;
        crate::registry::Registries::load();
        let chest = block_state_id(DEFAULT_STATE);
        let mappings = mappings_with_blocks(&[]);
        let vanilla = mappings.get_bedrock_block_id(chest);
        assert_ne!(vanilla, CUSTOM);
        let mappings = mappings.with_overrides((0..=chest).map(|state| (state, CUSTOM)));
        BlockRegistries::blocks().register(PROTOCOL, Arc::new(mappings));
        let translators = Arc::new(InventoryTranslatorRegistry::new());
        let session = GeyserSession::new(Connection::for_test().await, PROTOCOL, translators);
        let shown = || -> Vec<_> {
            session.take_sent::<UpdateBlockPacket>().iter().map(|it| it.definition_runtime_id as i32).collect()
        };

        let menus: [(Arc<dyn InventoryTranslator>, usize, usize); 2] =
            [(Arc::new(single(3)), 27, 1), (Arc::new(double(6)), 54, 2)];
        for (translator, size, blocks) in menus {
            let holder = InventoryHolder::new(Inventory::new(1, size, None), translator.clone());
            assert!(translator.prepare_inventory(&session, &holder));
            assert_eq!(shown(), vec![vanilla; blocks]);
            // What is really there may be a custom block
            translator.close_inventory(&session, &holder, false);
            assert_eq!(shown(), vec![CUSTOM; blocks]);
        }
    }

    #[tokio::test]
    async fn the_blocks_behind_a_double_chest_come_back_without_flags() {
        crate::registry::Registries::load();
        let session = GeyserSession::shared_for_test().await;
        let translator: Arc<dyn InventoryTranslator> = Arc::new(double(6));
        let holder = InventoryHolder::new(Inventory::new(1, 54, None), translator.clone());
        assert!(translator.prepare_inventory(&session, &holder));
        let shown = session.take_sent::<UpdateBlockPacket>();
        translator.close_inventory(&session, &holder, false);
        let hidden = session.take_sent::<UpdateBlockPacket>();
        let positions = |packets: &[UpdateBlockPacket]| -> Vec<_> {
            packets.iter().map(|it| (it.block_position_x, it.block_position_y, it.block_position_z)).collect()
        };
        assert_eq!(hidden.len(), 2);
        assert_eq!(positions(&hidden), positions(&shown));
        assert!(shown.iter().all(|packet| packet.flags.len() == 3));
        assert!(hidden.iter().all(|packet| packet.flags.is_empty() && packet.data_layer == 0));
    }

    #[tokio::test]
    async fn a_chest_tells_the_jukebox_below_it_which_disc_plays() {
        use bedrock_protocol_rs::packet::BlockEntityDataPacket;
        crate::registry::Registries::load();
        let session = GeyserSession::shared_for_test().await;
        let translator: Arc<dyn InventoryTranslator> = Arc::new(jukebox());
        let holder = InventoryHolder::new(Inventory::new(1, 27, None), translator.clone());
        holder.inventory_mut().set_holder_position((3, 70, -5));
        let told = |key, value| -> Vec<_> {
            translator.update_property(&session, &holder, key, value);
            let sent = session.take_sent::<BlockEntityDataPacket>();
            sent.into_iter().map(|packet| {
                let Ok(nbtx::Value::Compound(tag)) = nbtx::from_net_bytes(&mut packet.data.as_slice()) else {
                    panic!("not a compound");
                };
                let position = packet.block_position;
                ((position.x, position.y, position.z), tag)
            }).collect()
        };
        // Nobody sees a jukebox below a chest that isn't there
        assert_eq!(told(0, 2), []);
        holder.inventory_mut().use_real_block("minecraft:chest");
        assert_eq!(told(1, 2), []);

        let mut expected = HashMap::from([
            ("x".to_string(), nbtx::Value::Int(3)),
            ("y".to_string(), nbtx::Value::Int(69)),
            ("z".to_string(), nbtx::Value::Int(-5)),
            ("id".to_string(), nbtx::Value::String("Jukebox".to_string())),
        ]);
        assert_eq!(told(0, -1), [((3, 69, -5), expected.clone())]);
        expected.insert("PlaylistPosition".to_string(), nbtx::Value::Int(2));
        assert_eq!(told(0, 2), [((3, 69, -5), expected)]);
    }

    #[test]
    fn only_chests_that_can_be_double_have_a_type() {
        let state = |block, properties: &[_]| {
            chest_type_and_facing(crate::level::block::java_block::state(block, properties).java_id())
        };
        let east = ("facing", "east");
        assert_eq!(state("chest", &[east, ("type", "left")]), Some(("left", Direction::East)));
        let copper = state("waxed_oxidized_copper_chest", &[("type", "right"), east]);
        assert_eq!(copper, Some(("right", Direction::East)));
        assert_eq!(state("ender_chest", &[east]), None);
        // They have a `type` as well
        assert_eq!(state("oak_slab", &[]), None);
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
