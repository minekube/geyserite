//! Where the player of a session is, and what their body does
//!
//! Ported from: org/geysermc/geyser/entity/type/player/SessionPlayerEntity.java
//! Ported from: org/geysermc/geyser/entity/type/player/AvatarEntity.java

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bedrock_protocol_rs::packet::{MoveMode, MovePlayerPacket, SetEntityMotionPacket, TeleportationCause};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use geyserite_protocol_java::data::{DataComponentType, Effect, EquipmentSlot};
use geyserite_protocol_java::packets::clientbound::{BlockPos, GlobalPos};
use geyserite_protocol_java::packets::serverbound::Hand;
use parking_lot::Mutex;
use tokio::time::Instant;

use super::class::vehicle::BoatEntity;
use super::class::{Cx, PlayerClass};
use super::player::{SessionPlayerEntity, PLAYER_OFFSET};
use super::{Entity, EntityFlag, Pose, Vec3f};
use crate::input::InputLocksFlag;
use crate::inventory::GeyserItemStack;
use crate::level::block::java_block::BlockClass;
use crate::level::block::BlockState;
use crate::level::physics::CollisionManager;
use crate::origin::Shift;
use crate::session::cache::tags::BlockTag;
use crate::session::GeyserSession;

const WIDTH: f32 = 0.6;
/// Emotes that come faster are not shown to others
const EMOTE_COOLDOWN: Duration = Duration::from_millis(500);

#[derive(Default)]
pub(super) struct Body {
    /// Java never wraps the yaw at 180 degrees, but Bedrock does
    java_yaw: Mutex<f32>,
    uses_off_hand: AtomicBool,
    pending_bed_interaction: Mutex<Option<PendingBedInteraction>>,
    bed_position: Mutex<Option<(i32, i32, i32)>>,
    /// The world the player last died in
    death_world: Mutex<Option<String>>,
    inside_scaffolding: AtomicBool,
    riding_in_front: AtomicBool,
    last_emote: Mutex<Option<Instant>>,
}

/// A bed the player clicked on.
///
/// Java teleports a player who goes to sleep to the head of the bed before anything else tells
/// about the sleep. The Bedrock client would wake up from that, so such a teleport has to be
/// recognized by its target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PendingBedInteraction {
    pub head_position: (i32, i32, i32),
    pub y_offset: f64,
}

impl PendingBedInteraction {
    pub fn expected_teleport_position(&self) -> (f64, f64, f64) {
        let (x, y, z) = self.head_position;
        (f64::from(x) + 0.5, f64::from(y) + self.y_offset, f64::from(z) + 0.5)
    }
}

impl SessionPlayerEntity {
    pub fn java_yaw(&self) -> f32 {
        *self.body.java_yaw.lock()
    }

    pub fn set_java_yaw(&self, yaw: f32) {
        *self.body.java_yaw.lock() = yaw;
    }

    pub fn set_rotation(&self, yaw: f32, pitch: f32, head_yaw: f32) {
        self.base().set_rotation(yaw, pitch, head_yaw);
        self.set_java_yaw(yaw);
    }

    /// The hand whose item is in use, or was the last time
    pub fn used_item_hand(&self) -> Hand {
        if self.body.uses_off_hand.load(Ordering::Acquire) {
            Hand::OffHand
        } else {
            Hand::MainHand
        }
    }

    pub fn set_used_item_hand(&self, hand: Hand) {
        self.body.uses_off_hand.store(hand == Hand::OffHand, Ordering::Release);
    }

    pub fn pending_bed_interaction(&self) -> Option<PendingBedInteraction> {
        *self.body.pending_bed_interaction.lock()
    }

    /// Only for [`crate::origin`]
    pub fn shift_pending_bed_interaction(&self, by: Shift) {
        if let Some(bed) = self.body.pending_bed_interaction.lock().as_mut() {
            bed.head_position = by.block(bed.head_position);
        }
    }

    pub fn set_pending_bed_interaction(&self, interaction: Option<PendingBedInteraction>) {
        *self.body.pending_bed_interaction.lock() = interaction;
    }

    /// Whether others may see an emote of the player. That starts the wait for the next one.
    pub fn start_emote(&self) -> bool {
        let mut last = self.body.last_emote.lock();
        let is_allowed = last.is_none_or(|last| last.elapsed() >= EMOTE_COOLDOWN);
        if is_allowed {
            *last = Some(Instant::now());
        }
        is_allowed
    }

    pub fn is_inside_scaffolding(&self) -> bool {
        self.body.inside_scaffolding.load(Ordering::Acquire)
    }

    pub fn set_inside_scaffolding(&self, inside: bool) {
        self.body.inside_scaffolding.store(inside, Ordering::Release);
    }

    /// Whether the player sits in the front seat, and so controls a boat with two riders
    pub fn is_riding_in_front(&self) -> bool {
        self.body.riding_in_front.load(Ordering::Acquire)
    }

    pub fn set_riding_in_front(&self, in_front: bool) {
        self.body.riding_in_front.store(in_front, Ordering::Release);
    }

    /// How much higher the position of the player is on Bedrock
    pub fn offset(&self) -> f32 {
        if self.bed_position().is_some() && self.base().get_flag(EntityFlag::Sleeping) {
            0.2
        } else {
            self.base().offset_override().unwrap_or(PLAYER_OFFSET)
        }
    }

    /// Where Bedrock should have the player: at the target of a teleport until it is confirmed
    pub fn bedrock_position(&self, session: &GeyserSession) -> Vec3f {
        let position =
            session.unconfirmed_teleport().map_or_else(|| self.position(), |teleport| teleport.adjusted_position);
        position.up(self.offset())
    }

    pub fn set_position(&self, session: &GeyserSession, position: Vec3f) {
        session.collision_manager().move_player_bounding_box(self, position);
        self.base().set_position(position);
        self.leave_void(session);
    }

    /// Takes over the position the client sent, which the collision already used
    pub fn set_position_from_bedrock(&self, session: &GeyserSession, position: Vec3f) {
        let offset = self.vehicle_entity(session).map_or_else(|| self.offset(), |it| it.bedrock_offset());
        self.base().set_position(position.down(offset));
        self.leave_void(session);
    }

    /// The player only goes through blocks while they are in the void
    fn leave_void(&self, session: &GeyserSession) {
        if session.no_clip() && self.position().y >= (session.bedrock_dimension_type().min_y - 5) as f32 {
            session.set_no_clip(false);
        }
    }

    /// Moves the player, on the client too
    ///
    /// Ported from: `PlayerEntity.moveAbsoluteRaw`
    #[expect(clippy::too_many_arguments, reason = "the ones of Java")]
    pub fn move_absolute(
        &self,
        session: &GeyserSession,
        position: Vec3f,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        on_ground: bool,
        teleported: bool,
    ) {
        self.set_position(session, position);
        self.set_rotation(yaw, pitch, head_yaw);
        self.base().set_on_ground(on_ground);
        self.send_teleport(session);
        self.move_shoulder_parrots(session, teleported);
    }

    fn send_teleport(&self, session: &GeyserSession) {
        session.send_packet(&MovePlayerPacket {
            runtime_entity_id: self.geyser_id(),
            position: self.bedrock_position(session).into(),
            rotation: self.base().bedrock_rotation().into(),
            on_ground: self.base().is_on_ground(),
            mode: MoveMode::Teleport,
            teleportation_cause: TeleportationCause::Behavior,
            ..Default::default()
        });
    }

    pub fn send_motion(&self, session: &GeyserSession) {
        session.send_packet(&SetEntityMotionPacket::new(self.geyser_id(), self.base().motion().into()));
    }

    /// Turns the player on the client. `MoveMode::Normal` would ignore the rotation.
    pub fn update_own_rotation(&self, session: &GeyserSession, yaw: f32, pitch: f32, head_yaw: f32) {
        self.set_rotation(yaw, pitch, head_yaw);
        // It would dismount the player
        if self.is_in_vehicle() {
            return;
        }
        self.send_teleport(session);
        // The player should only turn, not stop
        self.send_motion(session);
    }

    /// Where the recovery compass points to
    pub fn set_last_death_position(&self, session: &GeyserSession, position: Option<&GlobalPos>) {
        let data = |id, value| self.base().set_entity_data(id, value);
        if let Some(GlobalPos { dimension, position }) = position {
            let BlockPos { x, y, z } = *position;
            data(entity_data_id::PLAYER_LAST_DEATH_POS, EntityDataValue::Vector3i(x, y, z));
            *self.body.death_world.lock() = Some(dimension.clone());
            self.sync_death_world(session);
        }
        let has_died = EntityDataValue::Byte(position.is_some().into());
        data(entity_data_id::PLAYER_HAS_DIED, has_died);
    }

    /// Tells the client whether the player died in the world they are in. The client only knows
    /// dimensions, and a server can have many worlds of the same one.
    pub fn sync_death_world(&self, session: &GeyserSession) {
        let world = session.world_name();
        let death_world = self.body.death_world.lock();
        let Some(death_world) = death_world.as_ref().filter(|_| !world.is_empty()) else { return };
        let mut dimension = session.bedrock_dimension();
        if *death_world != world {
            // Another one, no matter which
            dimension = (dimension + 1) % 3;
        }
        self.base().set_entity_data(entity_data_id::PLAYER_LAST_DEATH_DIMENSION, EntityDataValue::Int(dimension));
    }

    /// Makes the body that of a new player, after a death or when another server takes over.
    pub fn reset_metadata(&self, session: &GeyserSession) {
        let base = self.base();
        base.reset_flags();
        base.set_scale(1.0);
        base.set_attribute_scale(1.0);
        base.set_silent(false);
        let cx = Cx::new(session, self);
        cx.class().initialize_metadata(cx);
        let player = cx.class().find::<PlayerClass>().expect("it is a player");
        player.set_left_parrot(cx, None);
        player.set_right_parrot(cx, None);
        // Java forgets this one, and then collides with the size from the server before
        let collision = session.collision_manager();
        collision.set_scale(1.0);
        collision.resize_player_bounding_box(self);
        self.set_used_item_hand(Hand::MainHand);

        self.reset_absorption(session);

        // Reset effect display data
        self.base().set_entity_data(entity_data_id::FREEZING_EFFECT_STRENGTH, EntityDataValue::Float(0.0));
        self.base().set_entity_data(entity_data_id::EFFECT_AMBIENCE, EntityDataValue::Byte(0));
        self.base().set_entity_data(entity_data_id::VISIBLE_MOB_EFFECTS, EntityDataValue::Long(0));
    }

    /// Sends everything that changed about the player to the client
    pub fn update_bedrock_metadata(&self, session: &GeyserSession) {
        if self.base().is_valid() && (self.base().is_metadata_dirty() || self.base().flags_dirty()) {
            super::send_dirty_entity_data(session, self);
        }
    }

    /// The parrots on the shoulders are entities of their own on Bedrock
    pub fn move_shoulder_parrots(&self, session: &GeyserSession, teleported: bool) {
        let cx = Cx::new(session, self);
        cx.class().find::<PlayerClass>().expect("it is a player").move_parrots(cx, teleported);
    }

    pub fn show_shoulder_parrots_again(&self, session: &GeyserSession) {
        let cx = Cx::new(session, self);
        cx.class().find::<PlayerClass>().expect("it is a player").show_parrots_again(cx);
    }

    pub fn set_java_flags(&self, session: &GeyserSession, flags: i8) {
        // Spectators don't need them, and the client doesn't show everything right with them
        if session.is_spectator() {
            return;
        }
        let has = |bit: u8| flags as u8 & bit != 0;
        self.base().set_flag(EntityFlag::OnFire, has(0x01));
        if has(0x02) {
            session.start_sneaking(false);
        } else {
            session.set_should_send_sneak(false);
            session.stop_sneaking(false);
        }
        self.base().set_flag(EntityFlag::Sprinting, has(0x08));
        // Swimming comes with the pose
        self.base().set_flag(EntityFlag::Gliding, has(0x80));
        self.base().set_flag(EntityFlag::Invisible, has(0x20));
    }

    pub fn bed_position(&self) -> Option<(i32, i32, i32)> {
        *self.body.bed_position.lock()
    }

    pub fn set_bed_position(&self, session: &GeyserSession, position: Option<(i32, i32, i32)>) {
        *self.body.bed_position.lock() = position;
        if let Some((x, y, z)) = position {
            self.base().set_entity_data(entity_data_id::BED_POSITION, EntityDataValue::Vector3i(x, y, z));
            let on_bed = Vec3f::new(x as f32 + 0.5, y as f32 + 0.6875, z as f32 + 0.5);
            self.set_position(session, on_bed);
        }
        // This starts the sleep, the pose is optional. It has to be a byte.
        let sleeps = if position.is_some() { 2 } else { 0 };
        self.base().set_entity_data(entity_data_id::PLAYER_FLAGS, EntityDataValue::Byte(sleeps));
    }

    /// The pose for what the player currently does. Java checks if there is space for it, but the
    /// client already did that.
    ///
    /// Ported from: `PlayerEntity.getDesiredPose`
    pub fn desired_pose(&self, session: &GeyserSession) -> Pose {
        let has = |flag| self.base().get_flag(flag);
        if self.bed_position().is_some() {
            Pose::Sleeping
        } else if has(EntityFlag::Swimming) || has(EntityFlag::Crawling) {
            Pose::Swimming
        } else if has(EntityFlag::Gliding) {
            Pose::FallFlying
        } else if has(EntityFlag::DamageNearbyMobs) {
            Pose::SpinAttack
        } else if has(EntityFlag::Sneaking) && !session.flying() {
            Pose::Sneaking
        } else {
            Pose::Standing
        }
    }

    /// The pose the Java server gave the player
    pub fn set_pose(&self, session: &GeyserSession, pose: Pose) {
        let base = self.base();
        // Gliding comes with the flags of the entity instead
        base.set_flag(EntityFlag::Sleeping, pose == Pose::Sleeping);
        self.set_dimensions_from_pose(session, pose);

        // Java has the same pose for both
        let in_water = CollisionManager::is_player_touching_water(session);
        base.set_flag(EntityFlag::Swimming, pose == Pose::Swimming && in_water);
        base.set_flag(EntityFlag::Crawling, pose == Pose::Swimming && !in_water);

        if session.pose() != pose {
            session.set_pose(pose);
            self.update_bedrock_metadata(session);
        }
    }

    pub fn set_dimensions_from_pose(&self, session: &GeyserSession, pose: Pose) {
        let (width, height) = match pose {
            Pose::Sneaking => (WIDTH, 1.5),
            Pose::FallFlying | Pose::SpinAttack | Pose::Swimming => (WIDTH, 0.6),
            Pose::Dying | Pose::Sleeping => (0.2, 0.2),
            _ => (WIDTH, 1.8),
        };
        let base = self.base();
        if base.bounding_box_width() != width {
            base.set_bounding_box_width(width);
        }
        if base.bounding_box_height() != height {
            base.set_bounding_box_height(height);
            session.collision_manager().resize_player_bounding_box(self);
        }
    }

    pub fn block_at_feet(&self, session: &GeyserSession) -> BlockState {
        session.block_at(self.position().block())
    }

    /// How fast the player goes up with a jump
    pub fn jump_velocity(&self, session: &GeyserSession) -> f32 {
        let below = session.block_at(self.position().down(0.1).block());
        let is_honey = below.block().is_some_and(|block| block.id() == "honey_block");
        let velocity = if is_honey { 0.42 * 0.6 } else { 0.42 };
        velocity + 0.1 * session.effect_cache().read().jump_power() as f32
    }

    pub fn is_on_climbable_block(&self, session: &GeyserSession) -> bool {
        if session.is_spectator() {
            return false;
        }
        let (x, y, z) = self.position().block();
        let state = session.block_at((x, y, z));
        let Some(block) = state.block() else { return false };
        if session.java_registries().is(&BlockTag::CLIMBABLE, block.registry_id()) {
            return true;
        }
        // An open trapdoor continues the ladder below it
        block.class() == BlockClass::TrapDoorBlock && state.is_true("open") && {
            let below = session.block_at((x, y - 1, z));
            below.block().is_some_and(|block| block.id() == "ladder") && below.value("facing") == state.value("facing")
        }
    }

    pub fn can_start_gliding(&self, session: &GeyserSession) -> bool {
        if session.effect_cache().read().has_effect(Effect::Levitation)
            || self.is_on_climbable_block(session)
            || self.base().is_on_ground()
            || CollisionManager::is_player_touching_water(session)
        {
            return false;
        }

        // Nobody waits for the inventory while the components are read
        let (chest, others) = {
            let inventory = session.player_inventory().read();
            let others = [
                (EquipmentSlot::MainHand, inventory.item_in_hand().clone()),
                (EquipmentSlot::OffHand, inventory.offhand().clone()),
                (EquipmentSlot::Boots, inventory.get_item(8).clone()),
                (EquipmentSlot::Leggings, inventory.get_item(7).clone()),
                (EquipmentSlot::Helmet, inventory.get_item(5).clone()),
            ];
            (inventory.get_item(6).clone(), others)
        };
        let glides = |slot, item: &GeyserItemStack| {
            item.has_component(DataComponentType::Glider)
                && item.is_equippable_in(slot)
                && !item.next_damage_will_break()
        };
        if glides(EquipmentSlot::Chestplate, &chest) {
            return true;
        }
        // The client only glides with an elytra on the chest, which is what it sees in every glider
        // there. It can lack the component to glide, but then another item can have it.
        session.item_mappings().get_by_identifier("minecraft:elytra").is_some_and(|it| it.java_id == chest.java_id())
            && others.iter().any(|(slot, item)| glides(*slot, item))
    }

    pub fn vehicle_entity(&self, session: &GeyserSession) -> Option<std::sync::Arc<dyn Entity>> {
        session.entity_cache().read().get_entity_by_geyser_id(self.vehicle()?)
    }

    /// The player got on a vehicle or left it
    pub(super) fn set_vehicle(&self, session: &GeyserSession, vehicle_id: Option<u64>) {
        let vehicle = vehicle_id.and_then(|id| session.entity_cache().read().get_entity_by_geyser_id(id));
        let vehicle = vehicle.as_deref();
        // A player in front of a boat would clip into it with the size it has on Java, so it's
        // bigger. But the rider needs the real size, or the boat stops before it touches a block.
        if let Some(boat) = vehicle.filter(|it| is_boat(*it)) {
            resize(session, boat, 1.375, 0.5625);
        } else if vehicle_id.is_none() {
            let old = self.vehicle_entity(session).filter(|it| is_boat(it.as_ref()));
            if let Some(boat) = old {
                resize(session, boat.as_ref(), boat.definition().width, boat.definition().height);
            }
        }
        if vehicle_id.is_some() {
            self.set_removed_player_vehicle_id(None);
        }
        self.base().set_vehicle(vehicle_id);
        // Only the one they are on moves on our side, no matter which one the server took them from
        if session.mounted_vehicle_id() != vehicle_id {
            session.park_client_vehicle();
        }
        self.lock_jump_in_vehicle(session, vehicle);
    }

    /// Bedrock players leave a vehicle with a jump, Java players can't. So they may only press it
    /// if it makes the vehicle jump.
    pub fn lock_jump_in_vehicle(&self, session: &GeyserSession, vehicle: Option<&dyn Entity>) {
        let is_locked = vehicle.is_some_and(|vehicle| {
            let cx = Cx::new(session, vehicle);
            cx.class().does_jump_dismount(cx)
        });
        session.set_input_lock(InputLocksFlag::Jump, is_locked);
        session.update_input_locks();
    }

    /// Sets how much air is left, in ticks
    pub fn set_air_supply(&self, amount: i32) {
        // The client needs the flag since 1.21, or it shows no bubbles. With it, they pop.
        let last = self.last_air_supply.swap(amount, Ordering::AcqRel);
        self.base().set_flag(EntityFlag::Breathing, amount >= last);
        self.base().set_air_supply(amount);
    }
}

fn is_boat(entity: &dyn Entity) -> bool {
    entity.class().is::<BoatEntity>()
}

fn resize(session: &GeyserSession, entity: &dyn Entity, width: f32, height: f32) {
    let cx = Cx::new(session, entity);
    cx.set_dimensions(width, height);
    cx.update_bedrock_metadata();
}
