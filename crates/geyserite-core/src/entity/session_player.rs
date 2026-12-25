//! Where the player of a session is, and what their body does
//!
//! Ported from: org/geysermc/geyser/entity/type/player/SessionPlayerEntity.java
//! Ported from: org/geysermc/geyser/entity/type/player/AvatarEntity.java

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use bedrock_protocol_rs::packet::{
    MoveMode, MovePlayerPacket, SetEntityMotionPacket, TeleportationCause, UpdateAttributesPacket,
};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use geyserite_protocol_java::data::{
    DataComponentType, DataComponentValue, Effect, EquipmentSlot,
};
use geyserite_protocol_java::packets::clientbound::{BlockPos, GlobalPos};
use geyserite_protocol_java::packets::serverbound::Hand;
use parking_lot::Mutex;

use super::player::{AttributeData, AttributeType, SessionPlayerEntity, PLAYER_OFFSET};
use super::class::vehicle::BoatEntity;
use super::class::{Cx, PlayerClass};
use super::{BedrockAttribute, Entity, EntityBase, EntityFlag, GeyserAttributeType, Pose, Vec3f};
use crate::translator::protocol::java::update_attributes::JavaAttributeType;
use crate::input::InputLocksFlag;
use crate::level::block::java_block::BlockClass;
use crate::level::block::BlockState;
use crate::level::physics::CollisionManager;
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
        if self.body.uses_off_hand.load(Ordering::Acquire) { Hand::OffHand } else { Hand::MainHand }
    }

    pub fn set_used_item_hand(&self, hand: Hand) {
        self.body.uses_off_hand.store(hand == Hand::OffHand, Ordering::Release);
    }

    pub fn pending_bed_interaction(&self) -> Option<PendingBedInteraction> {
        *self.body.pending_bed_interaction.lock()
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
        let position = session
            .unconfirmed_teleport()
            .map_or_else(|| self.position(), |teleport| teleport.adjusted_position);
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
        session.send_packet(&SetEntityMotionPacket::new(
            self.geyser_id(),
            self.base().motion().into(),
        ));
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

    pub fn send_attributes(&self, session: &GeyserSession) {
        session.send_packet(&UpdateAttributesPacket {
            runtime_entity_id: self.geyser_id(),
            attributes: self.attributes_list(),
            tick: 0,
        });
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

    /// Reset all attributes to defaults
    pub fn reset_attributes(&self, session: &GeyserSession) {
        let mut attrs = self.attributes.write();
        attrs.clear();
        attrs.insert(
            AttributeType::Health,
            AttributeData::default_for(AttributeType::Health),
        );
        attrs.insert(
            AttributeType::Hunger,
            AttributeData::default_for(AttributeType::Hunger),
        );
        attrs.insert(
            AttributeType::Saturation,
            AttributeData::default_for(AttributeType::Saturation),
        );
        attrs.insert(
            AttributeType::MovementSpeed,
            AttributeData::default_for(AttributeType::MovementSpeed),
        );
        drop(attrs);
        let movement_speed = AttributeData::default_for(AttributeType::MovementSpeed);
        self.send_attribute(session, AttributeType::MovementSpeed, movement_speed);
    }

    pub(crate) fn send_attribute(&self, session: &GeyserSession, it: AttributeType, data: AttributeData) {
        let mut packet = UpdateAttributesPacket::new(self.geyser_id());
        packet.attributes.push(it.to_bedrock(data));
        session.send_packet(&packet);
    }

    /// What the client knows about the player before the server says anything about them
    ///
    /// Ported from: `SessionPlayerEntity.initializeMetadata`
    pub(super) fn initialize_metadata(base: &EntityBase) {
        base.reset_flags();
        // Out of a block the player is stuck in, they are pushed slowly and not at once
        base.set_flag(EntityFlag::PushTowardsClosestSpace, true);
        // The client plays the sounds of its own player
        base.set_flag(EntityFlag::Silent, false);
        base.set_nametag_always_show(true);
        base.set_entity_data(entity_data_id::COLOR, EntityDataValue::Byte(0));
        base.set_entity_data(entity_data_id::STRUCTURAL_INTEGRITY, EntityDataValue::Int(1));
        // Java hides all layers of the skin until the server says something else
        base.set_entity_data(entity_data_id::MARK_VARIANT, EntityDataValue::Int(0xff));
    }

    /// Reset entity metadata
    ///
    /// Called on server switching / respawn to clear effects and visual state.
    pub fn reset_metadata(&self, session: &GeyserSession) {
        // Reset base entity fields. Note: this is the local session player - their own nametag
        // is never rendered back to them by Bedrock, so (unlike `PlayerEntity::reset_metadata`
        // below, for *other* players) there's no `username` to fall back to here.
        self.base().set_nametag(String::new());
        self.base().set_silent(false);
        Self::initialize_metadata(self.base());
        self.base().set_scale(1.0);
        self.base().set_attribute_scale(1.0);
        session.collision_manager().set_scale(1.0);
        self.set_dimensions_from_pose(session, Pose::Standing);
        let cx = Cx::new(session, self);
        let class = cx.class().find::<PlayerClass>().expect("it is a player");
        class.set_left_parrot(cx, None);
        class.set_right_parrot(cx, None);

        self.set_used_item_hand(Hand::MainHand);
        self.set_air_supply(self.base().air_supply_max().into());

        // Absorption is metadata in java edition
        self.attributes.write().remove(&AttributeType::Absorption);
        let no_absorption = AttributeData { current: 0.0, ..AttributeData::default_for(AttributeType::Absorption) };
        self.send_attribute(session, AttributeType::Absorption, no_absorption);

        // Reset effect display data
        self.base().set_entity_data(
            entity_data_id::FREEZING_EFFECT_STRENGTH,
            EntityDataValue::Float(0.0),
        );
        self.base()
            .set_entity_data(entity_data_id::EFFECT_AMBIENCE, EntityDataValue::Byte(0));
        self.base().set_entity_data(
            entity_data_id::VISIBLE_MOB_EFFECTS,
            EntityDataValue::Long(0),
        );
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
            self.base()
                .set_entity_data(entity_data_id::BED_POSITION, EntityDataValue::Vector3i(x, y, z));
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
            below.block().is_some_and(|block| block.id() == "ladder")
                && below.value("facing") == state.value("facing")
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

        let inventory = session.player_inventory().read();
        let components = session.component_cache().read();
        let identifier = |item: &crate::inventory::GeyserItemStack| {
            session
                .item_mappings()
                .get_mapping(item.java_id())
                .map(|mapping| mapping.java_identifier.clone())
        };
        let glides = |slot: EquipmentSlot, item: &crate::inventory::GeyserItemStack| {
            let Some(identifier) = identifier(item) else { return false };
            let components = item.gather_components(&identifier, &components);
            let int = |kind| match components.get(kind) {
                Some(DataComponentValue::Int(value)) => Some(*value),
                _ => None,
            };
            let breaks_next = !components.contains(DataComponentType::Unbreakable)
                && match (int(DataComponentType::MaxDamage), int(DataComponentType::Damage)) {
                    (Some(max), Some(damage)) => damage >= max - 1,
                    _ => false,
                };
            components.contains(DataComponentType::Glider)
                && components.get_equippable().is_some_and(|it| it.slot == slot)
                && !breaks_next
        };

        // The client can't be forced to glide, and it only does that with an elytra on its chest. That is
        // how a chestplate that glides looks to it as well. The elytra can also lack the component to
        // glide while another item has it.
        let chest = inventory.get_item(6);
        glides(EquipmentSlot::Chestplate, chest)
            || identifier(chest).as_deref() == Some("minecraft:elytra")
                && [
                    (EquipmentSlot::MainHand, inventory.item_in_hand()),
                    (EquipmentSlot::OffHand, inventory.offhand()),
                    (EquipmentSlot::Boots, inventory.get_item(8)),
                    (EquipmentSlot::Leggings, inventory.get_item(7)),
                    (EquipmentSlot::Helmet, inventory.get_item(5)),
                ]
                .into_iter()
                .any(|(slot, item)| glides(slot, item))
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

    /// Some attributes are only used by Geyser. Returns whether it is one of them.
    pub fn set_java_attribute(&self, kind: JavaAttributeType, value: f32) -> bool {
        let kind = match kind {
            JavaAttributeType::BlockInteractionRange => AttributeType::BlockInteractionRange,
            JavaAttributeType::MiningEfficiency => AttributeType::MiningEfficiency,
            JavaAttributeType::BlockBreakSpeed => AttributeType::BlockBreakSpeed,
            JavaAttributeType::SubmergedMiningSpeed => AttributeType::SubmergedMiningSpeed,
            _ => return false,
        };
        self.set_attribute(kind, AttributeData::new(value, 0.0, value));
        true
    }

    /// The client loses its attributes when it respawns
    pub fn remember_attribute(&self, kind: GeyserAttributeType, attribute: &BedrockAttribute) {
        let kind = match kind {
            GeyserAttributeType::MovementSpeed => AttributeType::MovementSpeed,
            GeyserAttributeType::AttackDamage => AttributeType::AttackDamage,
            GeyserAttributeType::Luck => AttributeType::Luck,
            _ => return,
        };
        self.set_attribute(kind, AttributeData::new(attribute.value, attribute.min, attribute.max));
    }

    pub fn set_absorption(&self, session: &GeyserSession, hearts: f32) {
        // Sometimes the client only takes them the second time, so they are remembered
        let data = AttributeData { current: hearts, ..AttributeData::default_for(AttributeType::Absorption) };
        self.set_attribute(AttributeType::Absorption, data);
        self.send_attribute(session, AttributeType::Absorption, data);
    }

    pub fn health_attribute(&self) -> BedrockAttribute {
        let max_health = self.max_health();
        // Rounded up, as Bedrock takes less than half a heart for dead
        BedrockAttribute::new("minecraft:health", 0.0, max_health, self.health().ceil(), max_health)
    }

    pub fn send_health(&self, session: &GeyserSession) {
        Cx::new(session, self).send_attributes(&[self.health_attribute()]);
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

