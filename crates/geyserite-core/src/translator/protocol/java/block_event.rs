//! Java block event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaBlockEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaBlockEventTranslator.java
//!
//! This translator handles block events like chest opening, bells ringing,
//! pistons extending/retracting, note blocks playing, etc.

use nbtx::Value;

use crate::level::block::java_block::BlockClass;
use crate::level::block::types::BlockState;
use crate::level::block::update::update_block;
use crate::registry::BlockMappings;
use crate::session::cache::{PistonAction, PistonDirection, PistonState};
use crate::session::GeyserSession;
use crate::translator::level::block::entity::{
    bedrock_only_tag, block_state_nbt, constant_tag, piston_tag,
};
use crate::translator::PacketTranslator;
use crate::util::block_entity_utils::update_block_entity;

// Re-export protocol packet and types for java_handler
pub use geyserite_protocol_java::packets::{ClientboundBlockEventPacket, BlockPos};

/// Block IDs for block event interpretation (from MCProtocolLib)
///
/// These are global block-state registry IDs and shift whenever new blocks are added to a
/// Minecraft release - they are NOT tied to `ClientboundBlockEventPacket`'s wire shape (which
/// hasn't changed), just kept in sync with whatever block-state ID space the connected client's
/// protocol version uses. Renumbered for protocol 776 (26.2) - the copper chest and decorated
/// pot ranges shifted up (new block states inserted earlier in the registry between 26.1 and
/// 26.2); matches MCProtocolLib's `ClientboundBlockEventPacket` constants at commit `5b6f7a1c`
/// on `upstream/GeyserMC/MCProtocolLib`'s unmerged `feature/26.2` branch.
mod block_ids {
    pub const NOTE_BLOCK: i32 = 109;
    pub const STICKY_PISTON: i32 = 128;
    pub const PISTON: i32 = 138;
    pub const MOB_SPAWNER: i32 = 198;
    pub const CHEST: i32 = 201;
    pub const ENDER_CHEST: i32 = 400;
    pub const TRAPPED_CHEST: i32 = 470;
    pub const END_GATEWAY: i32 = 667;
    pub const SHULKER_BOX_LOWER: i32 = 677;
    pub const SHULKER_BOX_HIGHER: i32 = 693;
    pub const BELL: i32 = 848;
    pub const COPPER_CHEST_LOWER: i32 = 1108;
    pub const COPPER_CHEST_HIGHER: i32 = 1115;
    pub const DECORATED_POT: i32 = 1183;
}

/// Direction for pistons and bells
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Direction {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Direction::Down,
            1 => Direction::Up,
            2 => Direction::North,
            3 => Direction::South,
            4 => Direction::West,
            5 => Direction::East,
            _ => Direction::Up,
        }
    }

    /// Convert to Bedrock bell direction
    pub fn to_bell_direction(&self) -> i32 {
        match self {
            Direction::South => 0,
            Direction::West => 1,
            Direction::North => 2,
            Direction::East => 3,
            _ => 0,
        }
    }
}

/// Translator for Java block event packets
pub struct JavaBlockEventTranslator;

impl PacketTranslator<ClientboundBlockEventPacket> for JavaBlockEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundBlockEventPacket) {
        use bedrock_protocol_rs::packet::BlockEventPacket;
        use block_ids::*;

        let x = packet.position.x;
        let y = packet.position.y;
        let z = packet.position.z;
        let block_id = packet.block_id;
        let raw_type = packet.raw_type;
        let raw_value = packet.raw_value;

        // Interpret event based on block ID (matching MCProtocolLib logic)
        if block_id == NOTE_BLOCK {
            // The event doesn't tell the note, but the block does
            let state = session.chunk_cache().read().get_block_at(x, y, z);
            let note = BlockState::from_java_id(state).number("note").unwrap_or_default();
            session.send_packet(&BlockEventPacket { x, y, z, event_type: 0, event_data: note });
        } else if block_id == STICKY_PISTON || block_id == PISTON {
            // Piston extending/retracting
            let extending = raw_type == 0; // 0 = extending, 1 = retracting
            let direction = Direction::from_id(((raw_value & 7) % 6) as i32);

            handle_piston_event(session, x, y, z, direction, extending, block_id == STICKY_PISTON);
        } else if block_id == MOB_SPAWNER {
            // Mob spawner "spinning" animation
            let block_event = BlockEventPacket {
                x,
                y,
                z,
                event_type: 1,
                event_data: 0,
            };
            session.send_packet(&block_event);
        } else if block_id == CHEST || block_id == ENDER_CHEST || block_id == TRAPPED_CHEST
            || (block_id >= SHULKER_BOX_LOWER && block_id <= SHULKER_BOX_HIGHER)
            || (block_id >= COPPER_CHEST_LOWER && block_id <= COPPER_CHEST_HIGHER) {
            // Chest opening/closing animation
            let block_event = BlockEventPacket {
                x,
                y,
                z,
                event_type: 1,
                event_data: if raw_value > 0 { 1 } else { 0 },
            };
            session.send_packet(&block_event);
        } else if block_id == END_GATEWAY {
            // End gateway beam animation
            let block_event = BlockEventPacket {
                x,
                y,
                z,
                event_type: 1,
                event_data: 0,
            };
            session.send_packet(&block_event);
        } else if block_id == BELL {
            // Bell ringing - needs BlockEntityDataPacket with NBT
            let direction = Direction::from_id((raw_value % 6) as i32);
            let tag = bell_tag((x, y, z), direction.to_bell_direction());
            update_block_entity(session, &tag, (x, y, z));

            tracing::trace!("Bell ring at ({}, {}, {}) direction {:?}", x, y, z, direction);
        } else if block_id == DECORATED_POT {
            // Decorated pot wobble - requires BlockEntityDataPacket with NBT
            // We need to include the sherd data for the animation to display correctly
            // The animation byte: 2 for positive wobble (0), 1 for negative wobble (1)
            let animation = if (raw_value % 2) == 0 { 2 } else { 1 };

            // Try to get sherds from block entity cache
            // The sherds are stored when we first receive the block entity data for this pot
            let pos = (x, y, z);
            let sherds = session.block_entity_cache().read()
                .get_decorated_pot_sherds(&pos)
                .cloned()
                .unwrap_or_default();

            let tag = decorated_pot_tag(pos, animation, &sherds);
            update_block_entity(session, &tag, pos);

            tracing::trace!(
                "Decorated pot wobble at ({}, {}, {}): animation={}, sherds={:?}",
                x, y, z, animation, sherds
            );
        } else {
            tracing::debug!("Unhandled block event {raw_type} of block {block_id}: {raw_value}");
        }
    }
}

/// Handle piston events
fn handle_piston_event(session: &GeyserSession, x: i32, y: i32, z: i32, direction: Direction, extending: bool, sticky: bool) {
    use crate::session::cache::{PistonDirection, PistonState, PistonAction};

    let piston_direction = match direction {
        Direction::Down => PistonDirection::Down,
        Direction::Up => PistonDirection::Up,
        Direction::North => PistonDirection::North,
        Direction::South => PistonDirection::South,
        Direction::West => PistonDirection::West,
        Direction::East => PistonDirection::East,
    };

    let pos = (x, y, z);

    // Determine piston action
    let action = if extending {
        PistonAction::Pushing
    } else {
        PistonAction::Pulling
    };

    // `JavaBlockEventTranslator` creates one PistonBlockEntity per piston and
    // changes its action in-place. Snapshot the affected Java blocks before
    // replacing them with Bedrock moving blocks; PistonCache owns collision
    // lookup for those original positions until the animation completes.
    let attached_blocks = find_affected_blocks(session, pos, piston_direction, action, sticky);
    let state = {
        let mut piston_cache = session.piston_cache().write();
        let mut state = piston_cache
            .remove_piston(&pos)
            .unwrap_or_else(|| PistonState::new(pos, piston_direction, sticky, !extending));
        // Match `PistonBlockEntity#setAction`: changing action first clears
        // prior moving-block ownership, then installs the fresh snapshot.
        for old_pos in state.attached_blocks.keys() {
            piston_cache.remove_moving_block(old_pos);
        }
        state.action = action;
        state.attached_blocks = attached_blocks;
        state.placed_final_blocks = false;
        state.progress = if action == PistonAction::Pushing { 0.0 } else { 1.0 };
        state.last_progress = state.progress;
        state.time_since_completion = 0;
        for block_pos in state.attached_blocks.keys() {
            piston_cache.add_moving_block(*block_pos, pos);
        }
        piston_cache.add_moving_block(state.piston_head_pos(), pos);
        piston_cache.set_piston(pos, state.clone());
        state
    };

    // Java removes the source states before it emits the PistonArm animation.
    // `update_block` deliberately updates the local chunk cache too, so the
    // final-state pass can re-read server state rather than replay this stale
    // snapshot.
    for block_pos in state.attached_blocks.keys() {
        update_block(session, 0, (block_pos.0, block_pos.1, block_pos.2));
    }
    create_moving_blocks(session, &state);
    send_piston_block_entity(session, &state);

    tracing::debug!(
        "Piston {} at ({}, {}, {}) direction {:?}, bedrock_state={}",
        if extending { "extending" } else { "retracting" },
        x, y, z,
        direction,
        state.get_bedrock_state()
    );
}

/// Java `PistonBlockEntity#createMovingBlocks`.
///
/// The visual moving blocks deliberately live at their *destination* cells;
/// `PistonArm.AttachedBlocks` supplies the interpolation from the original
/// locations. A Bedrock moving block is not self-describing, therefore every
/// update is followed by its `MovingBlock` NBT carrying the complete mapped
/// block palette state.
fn create_moving_blocks(session: &GeyserSession, piston: &PistonState) {
    use bedrock_protocol_rs::packet::{UpdateBlockPacket};

    let movement = piston.get_movement();
    let moving_runtime_id = session
        .block_mappings()
        .map(|mappings| mappings.bedrock_moving_block().runtime_id as u32)
        .unwrap_or_default();
    let mut player_box = active_player_box(session);
    if piston.direction == PistonDirection::Up {
        // Java catches a player falling onto an upward-moving piston even when
        // the current player box is well above the source block.
        player_box.extend(0.0, -256.0, 0.0);
        player_box.set_size_x(player_box.size_x() + 0.5);
        player_box.set_size_z(player_box.size_z() + 0.5);
    }

    for (&(x, y, z), &state) in &piston.attached_blocks {
        let target = (x + movement.0, y + movement.1, z + movement.2);
        if crate::level::physics::BoundingBox::for_block(x, y, z).intersects(&player_box)
            || crate::level::physics::BoundingBox::for_block(target.0, target.1, target.2)
                .intersects(&player_box)
        {
            let mut cache = session.piston_cache().write();
            cache.set_player_collided(true);
            if crate::registry::BlockRegistries::java_state_identifiers()
                .get(&state)
                .as_deref()
                == Some("minecraft:slime_block")
            {
                cache.set_player_slime_collision(true);
            }
            // MCPE-96035: Java deliberately does not create a Bedrock moving
            // block if either endpoint intersects the active player box.
            continue;
        }
        let update = UpdateBlockPacket::with_flag_all(target.0, target.1, target.2, moving_runtime_id);
        session.send_packet(&update);
        send_moving_block_entity(session, target, state, piston);
    }
}

fn active_player_box(session: &GeyserSession) -> crate::level::physics::BoundingBox {
    let player = session.player_entity().base();
    let position = player.position();
    crate::level::physics::BoundingBox::new(
        position.x as f64,
        position.y as f64 + player.bounding_box_height() as f64 / 2.0,
        position.z as f64,
        player.bounding_box_width() as f64,
        player.bounding_box_height() as f64,
        player.bounding_box_width() as f64,
    )
}

/// Java `PistonBlockEntity#placeFinalBlocks`. The source snapshot is used for
/// collision/animation only; final cells are read from the current server
/// block cache just as Java asks its `WorldManager` at placement time.
pub(crate) fn place_final_piston_blocks(
    session: &GeyserSession,
    piston: &PistonState,
) {
    let player_box = active_player_box(session);
    let movement = piston.get_movement();
    for &(x, y, z) in piston.attached_blocks.keys() {
        let target = (x + movement.0, y + movement.1, z + movement.2);
        if crate::level::physics::BoundingBox::for_block(target.0, target.1, target.2)
            .intersects(&player_box)
        {
            continue;
        }
        let server_state = session.chunk_cache().read().get_block_at(target.0, target.1, target.2);
        update_block(session, server_state, (target.0, target.1, target.2));
    }
    if piston.action == PistonAction::Pushing {
        let head = piston.piston_head_pos();
        let target = (head.0 + movement.0, head.1 + movement.1, head.2 + movement.2);
        if !crate::level::physics::BoundingBox::for_block(target.0, target.1, target.2)
            .intersects(&player_box)
        {
            // Java constructs `PISTON_HEAD[SHORT=false,FACING=orientation]`
            // instead of replaying the moving snapshot. Resolve that exact
            // state from the decoded Java/Bedrock mapping; a server update at
            // the target remains the safe fallback during incomplete startup.
            let server_state = piston_head_state(piston.direction).unwrap_or_else(|| {
                session.chunk_cache().read().get_block_at(target.0, target.1, target.2)
            });
            update_block(session, server_state, (target.0, target.1, target.2));
        }
    }
}

fn piston_head_state(direction: PistonDirection) -> Option<i32> {
    use crate::registry::{BedrockBlockStateValue, BlockRegistries};
    let expected_facing = match direction {
        PistonDirection::Down => 0,
        PistonDirection::Up => 1,
        PistonDirection::North => 2,
        PistonDirection::South => 3,
        PistonDirection::West => 4,
        PistonDirection::East => 5,
    };
    let mappings = BlockRegistries::get_default_mappings()?;
    BlockRegistries::java_state_identifiers()
        .iter_keys()
        .into_iter()
        .find(|state| {
            if BlockRegistries::java_state_identifiers().get(state).as_deref()
                != Some("minecraft:piston_head")
            {
                return false;
            }
            let properties = &mappings.get_bedrock_block(*state).states;
            let facing_matches = match properties.get("facing_direction") {
                Some(BedrockBlockStateValue::Byte(value)) => *value as i32 == expected_facing,
                Some(BedrockBlockStateValue::Int(value)) => *value == expected_facing,
                _ => false,
            };
            // `PISTON_HEAD.defaultBlockState().with(SHORT, false)`. Protocol
            // palettes that omit the bit are already the non-short form; when
            // it is represented explicitly, zero is Java's `false` value.
            let not_short = match properties.get("short") {
                Some(BedrockBlockStateValue::Byte(value)) => *value == 0,
                Some(BedrockBlockStateValue::Int(value)) => *value == 0,
                None => true,
                _ => false,
            };
            facing_matches && not_short
        })
}

/// Finds the bounded group moved by a standalone Java piston event.
///
/// Ported directly from `PistonBlockEntity#findAffectedBlocks`, including
/// slime/honey side attachment, destroyable blockers and Java's twelve-block
/// limit.
fn find_affected_blocks(
    session: &GeyserSession,
    piston_pos: (i32, i32, i32),
    direction: PistonDirection,
    action: PistonAction,
    sticky: bool,
) -> std::collections::HashMap<(i32, i32, i32), i32> {
    

    if action == PistonAction::Pulling && !sticky {
        return std::collections::HashMap::new();
    }
    let facing = direction.unit_vector();
    let movement = if action == PistonAction::Pulling {
        let reversed = direction.reversed().unit_vector();
        reversed
    } else {
        facing
    };
    let mut checked = std::collections::HashSet::new();
    let mut to_check = std::collections::VecDeque::new();
    checked.insert(piston_pos);
    if action == PistonAction::Pulling {
        checked.insert((piston_pos.0 + facing.0, piston_pos.1 + facing.1, piston_pos.2 + facing.2));
        to_check.push_back((piston_pos.0 + facing.0 * 2, piston_pos.1 + facing.1 * 2, piston_pos.2 + facing.2 * 2));
    } else {
        to_check.push_back((piston_pos.0 + facing.0, piston_pos.1 + facing.1, piston_pos.2 + facing.2));
    }
    let mut blocks = std::collections::HashMap::new();
    while let Some(pos) = to_check.pop_front() {
        if blocks.len() > 12 {
            return std::collections::HashMap::new();
        }
        if !checked.insert(pos) {
            continue;
        }
        let state = session.chunk_cache().read().get_block_at(pos.0, pos.1, pos.2);
        if state == 0 {
            continue;
        }
        if !crate::level::block::can_piston_move_block(state, action == PistonAction::Pushing) {
            if crate::level::block::can_piston_destroy_block(state) {
                continue;
            }
            return std::collections::HashMap::new();
        }
        blocks.insert(pos, state);
        if crate::level::block::is_block_sticky(state) {
            for offset in [
                (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0),
            ] {
                // The block directly in the direction of travel is examined
                // by the normal line scan below.
                if offset == movement {
                    continue;
                }
                let adjacent_pos = (pos.0 + offset.0, pos.1 + offset.1, pos.2 + offset.2);
                if adjacent_pos == piston_pos
                    || (action == PistonAction::Pulling
                        && adjacent_pos == (piston_pos.0 + facing.0, piston_pos.1 + facing.1, piston_pos.2 + facing.2))
                {
                    continue;
                }
                let adjacent = session.chunk_cache().read().get_block_at(
                    adjacent_pos.0,
                    adjacent_pos.1,
                    adjacent_pos.2,
                );
                if adjacent != 0
                    && crate::level::block::is_block_attached(state, adjacent)
                    && crate::level::block::can_piston_move_block(adjacent, false)
                {
                    if crate::level::block::is_block_sticky(adjacent) {
                        to_check.push_back(adjacent_pos);
                    } else {
                        blocks.insert(adjacent_pos, adjacent);
                        checked.insert(adjacent_pos);
                        to_check.push_back((
                            adjacent_pos.0 + movement.0,
                            adjacent_pos.1 + movement.1,
                            adjacent_pos.2 + movement.2,
                        ));
                    }
                }
            }
        }
        to_check.push_back((pos.0 + movement.0, pos.1 + movement.1, pos.2 + movement.2));
    }
    if blocks.len() > 12 { std::collections::HashMap::new() } else { blocks }
}

/// Sends the dynamic `PistonArm` data constructed by `PistonBlockEntity`.
/// Called at action changes and each subsequent cache tick, just like Java's
/// `BlockEntityUtils.updateBlockEntity(session, buildPistonTag(), position)`.
pub(crate) fn send_piston_block_entity(
    session: &GeyserSession,
    piston: &PistonState,
) {
    update_block_entity(session, &moving_piston_tag(piston), piston.position);
}

impl JavaBlockEventTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaBlockEventTranslator {
    fn default() -> Self {
        Self::new()
    }
}

/// Ported from: `PistonBlockEntity.buildPistonTag`
fn moving_piston_tag(piston: &PistonState) -> Value {
    let state = piston.get_bedrock_state() as i8;
    let (progress, last_progress) = (piston.progress, piston.last_progress);
    let mut tag = piston_tag(piston.position, progress, last_progress, state, piston.sticky);
    let blocks = piston.flattened_attached_blocks();
    tag.insert("AttachedBlocks".into(), Value::IntArray(blocks));
    Value::Compound(tag)
}

fn send_moving_block_entity(
    session: &GeyserSession,
    position: (i32, i32, i32),
    java_state: i32,
    piston: &PistonState,
) {
    if let Some(mappings) = session.block_mappings() {
        let state = BlockState::from_java_id(java_state);
        update_block_entity(session, &moving_block_tag(&mappings, position, state, piston), position);
    }
}

/// Ported from: `PistonBlockEntity.buildMovingBlockTag`
fn moving_block_tag(
    mappings: &BlockMappings,
    position: (i32, i32, i32),
    state: BlockState,
    piston: &PistonState,
) -> Value {
    let block = block_state_nbt(mappings.get_bedrock_block(state.java_id()));
    let expanding = piston.action == PistonAction::Pushing;
    let mut tag = constant_tag("MovingBlock", position);
    tag.insert("expanding".into(), Value::Byte(expanding.into()));
    tag.insert("movingBlock".into(), Value::Compound(block));
    tag.insert("isMovable".into(), Value::Byte(1));
    tag.insert("pistonPosX".into(), Value::Int(piston.position.0));
    tag.insert("pistonPosY".into(), Value::Int(piston.position.1));
    tag.insert("pistonPosZ".into(), Value::Int(piston.position.2));
    if state.block().is_some_and(|block| block.class() == BlockClass::PistonBlock) {
        if let Some(entity) = bedrock_only_tag(mappings, state, position) {
            tag.insert("movingEntity".into(), Value::Compound(entity));
        }
    }
    Value::Compound(tag)
}

fn bell_tag(position: (i32, i32, i32), direction: i32) -> Value {
    let mut tag = constant_tag("Bell", position);
    tag.insert("Direction".into(), Value::Int(direction));
    tag.insert("Ringing".into(), Value::Byte(1));
    tag.insert("Ticks".into(), Value::Int(0));
    Value::Compound(tag)
}

fn decorated_pot_tag(position: (i32, i32, i32), animation: i8, sherds: &[String]) -> Value {
    let sherds = sherds.iter().cloned().map(Value::String).collect();
    let mut tag = constant_tag("DecoratedPot", position);
    tag.insert("sherds".into(), Value::List(sherds));
    tag.insert("animation".into(), Value::Byte(animation));
    Value::Compound(tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_direction_from_id() {
        assert_eq!(Direction::from_id(0), Direction::Down);
        assert_eq!(Direction::from_id(1), Direction::Up);
        assert_eq!(Direction::from_id(5), Direction::East);
    }

    #[test]
    fn test_bell_direction() {
        assert_eq!(Direction::South.to_bell_direction(), 0);
        assert_eq!(Direction::West.to_bell_direction(), 1);
        assert_eq!(Direction::North.to_bell_direction(), 2);
        assert_eq!(Direction::East.to_bell_direction(), 3);
    }

    #[tokio::test]
    async fn a_note_block_plays_the_note_it_is_tuned_to() {
        use bedrock_protocol_rs::packet::{BlockEventPacket, VersionedPacket};
        use bedrock_protocol_rs::types::VarIntRead;

        let session = GeyserSession::for_test().await;
        let note_block = crate::level::block::java_block::state("note_block", &[("note", "17")]);
        {
            let mut chunks = session.chunk_cache().write();
            chunks.set_min_y(0);
            chunks.set_height_y(16);
            let states = crate::level::block::java_block::JavaBlock::total_states();
            let section = geyserite_protocol_java::data::DataPalette::create_for_block_state(0, states);
            chunks.add_to_cache(0, 0, vec![section]);
            chunks.update_block(3, 4, 5, note_block.java_id());
        }
        let packet = ClientboundBlockEventPacket {
            position: BlockPos::new(3, 4, 5),
            raw_type: 0,
            raw_value: 0,
            block_id: block_ids::NOTE_BLOCK,
        };
        JavaBlockEventTranslator.translate(&session, packet);

        let mut sent = session.sent_packets.lock().remove(0);
        sent.read_unsigned_var_int().unwrap();
        let version = crate::network::DEFAULT_BEDROCK_PROTOCOL;
        let event = BlockEventPacket::deserialize(&mut sent, version).unwrap();
        assert_eq!((event.x, event.y, event.z), (3, 4, 5));
        assert_eq!((event.event_type, event.event_data), (0, 17));
    }

    #[test]
    fn test_chest_packet() {
        // Test a chest opening event with 1 viewer
        let packet = ClientboundBlockEventPacket {
            position: BlockPos::new(100, 64, 200),
            raw_type: 1,   // Chest event type
            raw_value: 1,  // 1 viewer = open
            block_id: block_ids::CHEST,
        };

        assert_eq!(packet.position.x, 100);
        assert_eq!(packet.position.y, 64);
        assert_eq!(packet.position.z, 200);
        assert_eq!(packet.block_id, block_ids::CHEST);
        assert_eq!(packet.raw_value, 1);
    }

    #[test]
    fn test_piston_packet() {
        // Test a piston extending event
        let packet = ClientboundBlockEventPacket {
            position: BlockPos::new(50, 32, 100),
            raw_type: 0,   // 0 = extending
            raw_value: 1,  // Direction (1 = up)
            block_id: block_ids::PISTON,
        };

        assert_eq!(packet.position.x, 50);
        assert_eq!(packet.raw_type, 0); // extending
        assert_eq!(packet.block_id, block_ids::PISTON);
    }

    /// New in protocol 776 (26.2): copper chest / decorated pot block-state ID ranges shifted
    /// up from their 26.1 values (COPPER_CHEST_LOWER/HIGHER: 1081-1088 -> 1108-1115,
    /// DECORATED_POT: 1155 -> 1183). Matches MCProtocolLib's
    /// `ClientboundBlockEventPacket` constants at commit `5b6f7a1c`.
    #[test]
    fn copper_chest_and_decorated_pot_ids_match_26_2() {
        use block_ids::{COPPER_CHEST_HIGHER, COPPER_CHEST_LOWER, DECORATED_POT};

        assert_eq!(COPPER_CHEST_LOWER, 1108);
        assert_eq!(COPPER_CHEST_HIGHER, 1115);
        assert_eq!(DECORATED_POT, 1183);

        // The copper chest range recognized by the block-event chest-animation branch
        // (`block_id == CHEST || ... || (block_id >= SHULKER_BOX_LOWER && ...) ||
        // (block_id >= COPPER_CHEST_LOWER && block_id <= COPPER_CHEST_HIGHER)`) must cover
        // both range endpoints, and must NOT accept the old (pre-26.2) 1081 lower bound.
        let is_copper_chest =
            |id: i32| id >= COPPER_CHEST_LOWER && id <= COPPER_CHEST_HIGHER;
        assert!(is_copper_chest(COPPER_CHEST_LOWER));
        assert!(is_copper_chest(COPPER_CHEST_HIGHER));
        assert!(!is_copper_chest(1081), "stale 26.1 lower bound must not match");
        assert!(!is_copper_chest(COPPER_CHEST_HIGHER + 1));
    }

    #[test]
    fn test_bell_packet() {
        // Test a bell ringing event
        let packet = ClientboundBlockEventPacket {
            position: BlockPos::new(10, 64, -20),
            raw_type: 1,   // Bell value type
            raw_value: 2,  // Direction (2 = north)
            block_id: block_ids::BELL,
        };

        assert_eq!(packet.position.z, -20);
        assert_eq!(packet.block_id, block_ids::BELL);
    }

    #[test]
    fn a_moving_block_knows_its_piston() {
        use crate::level::block::java_block::state;
        use crate::registry::{BedrockBlock, BedrockBlockStateValue};

        let log = state("oak_log", &[("axis", "x")]);
        let mut blocks = vec![BedrockBlock::default(); log.java_id() as usize + 1];
        blocks[log.java_id() as usize] = BedrockBlock {
            identifier: "minecraft:oak_log".into(),
            states: [("pillar_axis".into(), BedrockBlockStateValue::String("x".into()))].into(),
            ..Default::default()
        };
        let mappings = BlockMappings { java_to_bedrock: blocks, ..Default::default() };
        let mut piston = PistonState::new((4, 65, -2), PistonDirection::East, false, false);
        piston.action = PistonAction::Pushing;

        let moving = |state| match moving_block_tag(&mappings, (5, 65, -2), state, &piston) {
            Value::Compound(tag) => tag,
            _ => unreachable!(),
        };
        let tag = moving(log);
        let states = [("pillar_axis".to_string(), Value::String("x".into()))];
        let expected = [
            ("name".to_string(), Value::String("minecraft:oak_log".into())),
            ("states".to_string(), Value::Compound(states.into())),
        ];
        assert_eq!(tag["movingBlock"], Value::Compound(expected.into()));
        assert_eq!(tag["pistonPosX"], Value::Int(4));
        assert_eq!(tag["expanding"], Value::Byte(1));
        assert!(!tag.contains_key("movingEntity"));
        assert!(moving(state("piston", &[])).contains_key("movingEntity"));
    }

    #[test]
    fn a_moving_piston_has_the_blocks_it_moves() {
        let mut piston = PistonState::new((4, 65, -2), PistonDirection::East, true, false);
        piston.attached_blocks.insert((5, 65, -2), 1);
        let Value::Compound(tag) = moving_piston_tag(&piston) else { unreachable!() };
        assert_eq!(tag["AttachedBlocks"], Value::IntArray(vec![5, 65, -2]));
        assert_eq!(tag["Sticky"], Value::Byte(1));
        assert_eq!(tag["isMovable"], Value::Byte(0));
    }
}
