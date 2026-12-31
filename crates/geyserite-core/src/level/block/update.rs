//! What the client gets when a block changes
//!
//! Ported from: org/geysermc/geyser/level/block/type/Block.java
//! Ported from: org/geysermc/geyser/level/block/type/ChestBlock.java
//! Ported from: org/geysermc/geyser/level/block/type/DoorBlock.java
//! Ported from: org/geysermc/geyser/level/block/type/FlowerPotBlock.java
//! Ported from: org/geysermc/geyser/level/block/type/LecternBlock.java
//! Ported from: org/geysermc/geyser/level/block/type/MovingPistonBlock.java
//! Ported from: org/geysermc/geyser/level/block/type/ShulkerBoxBlock.java
//! Ported from: org/geysermc/geyser/level/block/type/SkullBlock.java
//! Ported from: org/geysermc/geyser/util/ChunkUtils.java

use bedrock_protocol_rs::packet::UpdateBlockPacket;
use geyserite_protocol_java::data::BlockEntityType;

use super::java_block::BlockClass;
use super::{is_waterlogged, BlockState};
use crate::entity::class::{item_frame_at, Cx, ItemFrameEntity};
use crate::registry::BlockMappings;
use crate::session::GeyserSession;
use crate::translator::level::block::entity::{bedrock_only_tag, block_entity_tag, Position};
use crate::util::block_entity_utils::update_block_entity;

const AIR: i32 = 0;

/// Updates the block for the client and in the chunk cache
///
/// Ported from: `ChunkUtils.updateBlock`
pub fn update_block(session: &GeyserSession, java_state: i32, position: Position) {
    update_block_client_side(session, java_state, position);
    let (x, y, z) = position;
    session.chunk_cache().write().update_block(x, y, z, java_state);
}

/// Updates a block, but only for the client
///
/// Ported from: `ChunkUtils.updateBlockClientSide`
pub fn update_block_client_side(session: &GeyserSession, java_state: i32, position: Position) {
    if java_state == AIR && refresh_item_frame(session, position) {
        return;
    }
    send_block(session, BlockState::from_java_id(java_state), position);
}

/// Item frames are blocks in Bedrock, so air must not replace them. Returns whether there is one.
pub(crate) fn refresh_item_frame(session: &GeyserSession, position: Position) -> bool {
    let item_frame = item_frame_at(session, position);
    if let Some(entity) = &item_frame {
        let cx = Cx::new(session, entity.as_ref());
        if let Some(item_frame) = cx.class().find::<ItemFrameEntity>() {
            item_frame.update_block(cx, true);
        }
    }
    item_frame.is_some()
}

/// Whether [`send_block`] does more than to send the block
pub(crate) fn is_special(state: BlockState) -> bool {
    block_class(state) != BlockClass::Block
}

fn block_class(state: BlockState) -> BlockClass {
    state.block().map_or(BlockClass::Block, super::java_block::JavaBlock::class)
}

/// Ported from: `Block.updateBlock` and its overrides
pub(crate) fn send_block(session: &GeyserSession, state: BlockState, position: Position) {
    match block_class(state) {
        BlockClass::LecternBlock if is_open_lectern(session, position) => {
            // We'll update the block once we close the lectern
        }
        BlockClass::DoorBlock => send_door(session, state, position),
        _ => send_any_block(session, state, position),
    }
}

fn send_any_block(session: &GeyserSession, state: BlockState, position: Position) {
    let Some(mappings) = session.block_mappings() else { return };
    let block = state.block();
    if !block.is_some_and(super::java_block::JavaBlock::is_skull) {
        // Skull is gone
        session.skull_cache().write().remove_skull(session, position);
    }
    if !session.shows_height(position.1) {
        // It comes with its chunk when the client can see it
        return;
    }

    // Prevent moving_piston from being placed. It's used for extending piston heads, but it isn't
    // needed on Bedrock and causes pistons to flicker.
    let class = block_class(state);
    if class != BlockClass::MovingPistonBlock {
        send_block_packets(session, &mappings, state, position);
    }

    if class == BlockClass::FlowerPotBlock {
        let (x, y, z) = position;
        let id = mappings.get_bedrock_block_id(state.java_id()) as u32;
        session.send_packet(&UpdateBlockPacket::with_flag_all_priority(x, y, z, id));
    }

    // Bedrock keeps some things in the block entity rather than the block state, so a plain block
    // update isn't enough
    let is_double_chest = || state.value("type").is_some_and(|half| half != "single");
    let tag = match class {
        BlockClass::ChestBlock if is_double_chest() => {
            let block_entity_type = block.and_then(super::java_block::JavaBlock::block_entity_type);
            block_entity_type.and_then(|it| block_entity_tag(session, it, position, None, state))
        }
        BlockClass::ShulkerBoxBlock => block_entity_tag(session, BlockEntityType::ShulkerBox, position, None, state),
        _ => bedrock_only_tag(&mappings, state, position),
    };
    if let Some(tag) = tag {
        update_block_entity(session, &nbtx::Value::Compound(tag), position);
    }
}

/// Ported from: `Block.sendBlockUpdatePacket`, `SkullBlock.sendBlockUpdatePacket`
fn send_block_packets(session: &GeyserSession, mappings: &BlockMappings, state: BlockState, position: Position) {
    let (x, y, z) = position;
    let is_player_head = state.block().is_some_and(super::java_block::JavaBlock::is_player_head);
    // Its block entity isn't sent again if a head only turns
    let defined_head =
        is_player_head.then(|| session.skull_cache().write().update_skull(session, position, state)).flatten();
    let id = defined_head.unwrap_or_else(|| mappings.get_bedrock_block_id(state.java_id()) as u32);
    session.send_packet(&UpdateBlockPacket::new(x, y, z, id));

    let liquid =
        if is_waterlogged(state.java_id()) { mappings.bedrock_water_id } else { mappings.bedrock_air.runtime_id };
    session.send_packet(&UpdateBlockPacket::waterlog(x, y, z, liquid as u32));
}

/// Without this check, a block update that arrives while the player reads the book would close it
fn is_open_lectern(session: &GeyserSession, position: Position) -> bool {
    session.open_inventory().is_some_and(|holder| {
        let inventory = holder.inventory();
        inventory.is_lectern() && inventory.holder_position() == position
    })
}

fn send_door(session: &GeyserSession, state: BlockState, position: Position) {
    let block_at = |position| session.block_at(position);
    let is_upper = state.value("half") == Some("upper");
    let last_lower_door = session.last_lower_door_position();
    session.set_last_lower_door_position(None);
    if last_lower_door == Some(position) && !is_upper && block_at(position).java_id() == state.java_id() {
        // We already updated the lower door block (manually in the workaround below). Sending the
        // door updates twice would cause visual glitches on the client side.
        return;
    }

    send_any_block(session, state, position);

    if is_upper {
        // Update the lower door block as Bedrock client doesn't like door to be closed from the top
        // See https://github.com/GeyserMC/Geyser/issues/4358
        let below = (position.0, position.1 - 1, position.2);
        let lower_door = block_at(below);
        if block_class(lower_door) == BlockClass::DoorBlock {
            let open = state.value("open").unwrap_or_default();
            if let Some(lower_door) = lower_door.with_value("open", open) {
                update_block(session, lower_door.java_id(), below);
                session.set_last_lower_door_position(Some(below));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::block::java_block::state;
    use crate::session::cache::skull_cache::tests::{defined_head, session_with_defined_head};
    use crate::skin::web::testing::textures_property;
    use crate::translator::level::block::entity::translate_skull;

    #[tokio::test]
    async fn a_head_stays_a_custom_block_until_it_is_gone() {
        let session = session_with_defined_head("d4d4cafe").await;
        let head = |rotation| state("player_head", &[("rotation", rotation)]);
        let position = (1, 64, 1);
        let nbt = serde_json::json!({ "profile": { "properties": [
            { "name": "textures", "value": textures_property("d4d4cafe") }
        ] } });
        let nbt: nbtx::Value = serde_json::from_value(nbt).unwrap();
        let nbtx::Value::Compound(nbt) = nbt else { panic!() };
        let defined = |rotation| defined_head(&session, "d4d4cafe", rotation);
        assert_eq!(translate_skull(&session, &nbt, position, head("0")), Some(defined(0)));

        let sent = |java_id| {
            update_block_client_side(&session, java_id, position);
            session.take_sent::<UpdateBlockPacket>()[0].definition_runtime_id
        };
        assert_eq!(sent(head("7").java_id()), defined(7));
        assert_eq!(sent(AIR), session.bedrock_block_id(AIR));
        // This is another head now
        assert_eq!(sent(head("7").java_id()), session.bedrock_block_id(head("7").java_id()));
    }

    #[tokio::test]
    async fn the_water_of_a_block_has_no_flags() {
        let session = session_with_defined_head("d4d4cafe").await;
        update_block_client_side(&session, AIR, (1, 64, 1));
        let sent = session.take_sent::<UpdateBlockPacket>();
        let flags: Vec<_> = sent.iter().map(|packet| (packet.data_layer, packet.flags.len())).collect();
        assert_eq!(flags, [(0, 2), (1, 0)]);
    }

    #[tokio::test]
    async fn opening_the_upper_door_opens_the_lower_one() {
        let session = GeyserSession::for_test().await;
        session.chunk_cache().write().add_empty_chunk(0, 0);
        let door = |half, open| state("oak_door", &[("facing", "east"), ("half", half), ("open", open)]).java_id();
        let lower = || session.chunk_cache().read().get_block_at(1, 64, 1);
        update_block(&session, door("lower", "false"), (1, 64, 1));

        update_block(&session, door("upper", "true"), (1, 65, 1));
        assert_eq!(lower(), door("lower", "true"));
        assert_eq!(session.last_lower_door_position(), Some((1, 64, 1)));

        // The update of the server for the lower half is not needed anymore
        update_block(&session, door("lower", "true"), (1, 64, 1));
        assert_eq!(lower(), door("lower", "true"));
        assert_eq!(session.last_lower_door_position(), None);
    }

    #[tokio::test]
    async fn only_the_block_itself_has_flags() {
        let session = GeyserSession::for_test().await;
        update_block_client_side(&session, state("stone", &[]).java_id(), (1, 64, 1));
        let sent = session.take_sent::<UpdateBlockPacket>();
        let flags: Vec<_> = sent.iter().map(|it| (it.data_layer, it.flags.len())).collect();
        assert_eq!(flags, [(0, 2), (1, 0)]);
    }

    #[test]
    fn plain_blocks_can_be_sent_together() {
        assert!(!is_special(state("stone", &[])));
        assert!(!is_special(BlockState::from_java_id(i32::MAX)));
        for block in ["chest", "lectern", "piston", "moving_piston", "oak_door", "player_head"] {
            assert!(is_special(state(block, &[])), "{block}");
        }
    }
}
