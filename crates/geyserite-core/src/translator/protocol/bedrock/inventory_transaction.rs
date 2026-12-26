//! What the client did with an item: dropped it, used it on a block, an entity or in the air
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockInventoryTransactionTranslator.java
//! Ported from: org/geysermc/geyser/item/type/BoatItem.java
//! Ported from: org/geysermc/geyser/item/type/SpawnEggItem.java

use std::time::Duration;

use bedrock_protocol_rs::packet::{
    sound_events, ContainerOpenPacket, ContainerType, InventorySourceFlag, InventorySourceType,
    InventoryTransactionPacket, InventoryTransactionType, ItemData, LevelSoundEventPacket,
};
use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};
use geyserite_protocol_java::packets::serverbound::{
    Direction, GameMode, Hand, PlayerActionStatus, ServerboundUseItemOnPacket,
};
use tokio::time::Instant;

use crate::entity::class::living::EnderDragonEntity;
use crate::entity::class::{item_frame_at, Cx};
use crate::entity::session_player::PendingBedInteraction;
use crate::entity::{Entity, EntityFlag, Vec3f};
use crate::inventory::holder::block::{block_at, BlockPos};
use crate::inventory::instrument::GeyserInstrument;
use crate::inventory::{GeyserItemStack, InventoryHolderRef, PlayerInventory};
use crate::level::block::java_block::{BlockClass, JavaBlock};
use crate::level::block::BlockState;
use crate::registry::BlockRegistries;
use crate::session::GeyserSession;
use crate::session::cache::tags::ItemTag;
use crate::skin::fake_head_provider::{is_player_head, restore_original_skin, HELMET_SLOT};
use crate::skin::Avatar;
use crate::translator::item::ItemTranslator;
use crate::translator::PacketTranslator;
use crate::util::block_utils::{self, get_block_position_on_face, restore_correct_block_and_item};

/// Clicks on the same block that follow faster than this are one click for Java
const REPEATED_CLICK: Duration = Duration::from_millis(110);
const HOTBAR_SIZE: usize = 9;

pub struct BedrockInventoryTransactionTranslator;

impl PacketTranslator<InventoryTransactionPacket> for BedrockInventoryTransactionTranslator {
    fn translate(&self, session: &GeyserSession, packet: InventoryTransactionPacket) {
        if is_book_edit(session, &packet) {
            // BedrockBookEditTranslator handles these
            return;
        }
        // The server gets the text of a book before the player opens something else
        session.check_book_edit_for_send();

        use InventoryTransactionType as Type;
        if !matches!(packet.transaction_type, Type::Normal | Type::InventoryMismatch) {
            if !(0..HOTBAR_SIZE as i32).contains(&packet.hotbar_slot) {
                return;
            }
            // The packet for the selected slot comes after this one if both happen in one tick.
            // The other transactions don't contain the slot: Geyser reads it as 0 there, and
            // selects the first slot on the server with every dropped item.
            session.switch_held_slot(packet.hotbar_slot);
        }

        match packet.transaction_type {
            Type::Normal => drop_item(session, &packet),
            Type::InventoryMismatch => {}
            Type::ItemUse => use_item(session, &packet),
            Type::ItemRelease => {
                if packet.action_type == 0 {
                    session.player_entity().base().set_flag(EntityFlag::UsingItem, false);
                    session.release_item();
                    session.bundle_cache().write().mark_release();
                }
            }
            Type::ItemUseOnEntity => use_item_on_entity(session, &packet),
        }
    }
}

/// Whether a transaction is about the pages of the book in the hand
fn is_book_edit(session: &GeyserSession, packet: &InventoryTransactionPacket) -> bool {
    let [container_action, _, _] = packet.actions.as_slice() else { return false };
    packet.transaction_type == InventoryTransactionType::Normal
        && container_action.source.source_type == InventorySourceType::Container
        && session.player_inventory().read().held_item_slot() == container_action.slot as usize
        && Some(container_action.from_item.runtime_id)
            == session.item_mappings().get_bedrock_definition("minecraft:writable_book")
}

fn drop_item(session: &GeyserSession, packet: &InventoryTransactionPacket) {
    let [container, world] = packet.actions.as_slice() else { return };
    if world.source.source_type != InventorySourceType::WorldInteraction
        || world.source.flag != InventorySourceFlag::DropItem
    {
        return;
    }
    let all = world.to_item.count > 1;
    let slot = container.slot as usize;
    if slot >= HOTBAR_SIZE {
        return;
    }
    let (is_held, is_empty) = {
        let inventory = session.player_inventory().read();
        let item = inventory.get_item(PlayerInventory::HOTBAR_START + slot);
        (slot == inventory.held_item_slot(), item.is_empty())
    };
    if is_empty {
        return;
    }
    if is_held {
        session.drop_held_item(all);
    } else {
        session.drop_hotbar_item(slot, all);
    }
}

fn use_item(session: &GeyserSession, packet: &InventoryTransactionPacket) {
    // What the client thinks it holds
    let item = session
        .item_mappings()
        .mapping_of(&packet.item_in_hand)
        .map_or("minecraft:air", |mapping| mapping.java_identifier);
    if packet.action_type <= 1 && item == "minecraft:fishing_rod" {
        // The client reels its own bobber in right away
        session.mark_fishing_hooks_retrieved_by_client();
    }
    match packet.action_type {
        0 => use_item_on_block(session, packet, item),
        1 => use_item_in_air(session, packet, item),
        3 => stab(session),
        _ => {}
    }
}

fn use_item_on_block(session: &GeyserSession, packet: &InventoryTransactionPacket, item: &str) {
    let block = &packet.block_position;
    let clicked: BlockPos = (block.x, block.y as i32, block.z);
    let (x, y, z) = clicked;
    let face = block_utils::Direction::from_ordinal(packet.block_face)
        .unwrap_or(block_utils::Direction::Down);
    let placed = get_block_position_on_face(clicked.into(), face);
    // The client already placed a block there, or thinks it used up an item
    let undo = || {
        let state = block_at(session, (placed.x, placed.y, placed.z));
        restore_correct_block_and_item(session, placed, state, packet.hotbar_slot);
    };

    let player = session.player_entity();
    if is_scaffolding_disabled() && is_god_bridging(player.base().yaw(), packet.block_face) {
        undo();
        return;
    }

    let is_repeated = session.last_interaction_time().is_some_and(|last| last.elapsed() < REPEATED_CLICK)
        && clicked == session.last_interaction_block_position()
        && packet.block_face == session.last_interaction_block_face();
    let position = player.base().position();
    session.set_last_interaction_block_position(clicked);
    session.set_last_interaction_player_position((position.x, position.y, position.z));
    session.set_last_interaction_block_face(packet.block_face);
    if is_repeated {
        update_hotbar_slot(session, packet.hotbar_slot);
        return;
    }
    // Only for clicks that count, so that a pressed button keeps on clicking
    session.set_last_interaction_time(Some(Instant::now()));

    if !holds_expected_item(session, packet) {
        undo();
        return;
    }

    let bedrock_block = clicked_bedrock_block(session, packet.block_runtime_id);
    if matches!(bedrock_block, "minecraft:frame" | "minecraft:glow_frame") {
        // Item frames are entities on Java
        if let Some(frame) = item_frame_at(session, (x, y, z)) {
            interact_with_entity(session, packet, frame.as_ref());
            return;
        }
    }

    // What follows is what the server accepts, not how far a client normally reaches
    let eyes = Vec3f::new(position.x, position.y + session.eye_height(), position.z);
    let click = &packet.click_position;
    let cursor = [click.x, click.y, click.z].map(fix_cursor_value);
    if !session.world_border().is_inside_border_boundaries(session)
        || !can_interact_with_block(session, eyes, clicked)
        || !is_cursor_on_block(cursor)
    {
        undo();
        return;
    }

    let state = BlockState::from_java_id(block_at(session, clicked));
    let Some(block) = state.block() else { return };
    // A click on another block means that the player doesn't go to bed
    player.set_pending_bed_interaction(None);
    // Java doesn't let players press a button twice
    if block.class() == BlockClass::ButtonBlock && state.is_true("powered") {
        return;
    }
    if block.class() == BlockClass::DoorBlock {
        // Updates of the lower half count again
        session.set_last_lower_door_position(None);
    }
    if block.class() == BlockClass::BedBlock || block.id() == "straw_bed" {
        player.set_pending_bed_interaction(Some(clicked_bed(clicked, state, block)));
    }
    if is_spawn_egg(item) && block.id() == "water" && state.number("level") == Some(0) {
        // Both packets together would spawn two mobs
        use_item_after_click(session, packet, state, None);
        return;
    }

    let sequence = session.world_cache().next_prediction_sequence();
    session.world_cache().mark_position_in_sequence(session, (placed.x, placed.y, placed.z));
    let [cursor_x, cursor_y, cursor_z] = cursor;
    session.send_java(ServerboundUseItemOnPacket::PACKET_ID, |buf| {
        ServerboundUseItemOnPacket::new(
            Hand::MainHand, x, y, z, java_direction(face), cursor_x, cursor_y, cursor_z, false,
            false, sequence,
        )
        .encode(buf);
    });

    let (_, held_item) = held_item(session);
    // Java uses these items with a ray of its own, so aim it at the point the client clicked
    let aim = rotation_towards(eyes, clicked, cursor);
    if !use_item_on_fluid(session, packet, item, held_item, state, block, aim) {
        return;
    }
    if let Some(flower) = block.flower().and_then(JavaBlock::by_identifier) {
        refresh_picked_flower(session, flower);
    }
    if packet.actions.is_empty()
        && session.op_permission_level() >= 2
        && session.game_mode() == GameMode::Creative.id() as u32
    {
        let editor = match &*bedrock_block {
            "minecraft:jigsaw" => Some(ContainerType::JigsawEditor),
            "minecraft:structure_block" => Some(ContainerType::StructureEditor),
            _ => None,
        };
        if let Some(editor) = editor {
            session.send_packet(&ContainerOpenPacket::for_block(1, editor, x, y, z));
        }
    }
    if JavaBlock::is_block_item(held_item) {
        session.set_last_block_place_position(Some((placed.x, placed.y, placed.z)));
        let item_id = session.player_inventory().read().item_in_hand().java_id();
        session.set_last_block_placed_item_id(Some(item_id));
    }
    session.set_interacting(true);
}

/// Java clients use an item in the air if it did nothing with the clicked block. That is how boats
/// are placed, and bottles and buckets filled. Returns `false` if the click is dealt with.
fn use_item_on_fluid(
    session: &GeyserSession,
    packet: &InventoryTransactionPacket,
    item: &str,
    held_item: &str,
    state: BlockState,
    block: &JavaBlock,
    aim: Rotation,
) -> bool {
    let is_cauldron = !session.sneaking() && block.class() == BlockClass::CauldronBlock;
    if is_boat(held_item) || matches!(held_item, "minecraft:lily_pad" | "minecraft:frogspawn") {
        use_item_after_click(session, packet, state, Some(aim));
    } else if held_item == "minecraft:glass_bottle" {
        if is_cauldron && block.id() != "water_cauldron" {
            return false;
        }
        use_item_after_click(session, packet, state, Some(aim));
    } else if item == "minecraft:powder_snow_bucket" {
        // This one is a block
        session.set_placed_bucket(true);
    } else if is_bucket(item) {
        if is_cauldron {
            return false;
        }
        session.set_placed_bucket(use_item_after_click(session, packet, state, Some(aim)));
    }
    true
}

/// Uses the item in the air after it was used on a block. Returns `false` if the block prevents it.
fn use_item_after_click(
    session: &GeyserSession,
    packet: &InventoryTransactionPacket,
    state: BlockState,
    aim: Option<Rotation>,
) -> bool {
    // The client already changed the item
    update_hotbar_slot(session, packet.hotbar_slot);
    let (stack, held_item) = held_item(session);
    if stack.amount() > 1 && matches!(held_item, "minecraft:bucket" | "minecraft:glass_bottle") {
        // It put the filled one into the first empty slot
        let slot = hotbar_and_storage()
            .find(|slot| session.player_inventory().read().get_item(*slot).is_empty());
        if let Some(slot) = slot {
            InventoryHolderRef::Player.update_slot(session, slot as i32);
        }
    }

    if !session.sneaking() {
        let has_state = |states: &std::sync::OnceLock<Box<[i32]>>| {
            states.get().is_some_and(|states| states.binary_search(&state.java_id()).is_ok())
        };
        let game_mode = session.game_mode();
        let may_build = [GameMode::Survival, GameMode::Creative]
            .iter()
            .any(|mode| game_mode == mode.id() as u32);
        if has_state(BlockRegistries::interactive())
            || may_build && has_state(BlockRegistries::interactive_may_build())
        {
            return false;
        }
    }

    match aim {
        Some(Rotation { yaw, pitch }) => session.use_item_towards(Hand::MainHand, yaw, pitch),
        None => session.use_item(Hand::MainHand),
    }
    true
}

#[derive(Debug, Clone, Copy)]
struct Rotation {
    yaw: f32,
    pitch: f32,
}

/// The rotation that looks from the eyes at the clicked point, pulled slightly into the block.
///
/// A Java server traces the ray of an item use from its own position of the player, which lags
/// behind the client by up to a tick, and from the rotation it is sent. Aiming from that position
/// makes the ray hit the block the client clicked.
fn rotation_towards(eyes: Vec3f, block: BlockPos, cursor: [f32; 3]) -> Rotation {
    let [x, y, z] = cursor.map(|it| it.clamp(0.01, 0.99));
    let dx = f64::from(block.0 as f32 + x - eyes.x);
    let dy = f64::from(block.1 as f32 + y - eyes.y);
    let dz = f64::from(block.2 as f32 + z - eyes.z);
    Rotation {
        yaw: (-dx).atan2(dz).to_degrees() as f32,
        pitch: (-dy).atan2(dx.hypot(dz)).to_degrees() as f32,
    }
}

/// Where the server puts a player who sleeps in this bed
fn clicked_bed(clicked: BlockPos, state: BlockState, block: &JavaBlock) -> PendingBedInteraction {
    let (x, y, z) = clicked;
    let head_position = match state.facing().filter(|_| state.value("part") != Some("head")) {
        Some(facing) => {
            let offset = facing.unit_vector();
            (x + offset.x, y + offset.y, z + offset.z)
        }
        None => clicked,
    };
    PendingBedInteraction {
        head_position,
        // Taken from what Java 26.3 sends
        y_offset: if block.id() == "straw_bed" { 0.375 } else { 0.6875 },
    }
}

/// Bedrock shows the flower of a pot in the inventory before the server decided about it
///
/// See <https://github.com/GeyserMC/Geyser/issues/5295>
fn refresh_picked_flower(session: &GeyserSession, flower: &JavaBlock) {
    let item = flower
        .item_identifier()
        .and_then(|item| session.item_mappings().get_by_identifier(&item))
        .map(|mapping| mapping.java_id);
    let slot = hotbar_and_storage().find(|slot| {
        let inventory = session.player_inventory().read();
        let stack = inventory.get_item(*slot);
        stack.is_empty() || Some(stack.java_id()) == item
    });
    if let Some(slot) = slot {
        InventoryHolderRef::Player.update_slot(session, slot as i32);
    }
}

fn use_item_in_air(session: &GeyserSession, packet: &InventoryTransactionPacket, item: &str) {
    let (stack, held_item) = held_item(session);
    // As long as the client doesn't know that the crossbow is loaded, it doesn't mean to fire it
    if !holds_expected_item(session, packet)
        || held_item == "minecraft:crossbow"
            && stack.has_charged_projectiles()
            && !is_loaded(&packet.item_in_hand)
    {
        update_hotbar_slot(session, packet.hotbar_slot);
        return;
    }
    // Sneaking raises the shield, and the click on the block already used the others
    if held_item == "minecraft:shield"
        || is_bucket(item)
        || is_spawn_egg(item)
        || item == "minecraft:glass_bottle"
    {
        return;
    }
    session.remember_current_book(&packet.item_in_hand);
    if held_item == "minecraft:goat_horn" && !session.world_cache().has_cooldown(session, &stack) {
        play_goat_horn(session, &stack);
    }

    session.use_item(Hand::MainHand);
    restore_skin_below_swapped_head(session, packet);

    if session.java_registries().is(&ItemTag::BUNDLES, stack.java_id()) {
        session.bundle_cache().write().await_release(session.ticks() as i64);
    }
}

/// Whether the client sees a loaded crossbow
fn is_loaded(crossbow: &ItemData) -> bool {
    let tag = nbtx::from_le_bytes::<nbtx::Value, _>(&mut crossbow.nbt_data.as_slice());
    let Ok(nbtx::Value::Compound(tag)) = tag else { return false };
    let Some(nbtx::Value::Compound(charged)) = tag.get("chargedItem") else { return false };
    matches!(charged.get("Count"), Some(nbtx::Value::Byte(count)) if *count != 0)
}

/// The player swaps an armor piece with the one in the hand. The inventory follows only once the
/// server has answered, but by then the skin has to be back.
fn restore_skin_below_swapped_head(session: &GeyserSession, packet: &InventoryTransactionPacket) {
    const ARMOR: i8 = 6;
    let ([action], [slots, ..]) = (packet.actions.as_slice(), packet.legacy_slots.as_slice()) else {
        return;
    };
    let swaps_helmet = slots.container_id == ARMOR
        && action.from_item.runtime_id != 0
        && action.from_item.count > 0
        && (0..=8).contains(&packet.hotbar_slot)
        && slots.slots.first() == Some(&0);
    if !swaps_helmet {
        return;
    }
    let helmet = session.player_inventory().read().get_item(HELMET_SLOT as usize).clone();
    if is_player_head(session, &helmet) {
        restore_original_skin(session, Avatar::own(session));
    }
}

/// The server only tells the other players about the sound
fn play_goat_horn(session: &GeyserSession, horn: &GeyserItemStack) {
    let component = horn.get_component(
        "minecraft:goat_horn",
        &session.component_cache().read(),
        DataComponentType::Instrument,
    );
    let Some(DataComponentValue::Instrument(holder)) = component else { return };
    let Some(instrument) = GeyserInstrument::from_component(&session.java_registries(), &holder) else { return };
    let position = session.player_entity().bedrock_position(session).into();
    if let Some(known) = instrument.bedrock_instrument {
        session.send_packet(
            &LevelSoundEventPacket::new(sound_events::GOAT_CALL_0 + known.bedrock_id() as u32, position)
                .with_extra_data(-1)
                .with_identifier("minecraft:player"),
        );
    } else if let Some(sound) = &instrument.sound_event {
        crate::util::sound::play_sound(session, sound, position, instrument.range / 16.0, 1.0);
    }
}

fn stab(session: &GeyserSession) {
    if can_only_stab(session) {
        session.send_player_action(PlayerActionStatus::Stab, 0, 0, 0, Direction::Down, 0);
        session.send_arm_swing();
        session.send_attack_cooldown();
    }
}

/// Whether the player holds a weapon that pierces everything in front, which is not an attack
fn can_only_stab(session: &GeyserSession) -> bool {
    let (stack, identifier) = held_item(session);
    !is_spectator(session)
        && stack.has_gathered_component(
            identifier,
            &session.component_cache().read(),
            DataComponentType::PiercingWeapon,
        )
}

fn use_item_on_entity(session: &GeyserSession, packet: &InventoryTransactionPacket) {
    if can_only_stab(session) {
        return;
    }
    let entity = session.entity_cache().read().get_entity_by_geyser_id(packet.runtime_entity_id);
    if is_spectator(session) {
        session.send_spectator_entity_action(entity.map(|entity| entity.entity_id()));
        return;
    }
    let Some(entity) = entity else { return };
    match packet.action_type {
        0 => interact_with_entity(session, packet, entity.as_ref()),
        1 if !session.is_hands_busy() => {
            // The client hits the belly of the dragon, which on Java is its body part
            let is_dragon = entity.class().is::<EnderDragonEntity>();
            session.send_entity_attack(entity.entity_id() + if is_dragon { 3 } else { 0 });
            // The animation of the client may come too late for anticheats
            session.send_arm_swing();
            session.send_attack_cooldown();
        }
        _ => {}
    }
}

fn is_spectator(session: &GeyserSession) -> bool {
    session.game_mode() == GameMode::Spectator.id() as u32
}

/// The stack in the hand on the server and its Java identifier
fn held_item(session: &GeyserSession) -> (GeyserItemStack, &str) {
    let stack = session.player_inventory().read().item_in_hand().clone();
    let identifier = session
        .item_mappings()
        .get_mapping(stack.java_id())
        .map_or("minecraft:air", |mapping| mapping.java_identifier);
    (stack, identifier)
}

/// Whether the client holds the item the server knows about
fn holds_expected_item(session: &GeyserSession, packet: &InventoryTransactionPacket) -> bool {
    let (stack, _) = held_item(session);
    let expected = ItemTranslator::bedrock_definition(session, &stack);
    let held = packet.item_in_hand.runtime_id;
    if expected != held {
        tracing::debug!(expected, held, "The client holds another item than the server knows");
    }
    expected == held
}

fn update_hotbar_slot(session: &GeyserSession, slot: i32) {
    InventoryHolderRef::Player.update_slot(session, PlayerInventory::HOTBAR_START as i32 + slot);
}

/// The slots of the player in the order in which new items fill them
fn hotbar_and_storage() -> impl Iterator<Item = usize> {
    (PlayerInventory::HOTBAR_START..PlayerInventory::HOTBAR_START + HOTBAR_SIZE)
        .chain(9..PlayerInventory::HOTBAR_START)
}

fn clicked_bedrock_block(session: &GeyserSession, runtime_id: u32) -> &'static str {
    session
        .block_mappings()
        .and_then(|mappings| Some(mappings.block(runtime_id as i32)?.identifier))
        .unwrap_or_default()
}

/// Ported from: `ItemMappings.getBuckets`
fn is_bucket(identifier: &str) -> bool {
    identifier.contains("bucket") && !identifier.contains("milk")
}

fn is_spawn_egg(identifier: &str) -> bool {
    identifier.ends_with("_spawn_egg")
}

fn is_boat(identifier: &str) -> bool {
    identifier.ends_with("_boat") || identifier.ends_with("_raft")
}

fn java_direction(direction: block_utils::Direction) -> Direction {
    match direction {
        block_utils::Direction::Down => Direction::Down,
        block_utils::Direction::Up => Direction::Up,
        block_utils::Direction::North => Direction::North,
        block_utils::Direction::South => Direction::South,
        block_utils::Direction::West => Direction::West,
        block_utils::Direction::East => Direction::East,
    }
}

fn is_scaffolding_disabled() -> bool {
    crate::geyser::Geyser::try_instance()
        .is_some_and(|geyser| geyser.config().gameplay.disable_bedrock_scaffolding)
}

/// Whether the player walks backwards towards the block that is placed, which only Bedrock allows
fn is_god_bridging(yaw: f32, face: i32) -> bool {
    match face {
        2 => yaw <= -135.0 || yaw > 135.0,
        3 => yaw <= 45.0 && yaw > -45.0,
        4 => yaw > 45.0 && yaw <= 135.0,
        5 => yaw <= -45.0 && yaw > -135.0,
        _ => false,
    }
}

/// Whether the player (at `player_position`, already raised to eye height by the caller - see
/// `BlockBreakHandler.canBreak`'s `session.getPlayerEntity().position().up(session.getEyeHeight())`
/// call site) is within block-interaction range of the block at `block_position`.
///
/// Ported from: `BedrockInventoryTransactionTranslator.canInteractWithBlock`.
pub fn can_interact_with_block(
    session: &GeyserSession,
    player_position: crate::entity::Vec3f,
    block_position: (i32, i32, i32),
) -> bool {
    use crate::entity::GeyserAttributeType;

    // ViaVersion sends this 1.20.5+ attribute also, so older servers will have correct range
    // checks.
    let block_interaction_range = session
        .player_entity()
        .attribute_value(GeyserAttributeType::BlockInteractionRange) as f64;

    is_within_interaction_range(player_position, block_position, block_interaction_range)
}

/// Pure geometry underlying [`can_interact_with_block`], split out for direct testing.
fn is_within_interaction_range(
    player_position: crate::entity::Vec3f,
    block_position: (i32, i32, i32),
    block_interaction_range: f64,
) -> bool {
    // Mojmap Player#canInteractWithBlock
    let additional_range_check = block_interaction_range + 1.0;

    // AABB.<init>(BlockPos)
    let min_x = block_position.0 as f32;
    let min_y = block_position.1 as f32;
    let min_z = block_position.2 as f32;
    let max_x = block_position.0 as f32 + 1.0;
    let max_y = block_position.1 as f32 + 1.0;
    let max_z = block_position.2 as f32 + 1.0;

    // Nothing is in reach of NaN. `Math.max` keeps it in Java, `f32::max` would take the other number.
    if player_position.x.is_nan() || player_position.y.is_nan() || player_position.z.is_nan() {
        return false;
    }

    // AABB#distanceToSqr
    let diff_x = (min_x - player_position.x).max(player_position.x - max_x).max(0.0);
    let diff_y = (min_y - player_position.y).max(player_position.y - max_y).max(0.0);
    let diff_z = (min_z - player_position.z).max(player_position.z - max_z).max(0.0);

    ((diff_x * diff_x + diff_y * diff_y + diff_z * diff_z) as f64) < (additional_range_check * additional_range_check)
}

/// Clamp Bedrock's foot-relative scaffolding cursor values into the range Java servers accept.
fn fix_cursor_value(value: f32) -> f32 {
    if value <= -0.5 {
        -0.25
    } else if value >= 2.0 {
        1.25
    } else {
        value
    }
}

/// Whether the cursor is at most half a block away from the clicked block
fn is_cursor_on_block(cursor: [f32; 3]) -> bool {
    cursor.iter().all(|it| (f64::from(*it) - 0.5).abs() < 1.0000001)
}

/// Java clients try the off hand too if the entity doesn't care about the item in the main hand.
///
/// Ported from: `BedrockInventoryTransactionTranslator.processEntityInteraction`
fn interact_with_entity(
    session: &GeyserSession,
    packet: &InventoryTransactionPacket,
    entity: &dyn Entity,
) {
    let position = entity.position();
    if !session.world_border().is_inside_boundaries(position.x, position.z) {
        return;
    }
    let click = &packet.click_position;
    let click = relative_entity_click((click.x, click.y, click.z), entity.bedrock_position());

    let cx = Cx::new(session, entity);
    let mut hands = Vec::with_capacity(2);
    for hand in [Hand::MainHand, Hand::OffHand] {
        hands.push(hand);
        if is_spectator(session) {
            continue;
        }
        let mut result = cx.class().interact_at(cx, hand);
        if !result.consumes_action() {
            result = cx.class().interact(cx, hand);
        }
        if result.consumes_action() {
            break;
        }
    }
    session.send_entity_interaction_sequence(entity.entity_id(), click, hands);
}

fn relative_entity_click(
    click: (f32, f32, f32),
    bedrock_position: crate::entity::Vec3f,
) -> (f64, f64, f64) {
    (
        f64::from(click.0 - bedrock_position.x),
        f64::from(click.1 - bedrock_position.y),
        f64::from(click.2 - bedrock_position.z),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::holder::block::block_state_id;
    use crate::session::cache::BundleData;
    use bedrock_protocol_rs::packet::{InventoryActionData, InventoryContentPacket, InventorySlotPacket, InventorySource};
    use bedrock_protocol_rs::types::{Vector3f, Vector3i};
    use bytes::{Bytes, BytesMut};
    use geyserite_protocol_java::packets::serverbound::{
        ServerboundContainerClickPacket, ServerboundPlayerActionPacket,
        ServerboundPunchPacket, ServerboundSpectatorActionPacket, ServerboundUseItemPacket,
    };

    #[test]
    fn cursor_clamp_matches_scaffolding_bridge_fix() {
        assert_eq!(fix_cursor_value(-2.0), -0.25);
        assert_eq!(fix_cursor_value(-0.5), -0.25);
        assert_eq!(fix_cursor_value(-0.49), -0.49);
        assert_eq!(fix_cursor_value(1.99), 1.99);
        assert_eq!(fix_cursor_value(2.0), 1.25);
        assert_eq!(fix_cursor_value(3.0), 1.25);
    }

    #[test]
    fn interaction_range_accepts_adjacent_block_at_default_reach() {
        // Vanilla default block interaction range is 4.5.
        let player = crate::entity::Vec3f::new(0.0, 1.62, 0.0);
        assert!(is_within_interaction_range(player, (1, 0, 0), 4.5));
    }

    #[test]
    fn nothing_is_in_reach_of_nan() {
        for (x, y, z) in [(f32::NAN, 1.62, 0.0), (0.0, f32::NAN, 0.0), (0.0, 1.62, f32::NAN)] {
            let player = crate::entity::Vec3f::new(x, y, z);
            assert!(!is_within_interaction_range(player, (0, 0, 0), 4.5), "{player:?}");
        }
    }

    #[test]
    fn interaction_range_rejects_block_far_outside_reach() {
        let player = crate::entity::Vec3f::new(0.0, 1.62, 0.0);
        assert!(!is_within_interaction_range(player, (20, 0, 0), 4.5));
    }

    #[test]
    fn interaction_range_boundary_is_range_plus_one() {
        // additionalRangeCheck = blockInteractionRange + 1.0; the AABB itself extends the
        // block's own 1x1x1 volume, so the true edge sits at roughly range + 2 blocks away
        // from the player for a block directly ahead.
        let range = 4.5_f64;
        let just_inside = crate::entity::Vec3f::new((range + 1.9) as f32, 0.5, 0.5);
        let just_outside = crate::entity::Vec3f::new((range + 2.1) as f32, 0.5, 0.5);
        assert!(is_within_interaction_range(just_inside, (0, 0, 0), range));
        assert!(!is_within_interaction_range(just_outside, (0, 0, 0), range));
    }

    /// A player at the origin with the items in these slots
    async fn session_with(items: &[(usize, &str, i32)]) -> GeyserSession {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        session.set_spawned(true);
        session.chunk_cache().write().add_empty_chunk(0, 0);
        for (slot, item, amount) in items {
            let id = session.item_mappings().get_by_identifier(item).unwrap().java_id;
            session.player_inventory_mut().set_item(*slot, GeyserItemStack::new(id, *amount));
        }
        session
    }

    fn click(session: &GeyserSession, transaction_type: InventoryTransactionType, action_type: u32) {
        let packet = InventoryTransactionPacket { action_type, ..held(session, transaction_type) };
        BedrockInventoryTransactionTranslator.translate(session, packet);
    }

    /// A transaction with what the player holds
    fn held(session: &GeyserSession, transaction_type: InventoryTransactionType) -> InventoryTransactionPacket {
        let slot = session.player_inventory().read().held_item_slot() as i32;
        InventoryTransactionPacket {
            transaction_type,
            hotbar_slot: slot,
            item_in_hand: session.item_data(&held_item(session).0),
            ..Default::default()
        }
    }

    /// Clicks on the top of the block at 1, 0, 1, which is the state
    fn click_block(session: &GeyserSession, state: &str) {
        session.chunk_cache().write().update_block(1, 0, 1, block_state_id(state));
        session.set_last_interaction_time(None);
        click_again(session);
    }

    fn click_again(session: &GeyserSession) {
        let packet = InventoryTransactionPacket {
            block_position: Vector3i { x: 1, y: 0, z: 1 },
            block_face: 1,
            click_position: Vector3f::new(0.5, 1.0, 0.5),
            ..held(session, InventoryTransactionType::ItemUse)
        };
        BedrockInventoryTransactionTranslator.translate(session, packet);
    }

    fn sent(session: &GeyserSession) -> Vec<i32> {
        session.sent_java_packets.lock().drain(..).map(|(id, _)| id).collect()
    }

    fn encoded(encode: impl FnOnce(&mut BytesMut)) -> Bytes {
        let mut buf = BytesMut::new();
        encode(&mut buf);
        buf.freeze()
    }

    const USE_ON: i32 = ServerboundUseItemOnPacket::PACKET_ID;
    const USE: i32 = ServerboundUseItemPacket::PACKET_ID;
    const STONE: &str = "minecraft:stone";
    const DISPENSER: &str = "minecraft:dispenser[facing=north,triggered=false]";

    /// What Bedrock 26.45 sends for a dropped item: the slot, then what falls into the world
    fn drop_from_hotbar(session: &GeyserSession, slot: u32, count: i32) {
        let item = |count| ItemData { runtime_id: 1, count: count as u16, ..ItemData::air() };
        let packet = InventoryTransactionPacket {
            actions: vec![
                InventoryActionData::new(InventorySource::container(0), slot, item(count), item(0)),
                InventoryActionData::new(
                    InventorySource::world_interaction(InventorySourceFlag::DropItem),
                    0,
                    item(0),
                    item(count),
                ),
            ],
            ..Default::default()
        };
        BedrockInventoryTransactionTranslator.translate(session, packet);
    }

    #[tokio::test(start_paused = true)]
    async fn clicks_on_the_same_block_are_one_if_they_are_close_together() {
        let session = session_with(&[]).await;
        click_block(&session, DISPENSER);
        assert!(sent(&session).contains(&USE_ON));
        tokio::time::advance(REPEATED_CLICK - Duration::from_millis(1)).await;
        click_again(&session);
        assert!(!sent(&session).contains(&USE_ON));
        // Only the clicks that count start the time again, so a pressed button keeps on clicking
        tokio::time::advance(Duration::from_millis(1)).await;
        click_again(&session);
        assert!(sent(&session).contains(&USE_ON));
    }

    #[tokio::test]
    async fn only_a_pot_with_a_flower_changes_what_the_client_has() {
        for (pot, slots) in [("minecraft:potted_poppy", 1), ("minecraft:flower_pot", 0)] {
            let session = session_with(&[(36, STONE, 1)]).await;
            click_block(&session, pot);
            assert_eq!(session.take_sent::<InventorySlotPacket>().len(), slots, "{pot}");
        }
    }

    #[tokio::test]
    async fn the_held_stack_is_dropped() {
        let session = session_with(&[(36, STONE, 32)]).await;
        drop_from_hotbar(&session, 0, 32);

        use PlayerActionStatus::DropItemStack;
        let expected = encoded(|buf| {
            ServerboundPlayerActionPacket::new(DropItemStack, 0, 0, 0, Direction::Down, 0).encode(buf)
        });
        let packets = session.sent_java_packets.lock();
        assert_eq!(*packets, [(ServerboundPlayerActionPacket::PACKET_ID, expected)]);
        assert!(session.player_inventory().read().item_in_hand().is_empty());
    }

    #[tokio::test]
    async fn another_hotbar_slot_is_dropped_with_a_click_and_stays_unselected() {
        let session = session_with(&[(36, STONE, 32), (39, STONE, 1)]).await;
        drop_from_hotbar(&session, 3, 1);

        assert_eq!(sent(&session), [ServerboundContainerClickPacket::PACKET_ID]);
        {
            let inventory = session.player_inventory().read();
            assert!(inventory.get_item(39).is_empty());
            assert_eq!((inventory.held_item_slot(), inventory.get_item(36).amount()), (0, 32));
        }
        // The slot is empty now, and there are only nine
        drop_from_hotbar(&session, 3, 1);
        drop_from_hotbar(&session, 40, 1);
        assert!(sent(&session).is_empty());
    }

    #[tokio::test]
    async fn dropping_the_held_item_keeps_the_selected_slot() {
        let session = session_with(&[(39, STONE, 1)]).await;
        session.switch_held_slot(3);
        sent(&session);
        drop_from_hotbar(&session, 3, 1);

        assert_eq!(sent(&session).len(), 1);
        assert_eq!(session.player_inventory().read().held_item_slot(), 3);
    }

    #[tokio::test]
    async fn a_block_is_placed_at_the_clicked_face() {
        let session = session_with(&[(36, STONE, 32)]).await;
        click_block(&session, STONE);

        let expected = encoded(|buf| {
            ServerboundUseItemOnPacket::new(
                Hand::MainHand, 1, 0, 1, Direction::Up, 0.5, 1.0, 0.5, false, false, 1,
            )
            .encode(buf)
        });
        assert_eq!(*session.sent_java_packets.lock(), [(USE_ON, expected)]);
        assert_eq!(session.last_block_place_position(), Some((1, 1, 1)));
        let id = session.item_mappings().get_by_identifier(STONE).unwrap().java_id;
        assert_eq!(session.last_block_placed_item_id(), Some(id));
        assert!(session.is_interacting());
    }

    #[tokio::test]
    async fn clicks_the_server_would_refuse_are_undone() {
        let session = session_with(&[(36, STONE, 32)]).await;
        let far = |packet: &mut InventoryTransactionPacket| packet.block_position.x = 12;
        let beside = |packet: &mut InventoryTransactionPacket| packet.click_position.x = 1.9;
        let other_item = |packet: &mut InventoryTransactionPacket| packet.item_in_hand = ItemData::air();
        let bad_slot = |packet: &mut InventoryTransactionPacket| packet.hotbar_slot = -1;
        for change in [&far as &dyn Fn(&mut _), &beside, &other_item, &bad_slot] {
            let mut packet = InventoryTransactionPacket {
                block_position: Vector3i { x: 1, y: 0, z: 1 },
                block_face: 1,
                ..held(&session, InventoryTransactionType::ItemUse)
            };
            change(&mut packet);
            session.set_last_interaction_time(None);
            BedrockInventoryTransactionTranslator.translate(&session, packet);
        }
        assert!(sent(&session).is_empty());
        assert!(!session.is_interacting());
    }

    #[tokio::test]
    async fn repeated_clicks_and_pressed_buttons_do_nothing() {
        let session = session_with(&[]).await;
        let button = "minecraft:stone_button[face=floor,facing=north,powered=";
        click_block(&session, &format!("{button}true]"));
        assert!(sent(&session).is_empty());
        click_block(&session, &format!("{button}false]"));
        assert_eq!(sent(&session), [USE_ON]);

        let again = InventoryTransactionPacket {
            block_position: Vector3i { x: 1, y: 0, z: 1 },
            block_face: 1,
            ..held(&session, InventoryTransactionType::ItemUse)
        };
        BedrockInventoryTransactionTranslator.translate(&session, again.clone());
        assert!(sent(&session).is_empty());
        BedrockInventoryTransactionTranslator
            .translate(&session, InventoryTransactionPacket { block_face: 2, ..again });
        assert_eq!(sent(&session), [USE_ON]);
    }

    #[tokio::test]
    async fn items_for_fluids_are_used_in_the_air_too() {
        for (item, block, packets, placed_bucket) in [
            ("minecraft:oak_boat", STONE, &[USE_ON, USE][..], false),
            ("minecraft:lily_pad", STONE, &[USE_ON, USE], false),
            ("minecraft:glass_bottle", STONE, &[USE_ON, USE], false),
            ("minecraft:glass_bottle", "minecraft:water_cauldron[level=3]", &[USE_ON, USE], false),
            ("minecraft:glass_bottle", "minecraft:lava_cauldron", &[USE_ON], false),
            ("minecraft:water_bucket", STONE, &[USE_ON, USE], true),
            ("minecraft:water_bucket", "minecraft:cauldron", &[USE_ON], false),
            // The block did something with the click
            ("minecraft:water_bucket", DISPENSER, &[USE_ON], false),
            ("minecraft:powder_snow_bucket", STONE, &[USE_ON], true),
            ("minecraft:cow_spawn_egg", STONE, &[USE_ON], false),
            ("minecraft:cow_spawn_egg", "minecraft:water[level=0]", &[USE], false),
            ("minecraft:stone", STONE, &[USE_ON], false),
        ] {
            let session = session_with(&[(36, item, 1)]).await;
            click_block(&session, block);
            assert_eq!(sent(&session), packets, "{item} on {block}");
            assert_eq!(session.placed_bucket(), placed_bucket, "{item} on {block}");
        }

        // Sneaking players use the item instead of the block
        let session = session_with(&[(36, "minecraft:water_bucket", 1)]).await;
        session.set_sneaking(true);
        click_block(&session, DISPENSER);
        assert_eq!(sent(&session), [USE_ON, USE]);
    }

    #[tokio::test]
    async fn boats_are_aimed_at_the_clicked_point() {
        let session = session_with(&[(36, "minecraft:oak_boat", 1)]).await;
        click_block(&session, STONE);
        let eyes = Vec3f::new(0.0, session.player_entity().base().position().y + session.eye_height(), 0.0);
        let Rotation { yaw, pitch } = rotation_towards(eyes, (1, 0, 1), [0.5, 1.0, 0.5]);
        assert!((yaw + 45.0).abs() < 0.01, "{yaw}");
        let expected =
            encoded(|buf| ServerboundUseItemPacket::new(Hand::MainHand, 2, yaw, pitch).encode(buf));
        assert_eq!(session.sent_java_packets.lock()[1], (USE, expected));
    }

    /// Ported from: `BedrockInventoryTransactionTranslatorTest.rotationTowardsAimsAtTheClickedPoint`
    #[test]
    fn rotation_towards_aims_at_the_clicked_point() {
        let eyes = Vec3f::new(0.3, 65.62, -0.8);
        // Points on the top, side and bottom of blocks around the player
        for (block, click) in [
            ((2, 63, 3), [0.25, 1.0, 0.75]),
            ((-4, 65, 0), [1.0, 0.5, 0.2]),
            ((1, 68, -2), [0.6, 0.0, 0.4]),
        ] {
            let Rotation { yaw, pitch } = rotation_towards(eyes, block, click);
            let (yaw, pitch) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
            // Java's view vector, from Entity#calculateViewVector
            let direction = [-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos()];
            let target = [
                block.0 as f32 + click[0] - eyes.x,
                block.1 as f32 + click[1] - eyes.y,
                block.2 as f32 + click[2] - eyes.z,
            ]
            .map(f64::from);
            let length = target.iter().map(|it| it * it).sum::<f64>().sqrt();
            for (expected, actual) in target.iter().zip(direction) {
                assert!((expected / length - actual).abs() < 0.01, "{block:?}: {direction:?}");
            }
        }
    }

    #[tokio::test]
    async fn a_clicked_bed_is_known_until_the_next_block() {
        let session = session_with(&[]).await;
        let target = || {
            let bed = session.player_entity().pending_bed_interaction();
            bed.map(|bed| bed.expected_teleport_position())
        };
        click_block(&session, "minecraft:red_bed[facing=east,occupied=false,part=foot]");
        assert_eq!(target(), Some((2.5, 0.6875, 1.5)), "the head is one block further");
        click_block(&session, "minecraft:red_bed[facing=east,occupied=false,part=head]");
        assert_eq!(target(), Some((1.5, 0.6875, 1.5)));
        click_block(&session, STONE);
        assert_eq!(target(), None);
    }

    #[tokio::test]
    async fn a_crossbow_that_the_client_does_not_know_as_loaded_is_not_fired() {
        let session = session_with(&[(36, "minecraft:crossbow", 1), (37, "minecraft:arrow", 1)]).await;
        let unloaded = held(&session, InventoryTransactionType::ItemUse);
        let arrow = session.player_inventory().read().get_item(37).java_id();
        let arrow = geyserite_protocol_java::data::ItemStackTemplate {
            item_id: arrow,
            count: 1,
            data_components: Default::default(),
        };
        let mut crossbow = held_item(&session).0;
        crossbow
            .components_mut()
            .put(DataComponentType::ChargedProjectiles, DataComponentValue::ItemStackList(vec![arrow]));
        session.player_inventory_mut().set_item(36, crossbow);
        let mut loaded = held(&session, InventoryTransactionType::ItemUse);
        loaded.action_type = 1;

        let unloaded = InventoryTransactionPacket {
            action_type: 1,
            item_in_hand: ItemData { nbt_data: unloaded.item_in_hand.nbt_data, ..loaded.item_in_hand.clone() },
            ..loaded.clone()
        };
        BedrockInventoryTransactionTranslator.translate(&session, unloaded);
        assert!(sent(&session).is_empty());
        BedrockInventoryTransactionTranslator.translate(&session, loaded);
        assert_eq!(sent(&session), [USE]);
    }

    #[tokio::test]
    async fn only_items_without_a_target_are_used_in_the_air() {
        for (item, is_used) in [
            ("minecraft:bow", true),
            ("minecraft:milk_bucket", true),
            ("minecraft:goat_horn", true),
            ("minecraft:shield", false),
            ("minecraft:lava_bucket", false),
            ("minecraft:glass_bottle", false),
            ("minecraft:pig_spawn_egg", false),
        ] {
            let session = session_with(&[(36, item, 1)]).await;
            click(&session, InventoryTransactionType::ItemUse, 1);
            assert_eq!(sent(&session), if is_used { &[USE][..] } else { &[] }, "{item}");
        }
    }

    #[tokio::test]
    async fn horns_that_bedrock_lacks_play_their_sound() {
        use bedrock_protocol_rs::packet::PlaySoundPacket;
        use geyserite_protocol_java::data::component::{DataComponents, Instrument, InstrumentHolder};
        use geyserite_protocol_java::data::Sound;

        let session = GeyserSession::for_test().await;
        let mut components = DataComponents::new();
        let instrument = Instrument {
            sound_event: Sound::Custom { name: "minecraft:entity.parrot.imitate.evoker".to_string(), range: None },
            use_duration: 7.0,
            range: 32.0,
            durability_damage: 0,
            description: r#""Horn""#.to_string(),
        };
        let instrument = DataComponentValue::Instrument(Box::new(InstrumentHolder::Custom(instrument)));
        components.put(DataComponentType::Instrument, instrument);
        play_goat_horn(&session, &GeyserItemStack::with_data_components(1, 1, components));

        let sent = &session.take_sent::<PlaySoundPacket>()[0];
        let expected = ("mob.evocation_illager.cast_spell", 2.0 * 0.6, 1.8);
        assert_eq!((sent.sound.as_str(), sent.volume, sent.pitch), expected);
    }

    #[tokio::test]
    async fn a_click_does_not_send_the_contents_of_a_bundle_again() {
        let session = session_with(&[]).await;
        let id = |item| session.item_mappings().get_by_identifier(item).unwrap().java_id;
        let mut bundle = GeyserItemStack::new(id("minecraft:bundle"), 1);
        let contents = vec![GeyserItemStack::new(id(STONE), 3)];
        bundle.set_bundle_data(Some(BundleData::with_contents(contents)));
        session.set_player_inventory_item(36, bundle);
        let packet = InventoryTransactionPacket {
            action_type: 1,
            ..held(&session, InventoryTransactionType::ItemUse)
        };
        assert_eq!(session.take_sent::<InventoryContentPacket>().len(), 1);

        BedrockInventoryTransactionTranslator.translate(&session, packet);
        assert!(sent(&session).contains(&USE));
        assert!(session.take_sent::<InventoryContentPacket>().is_empty());
    }

    #[tokio::test]
    async fn releasing_an_item_stops_its_use() {
        let session = session_with(&[(36, "minecraft:bow", 1)]).await;
        session.player_entity().base().set_flag(EntityFlag::UsingItem, true);
        click(&session, InventoryTransactionType::ItemRelease, 0);
        assert_eq!(sent(&session), [ServerboundPlayerActionPacket::PACKET_ID]);
        assert!(!session.player_entity().base().get_flag(EntityFlag::UsingItem));
    }

    #[tokio::test]
    async fn spears_stab_and_spectators_spectate() {
        const ACTION: i32 = ServerboundPlayerActionPacket::PACKET_ID;
        const PUNCH: i32 = ServerboundPunchPacket::PACKET_ID;
        let session = session_with(&[(36, "minecraft:iron_spear", 1)]).await;
        click(&session, InventoryTransactionType::ItemUse, 3);
        assert_eq!(sent(&session), [ACTION, PUNCH]);
        click(&session, InventoryTransactionType::ItemUseOnEntity, 1);
        assert!(sent(&session).is_empty());

        session.set_game_mode(GameMode::Spectator.id() as u32);
        click(&session, InventoryTransactionType::ItemUse, 3);
        click(&session, InventoryTransactionType::ItemUseOnEntity, 1);
        let nobody = encoded(|buf| ServerboundSpectatorActionPacket::new(None).encode(buf));
        let packets = session.sent_java_packets.lock();
        assert_eq!(*packets, [(ServerboundSpectatorActionPacket::PACKET_ID, nobody)]);
    }

    #[test]
    fn god_bridging_is_looking_away_from_the_placed_block() {
        assert!(is_god_bridging(180.0, 2) && !is_god_bridging(0.0, 2));
        assert!(is_god_bridging(0.0, 3) && !is_god_bridging(90.0, 3));
        assert!(is_god_bridging(90.0, 4) && is_god_bridging(-90.0, 5));
        assert!(!is_god_bridging(0.0, 1));
    }

    #[test]
    fn entity_click_is_relative_to_bedrock_offset_position() {
        let relative = relative_entity_click(
            (10.0, 65.0, -3.0),
            crate::entity::Vec3f::new(8.5, 64.25, -5.0),
        );
        assert_eq!(relative, (1.5, 0.75, 2.0));
    }
}
