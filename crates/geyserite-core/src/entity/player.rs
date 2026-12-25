//! Session player entity - the player entity for the current session
//!
//! Ported from: org/geysermc/geyser/entity/type/player/SessionPlayerEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/player/SessionPlayerEntity.java
//!
//! This is the player entity that represents the Bedrock client's player
//! in the Java world. It has additional state for health, attributes, etc.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;

use bedrock_protocol_rs::packet::{AttributeData as BedrockAttribute, UpdateAttributesPacket};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use geyserite_protocol_java::packets::clientbound::{BlockPos, GlobalPos};
use parking_lot::RwLock;

use super::base::{Entity, EntityBase, NametagContext, Vec3f};
use super::living::{
    item_to_item_data_with_session, send_armor, send_mob_equipment_main_hand,
    send_mob_equipment_off_hand, EquipmentSlot,
};
use crate::inventory::GeyserItemStack;
use crate::session::GeyserSession;
use crate::skin::manager::request_and_handle_skin_and_cape;
use crate::skin::{Avatar, Textures};
use crate::util::dimension::java_to_bedrock;

/// Exact player offset sent by Bedrock, verified against Bedrock 26.23.
///
/// Ported from: `EntityDefinitions.PLAYER.offset()`.
pub const PLAYER_OFFSET: f32 = 1.62001;

/// The Java metadata with the layers of the skin that are shown
pub(crate) const SKIN_LAYERS_METADATA: i32 = 16;

/// What Java assumes until the server tells more
const NO_SKIN_LAYERS: i8 = 0;

/// Shows only some layers of a skin, like the hat or the jacket. A set bit means that Java shows
/// the layer. The optional pack of Geyser reads the inverted bits, so that players on other
/// servers, where nothing is set, have all of them.
///
/// Ported from: `AvatarEntity.setSkinVisibility`
pub(crate) fn show_skin_layers(base: &EntityBase, layers: i8) {
    let hidden = i32::from(!layers as u8);
    base.set_entity_data(entity_data_id::MARK_VARIANT, EntityDataValue::Int(hidden));
}

/// Attribute types that can be synced to Bedrock
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AttributeType {
    Health,
    MaxHealth,
    Hunger,
    Saturation,
    MovementSpeed,
    AttackDamage,
    Absorption,
    Luck,
    Experience,
    ExperienceLevel,
    // Java-only attributes (not sent to Bedrock but tracked)
    BlockInteractionRange,
    EntityInteractionRange,
    MiningEfficiency,
    BlockBreakSpeed,
    SubmergedMiningSpeed,
}

impl AttributeType {
    /// Get the Bedrock attribute name
    pub fn bedrock_name(&self) -> &'static str {
        match self {
            AttributeType::Health => "minecraft:health",
            AttributeType::MaxHealth => "minecraft:health",
            AttributeType::Hunger => "minecraft:player.hunger",
            AttributeType::Saturation => "minecraft:player.saturation",
            AttributeType::MovementSpeed => "minecraft:movement",
            AttributeType::AttackDamage => "minecraft:attack_damage",
            AttributeType::Absorption => "minecraft:absorption",
            AttributeType::Luck => "minecraft:luck",
            AttributeType::Experience => "minecraft:player.experience",
            AttributeType::ExperienceLevel => "minecraft:player.level",
            // These don't have Bedrock equivalents
            _ => "",
        }
    }

    fn to_bedrock(self, data: AttributeData) -> BedrockAttribute {
        BedrockAttribute {
            name: self.bedrock_name().to_string(),
            minimum: data.min,
            maximum: data.max,
            value: data.current,
            default_minimum: 0.0,
            default_maximum: data.max,
            default_value: self.default_value(),
            modifiers: vec![],
        }
    }

    /// Get the default value
    pub fn default_value(&self) -> f32 {
        match self {
            AttributeType::Health => 20.0,
            AttributeType::MaxHealth => 20.0,
            AttributeType::Hunger => 20.0,
            AttributeType::Saturation => 5.0,
            AttributeType::MovementSpeed => 0.1,
            AttributeType::AttackDamage => 1.0,
            AttributeType::Absorption => 0.0,
            AttributeType::Luck => 0.0,
            AttributeType::Experience => 0.0,
            AttributeType::ExperienceLevel => 0.0,
            AttributeType::BlockInteractionRange => 4.5,
            AttributeType::EntityInteractionRange => 3.0,
            AttributeType::MiningEfficiency => 1.0,
            AttributeType::BlockBreakSpeed => 1.0,
            AttributeType::SubmergedMiningSpeed => 0.2,
        }
    }
}

/// Attribute data with current, min, and max values
#[derive(Debug, Clone, Copy)]
pub struct AttributeData {
    pub current: f32,
    pub min: f32,
    pub max: f32,
}

impl AttributeData {
    pub fn new(current: f32, min: f32, max: f32) -> Self {
        Self { current, min, max }
    }

    pub fn default_for(attr_type: AttributeType) -> Self {
        let default = attr_type.default_value();
        match attr_type {
            AttributeType::Health | AttributeType::MaxHealth => Self::new(default, 0.0, 20.0),
            AttributeType::Hunger => Self::new(default, 0.0, 20.0),
            AttributeType::Saturation => Self::new(default, 0.0, 20.0),
            AttributeType::MovementSpeed => Self::new(default, 0.0, 1.0),
            AttributeType::AttackDamage => Self::new(default, 0.0, 2048.0),
            AttributeType::Absorption => Self::new(default, 0.0, 16.0),
            _ => Self::new(default, 0.0, default * 2.0),
        }
    }
}

/// The session player entity - represents the Bedrock client's player
pub struct SessionPlayerEntity {
    /// Base entity data
    base: EntityBase,

    /// Player attributes (health, hunger, etc.)
    attributes: RwLock<HashMap<AttributeType, AttributeData>>,

    /// The air of the player before the last change
    last_air_supply: AtomicI32,

    /// Current experience level
    experience_level: AtomicI32,

    /// Current experience progress (0.0 - 1.0)
    experience_progress: RwLock<f32>,

    /// Total experience points
    total_experience: AtomicI32,

    /// The vehicle this player is riding (if any)
    vehicle_geyser_id: RwLock<Option<u64>>,

    /// Java entity ID of the vehicle that was removed while carrying this player.
    /// Ported from `SessionPlayerEntity.removedPlayerVehicleId`.
    removed_player_vehicle_id: RwLock<Option<i32>>,

    /// If the player is colliding on the vertical axis according to the client.
    ///
    /// Ported from: SessionPlayerEntity.collidingVertically
    colliding_vertically: AtomicBool,

    /// The player's velocity at the end of the last tick.
    ///
    /// Ported from: SessionPlayerEntity.lastTickEndVelocity
    last_tick_end_velocity: RwLock<Vec3f>,

    /// Where the player tapped on the screen, as pitch and yaw
    ///
    /// Ported from: SessionPlayerEntity.bedrockInteractRotation
    interact_rotation: RwLock<(f32, f32)>,
    left_shoulder_parrot: RwLock<Option<u64>>,
    right_shoulder_parrot: RwLock<Option<u64>>,

    /// Skin and cape the server gave this player.
    ///
    /// Ported from: AvatarEntity.textures
    textures: RwLock<Option<Arc<Textures>>>,

    /// Whether the server lists this player in the tab list.
    ///
    /// Ported from: PlayerEntity.listed
    listed: AtomicBool,
}

impl SessionPlayerEntity {
    pub fn interact_rotation(&self) -> (f32, f32) {
        *self.interact_rotation.read()
    }

    pub fn set_interact_rotation(&self, rotation: (f32, f32)) {
        *self.interact_rotation.write() = rotation;
    }

    pub fn textures(&self) -> Option<Arc<Textures>> {
        self.textures.read().clone()
    }

    /// Shows this player the skin the server gave it.
    ///
    /// Ported from: `AvatarEntity.setSkin`
    pub fn set_skin(&self, session: &GeyserSession, textures: Option<Textures>) {
        if self.textures().as_deref() == textures.as_ref() {
            return;
        }
        *self.textures.write() = textures.map(Arc::new);
        request_and_handle_skin_and_cape(session, Avatar::own(session));
    }

    pub fn is_listed(&self) -> bool {
        self.listed.load(std::sync::atomic::Ordering::Acquire)
    }

    pub fn set_listed(&self, listed: bool) {
        self.listed.store(listed, std::sync::atomic::Ordering::Release);
    }

    /// Create a new session player entity
    ///
    /// The geyser_id is typically 1 for the session player
    ///
    /// Ported from: SessionPlayerEntity.initializeMetadata() in Java Geyser
    /// Sets PUSH_TOWARDS_CLOSEST_SPACE flag in addition to base entity flags.
    pub fn new(geyser_id: u64) -> Self {
        let mut attributes = HashMap::new();
        // Initialize default attributes
        attributes.insert(
            AttributeType::Health,
            AttributeData::default_for(AttributeType::Health),
        );
        attributes.insert(
            AttributeType::Hunger,
            AttributeData::default_for(AttributeType::Hunger),
        );
        attributes.insert(
            AttributeType::Saturation,
            AttributeData::default_for(AttributeType::Saturation),
        );
        attributes.insert(
            AttributeType::MovementSpeed,
            AttributeData::default_for(AttributeType::MovementSpeed),
        );

        let base = EntityBase::new(geyser_id);
        show_skin_layers(&base, NO_SKIN_LAYERS);

        // Session player is always valid from creation
        // Ported from: SessionPlayerEntity constructor line 137: valid = true
        base.set_valid(true);

        // Set session player specific flags
        // Ported from: SessionPlayerEntity.initializeMetadata() line 145
        // This allows player to be slowly pushed towards the closest space when stuck
        // inside a block instead of instantly moved out.
        base.set_flag(crate::entity::EntityFlag::PushTowardsClosestSpace, true);
        base.set_flag(crate::entity::EntityFlag::Breathing, true);

        // Session player should hear their own sounds (don't set SILENT)
        // Ported from: SessionPlayerEntity.setClientSideSilent() which does nothing
        base.set_flag(crate::entity::EntityFlag::Silent, false);

        // Matches Java's `PlayerEntity.initializeMetadata()` (called via `super()` from
        // `SessionPlayerEntity`'s constructor chain): "Since 1.20.60, the nametag does not
        // show properly if this is not set".
        base.set_custom_name_visible_raw(true);
        base.set_nametag_always_show(true);

        Self {
            last_air_supply: AtomicI32::new(base.air_supply_max().into()),
            base,
            attributes: RwLock::new(attributes),
            experience_level: AtomicI32::new(0),
            experience_progress: RwLock::new(0.0),
            total_experience: AtomicI32::new(0),
            vehicle_geyser_id: RwLock::new(None),
            removed_player_vehicle_id: RwLock::new(None),
            colliding_vertically: AtomicBool::new(false),
            last_tick_end_velocity: RwLock::new(Vec3f::zero()),
            interact_rotation: RwLock::new((0.0, 0.0)),
            left_shoulder_parrot: RwLock::new(None),
            right_shoulder_parrot: RwLock::new(None),
            textures: RwLock::new(None),
            listed: AtomicBool::new(false),
        }
    }

    /// Create with default player geyser ID (1)
    pub fn new_default() -> Self {
        Self::new(1)
    }

    /// Get the Geyser entity ID
    pub fn geyser_id(&self) -> u64 {
        self.base.geyser_id()
    }

    /// Get the base entity data
    pub fn base(&self) -> &EntityBase {
        &self.base
    }

    /// Get the entity position (convenience method)
    pub fn position(&self) -> Vec3f {
        self.base.position()
    }

    /// Get the Java entity ID (convenience method)
    pub fn entity_id(&self) -> i32 {
        self.base.entity_id()
    }

    pub fn shoulder_parrot(&self, right: bool) -> Option<u64> {
        if right { *self.right_shoulder_parrot.read() } else { *self.left_shoulder_parrot.read() }
    }

    pub fn set_shoulder_parrot(&self, right: bool, entity_id: Option<u64>) {
        if right { *self.right_shoulder_parrot.write() = entity_id; }
        else { *self.left_shoulder_parrot.write() = entity_id; }
    }

    // Health methods

    /// Get current health
    pub fn health(&self) -> f32 {
        self.attributes
            .read()
            .get(&AttributeType::Health)
            .map(|a| a.current)
            .unwrap_or(20.0)
    }

    /// Set current health. Returns true if the stored value actually changed.
    pub fn set_health(&self, health: f32) -> bool {
        let mut attrs = self.attributes.write();
        if let Some(attr) = attrs.get_mut(&AttributeType::Health) {
            let clamped = health.clamp(attr.min, attr.max);
            let changed = attr.current != clamped;
            attr.current = clamped;
            changed
        } else {
            false
        }
    }

    /// Get max health
    pub fn max_health(&self) -> f32 {
        self.attributes
            .read()
            .get(&AttributeType::Health)
            .map(|a| a.max)
            .unwrap_or(20.0)
    }

    /// Set max health
    pub fn set_max_health(&self, max_health: f32) {
        let mut attrs = self.attributes.write();
        if let Some(attr) = attrs.get_mut(&AttributeType::Health) {
            attr.max = max_health;
            // Clamp current health to new max
            if attr.current > max_health {
                attr.current = max_health;
            }
        }
    }

    /// Create health attribute data for sending to Bedrock
    pub fn create_health_attribute(&self) -> AttributeData {
        self.attributes
            .read()
            .get(&AttributeType::Health)
            .copied()
            .unwrap_or(AttributeData::default_for(AttributeType::Health))
    }

    // Hunger/saturation methods

    /// Get hunger level
    pub fn hunger(&self) -> f32 {
        self.attributes
            .read()
            .get(&AttributeType::Hunger)
            .map(|a| a.current)
            .unwrap_or(20.0)
    }

    /// Set hunger level
    pub fn set_hunger(&self, hunger: f32) {
        let mut attrs = self.attributes.write();
        if let Some(attr) = attrs.get_mut(&AttributeType::Hunger) {
            attr.current = hunger.clamp(0.0, 20.0);
        }
    }

    /// Get saturation level
    pub fn saturation(&self) -> f32 {
        self.attributes
            .read()
            .get(&AttributeType::Saturation)
            .map(|a| a.current)
            .unwrap_or(5.0)
    }

    /// Set saturation level
    pub fn set_saturation(&self, saturation: f32) {
        let mut attrs = self.attributes.write();
        if let Some(attr) = attrs.get_mut(&AttributeType::Saturation) {
            attr.current = saturation.clamp(0.0, 20.0);
        }
    }

    // Experience methods

    /// Get experience level
    pub fn experience_level(&self) -> i32 {
        self.experience_level.load(Ordering::Acquire)
    }

    /// Set experience level
    pub fn set_experience_level(&self, level: i32) {
        self.experience_level.store(level, Ordering::Release);
    }

    /// Get experience progress (0.0 - 1.0)
    pub fn experience_progress(&self) -> f32 {
        *self.experience_progress.read()
    }

    /// Set experience progress
    pub fn set_experience_progress(&self, progress: f32) {
        *self.experience_progress.write() = progress.clamp(0.0, 1.0);
    }

    /// Get total experience
    pub fn total_experience(&self) -> i32 {
        self.total_experience.load(Ordering::Acquire)
    }

    /// Set total experience
    pub fn set_total_experience(&self, total: i32) {
        self.total_experience.store(total, Ordering::Release);
    }

    // Death position

    /// Where the recovery compass points to
    pub fn set_last_death_position(&self, position: Option<&GlobalPos>) {
        let data = |id, value| self.base.set_entity_data(id, value);
        if let Some(GlobalPos { dimension, position }) = position {
            let BlockPos { x, y, z } = *position;
            data(entity_data_id::PLAYER_LAST_DEATH_POS, EntityDataValue::Vector3i(x, y, z));
            data(
                entity_data_id::PLAYER_LAST_DEATH_DIMENSION,
                EntityDataValue::Int(java_to_bedrock(dimension)),
            );
        }
        let has_died = EntityDataValue::Byte(position.is_some().into());
        data(entity_data_id::PLAYER_HAS_DIED, has_died);
    }

    // Vehicle

    /// Get the Geyser ID of the vehicle this player is riding
    pub fn vehicle(&self) -> Option<u64> {
        *self.vehicle_geyser_id.read()
    }

    /// Set the vehicle this player is riding
    pub fn set_vehicle(&self, vehicle_id: Option<u64>) {
        *self.vehicle_geyser_id.write() = vehicle_id;
        if vehicle_id.is_some() {
            *self.removed_player_vehicle_id.write() = None;
        }
    }

    pub fn removed_player_vehicle_id(&self) -> Option<i32> {
        *self.removed_player_vehicle_id.read()
    }

    pub fn set_removed_player_vehicle_id(&self, entity_id: Option<i32>) {
        *self.removed_player_vehicle_id.write() = entity_id;
    }

    /// Check if player is in a vehicle
    pub fn is_in_vehicle(&self) -> bool {
        self.vehicle_geyser_id.read().is_some()
    }

    // Collision tracking

    /// Check if the player is colliding vertically according to the client
    pub fn is_colliding_vertically(&self) -> bool {
        self.colliding_vertically.load(Ordering::Acquire)
    }

    /// Set whether the player is colliding vertically
    pub fn set_colliding_vertically(&self, colliding: bool) {
        self.colliding_vertically
            .store(colliding, Ordering::Release);
    }

    /// Get the player's velocity Y at the end of the last tick
    pub fn last_tick_end_velocity_y(&self) -> f64 {
        self.last_tick_end_velocity.read().y as f64
    }

    /// Get the player's velocity at the end of the last tick
    pub fn last_tick_end_velocity(&self) -> Vec3f {
        *self.last_tick_end_velocity.read()
    }

    /// Set the player's velocity at the end of the last tick
    pub fn set_last_tick_end_velocity(&self, velocity: Vec3f) {
        *self.last_tick_end_velocity.write() = velocity;
    }

    // Position convenience methods

    /// Get the player's X position
    pub fn position_x(&self) -> f64 {
        self.base.position().x as f64
    }

    /// Get the player's Y position
    pub fn position_y(&self) -> f64 {
        self.base.position().y as f64
    }

    /// Get the player's Z position
    pub fn position_z(&self) -> f64 {
        self.base.position().z as f64
    }

    // Attribute management

    /// Get all attributes
    pub fn attributes(&self) -> HashMap<AttributeType, AttributeData> {
        self.attributes.read().clone()
    }

    /// Set an attribute
    pub fn set_attribute(&self, attr_type: AttributeType, data: AttributeData) {
        self.attributes.write().insert(attr_type, data);
    }

    /// Get an attribute's current value, falling back to its default if unset.
    ///
    /// Ported from: Java attribute accessors like `getMiningEfficiency()`/`getBlockBreakSpeed()`/
    /// `getSubmergedMiningSpeed()`, which all read the underlying Java attribute instance's
    /// current value.
    pub fn attribute_value(&self, attr_type: AttributeType) -> f32 {
        self.attributes
            .read()
            .get(&attr_type)
            .map(|data| data.current)
            .unwrap_or_else(|| attr_type.default_value())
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

    fn send_attribute(&self, session: &GeyserSession, it: AttributeType, data: AttributeData) {
        let mut packet = UpdateAttributesPacket::new(self.geyser_id());
        packet.attributes.push(it.to_bedrock(data));
        session.send_packet(&packet);
    }

    /// Reset entity metadata
    ///
    /// Called on server switching / respawn to clear effects and visual state.
    pub fn reset_metadata(&self, session: &GeyserSession) {
        // Reset base entity fields. Note: this is the local session player - their own nametag
        // is never rendered back to them by Bedrock, so (unlike `PlayerEntity::reset_metadata`
        // below, for *other* players) there's no `username` to fall back to here.
        self.base.set_nametag(String::new());
        self.base.set_silent(false);
        // Reset entity flags to defaults
        self.base.reset_flags();
        self.set_air_supply(self.base.air_supply_max().into());

        // Absorption is metadata in java edition
        self.attributes.write().remove(&AttributeType::Absorption);
        let no_absorption = AttributeData { current: 0.0, ..AttributeData::default_for(AttributeType::Absorption) };
        self.send_attribute(session, AttributeType::Absorption, no_absorption);

        // Reset effect display data
        self.base.set_entity_data(
            entity_data_id::FREEZING_EFFECT_STRENGTH,
            EntityDataValue::Float(0.0),
        );
        self.base
            .set_entity_data(entity_data_id::EFFECT_AMBIENT, EntityDataValue::Byte(0));
        self.base.set_entity_data(
            entity_data_id::VISIBLE_MOB_EFFECTS,
            EntityDataValue::Long(0),
        );
    }

    /// Update own rotation
    ///
    /// Updates the internal rotation state. Does NOT send packets -
    /// callers are responsible for sending MovePlayerPacket as needed.
    pub fn update_own_rotation(&self, yaw: f32, pitch: f32, head_yaw: f32) {
        self.base.set_rotation(yaw, pitch, head_yaw);
    }

    /// Update Bedrock metadata
    ///
    /// Sends entity metadata update to Bedrock client
    pub fn update_bedrock_metadata(&self, session: &crate::session::GeyserSession) {
        if self.base.is_valid() && (self.base.is_metadata_dirty() || self.base.flags_dirty()) {
            self.base.clear_metadata_dirty();
            crate::entity::send_dirty_entity_data(session, self);
        }
    }

    /// Get the vehicle Geyser ID (alias for vehicle())
    pub fn vehicle_geyser_id(&self) -> Option<u64> {
        self.vehicle()
    }

    /// Get all attributes as a list for Bedrock protocol
    ///
    /// Returns a Vec of AttributeData tuples suitable for UpdateAttributesPacket
    pub fn attributes_list(&self) -> Vec<bedrock_protocol_rs::packet::AttributeData> {
        use bedrock_protocol_rs::packet::AttributeData as ProtoAttr;

        let attrs = self.attributes.read();
        let mut result = Vec::new();

        for (attr_type, data) in attrs.iter() {
            if !attr_type.bedrock_name().is_empty() {
                result.push(attr_type.to_bedrock(*data));
            }
        }

        // Add experience attributes
        result.push(ProtoAttr {
            name: "minecraft:player.level".to_string(),
            minimum: 0.0,
            maximum: 24791.0,
            value: self.experience_level.load(Ordering::Acquire) as f32,
            default_minimum: 0.0,
            default_maximum: 24791.0,
            default_value: 0.0,
            modifiers: vec![],
        });

        result.push(ProtoAttr {
            name: "minecraft:player.experience".to_string(),
            minimum: 0.0,
            maximum: 1.0,
            value: *self.experience_progress.read(),
            default_minimum: 0.0,
            default_maximum: 1.0,
            default_value: 0.0,
            modifiers: vec![],
        });

        result
    }

    /// Set the interactive tag text displayed when another entity is targeted
    ///
    /// This is sent via entity metadata to the Bedrock client.
    pub fn set_interact_text(&self, text: &str) {
        use bedrock_protocol_rs::types::EntityDataValue;
        self.base
            .set_entity_data(entity_data_id::INTERACT_TEXT, EntityDataValue::String(text.to_string()));
    }

    /// Update bounding box for Bedrock
    ///
    /// Sends bounding box update - required since Bedrock 1.19.40 after respawn
    pub fn update_bounding_box(&self, session: &GeyserSession) {
        // Player bounding box dimensions
        const PLAYER_WIDTH: f32 = 0.6;
        const PLAYER_HEIGHT: f32 = 1.8;

        // WIDTH is entity data id 53, HEIGHT is id 54 (CloudburstMC/Protocol
        // EntityDataTypes.WIDTH/HEIGHT) - EntityBase::set_bounding_box_width/height already
        // write to those exact IDs.
        self.base.set_bounding_box_width(PLAYER_WIDTH);
        self.base.set_bounding_box_height(PLAYER_HEIGHT);
        crate::entity::send_dirty_entity_data(session, self);
        tracing::trace!(
            "Updated player bounding box: {}x{}",
            PLAYER_WIDTH,
            PLAYER_HEIGHT
        );
    }
}

impl Entity for SessionPlayerEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &str {
        "minecraft:player"
    }

    fn set_air_supply(&self, amount: i32) {
        // Seemingly required to be sent as of Bedrock 1.21. Otherwise, bubbles will appear as empty
        // Also, this changes how the air bubble graphics/sounds are presented. Breathing on means
        // sound effects and the bubbles visually pop
        let last = self.last_air_supply.swap(amount, Ordering::AcqRel);
        self.base.set_flag(crate::entity::EntityFlag::Breathing, amount >= last);
        self.base.set_air_supply(amount);
    }

    fn is_living_entity(&self) -> bool {
        true
    }

    fn health(&self) -> f32 {
        SessionPlayerEntity::health(self)
    }

    fn max_health(&self) -> f32 {
        SessionPlayerEntity::max_health(self)
    }

    fn set_max_health(&self, max_health: f32) {
        SessionPlayerEntity::set_max_health(self, max_health);
    }

    fn set_health(&self, health: f32) -> bool {
        SessionPlayerEntity::set_health(self, health)
    }
}

/// Player entity - represents another player in the world
///
/// This is used for players other than the session's own player.
pub struct PlayerEntity {
    /// Base entity data
    base: EntityBase,

    /// Player UUID
    uuid: uuid::Uuid,

    /// Player username
    username: RwLock<Option<String>>,

    /// Skin and cape, `None` if the server gave none that could be used
    textures: RwLock<Option<Arc<Textures>>>,

    /// Whether this player is listed in the tab list
    listed: RwLock<bool>,

    /// UUID used for the tab list (may differ from entity UUID)
    tab_list_uuid: uuid::Uuid,

    /// Cached score text displayed below the player's name
    ///
    /// Ported from: Java's AvatarEntity.cachedScore
    cached_score: RwLock<String>,

    /// Whether the score below name is visible
    ///
    /// Ported from: Java's AvatarEntity.scoreVisible
    score_visible: RwLock<bool>,

    /// Current health.
    ///
    /// Ported from: Java's `LivingEntity.health` (PlayerEntity extends AvatarEntity
    /// extends LivingEntity, so other players use the same simple health field
    /// as mobs, not the session player's richer per-attribute map).
    health: RwLock<f32>,

    /// Max health.
    ///
    /// Ported from: Java's `LivingEntity.maxHealth`.
    max_health: RwLock<f32>,

    /// What this player wears and holds
    equipment: RwLock<HashMap<EquipmentSlot, GeyserItemStack>>,
}

impl PlayerEntity {
    /// Create a new player entity
    pub fn new(
        geyser_id: u64,
        uuid: uuid::Uuid,
        username: Option<String>,
        textures: Option<Arc<Textures>>,
    ) -> Self {
        let base = EntityBase::new(geyser_id);
        base.set_uuid(uuid);
        // Matches Java's `AvatarEntity` constructor (`this.nametag = username`) and
        // `PlayerEntity`'s (`this.customNameVisible = true`, added by ca842a226 - since
        // 1.20.60, the nametag doesn't show properly without NAMETAG_ALWAYS_SHOW set).
        base.set_nametag(username.clone().unwrap_or_default());
        base.set_custom_name_visible_raw(true);
        // Matches Java's `PlayerEntity.initializeMetadata()` (called from `Entity`'s
        // constructor): "Since 1.20.60, the nametag does not show properly if this is not
        // set". Set directly on the base entity data (bypassing the `Entity::set_custom_name_visible`
        // trait method, which `AvatarEntity`/`PlayerEntity` no-op for players) - same as Java
        // writing straight to `dirtyMetadata`/`setNametagAlwaysShow` rather than going through
        // `setCustomNameVisible`.
        base.set_nametag_always_show(true);
        show_skin_layers(&base, NO_SKIN_LAYERS);
        Self {
            base,
            uuid,
            username: RwLock::new(username),
            textures: RwLock::new(textures),
            listed: RwLock::new(false),
            tab_list_uuid: uuid, // Default to same as entity UUID
            cached_score: RwLock::new(String::new()),
            score_visible: RwLock::new(true), // Default to visible like Java
            health: RwLock::new(1.0), // Matches Java: default before any entity metadata is sent
            max_health: RwLock::new(20.0), // Matches Java: default if no attribute is given
            equipment: RwLock::default(),
        }
    }

    /// Create with position
    pub fn with_position(
        geyser_id: u64,
        uuid: uuid::Uuid,
        position: Vec3f,
        username: Option<String>,
        textures: Option<Arc<Textures>>,
    ) -> Self {
        let base = EntityBase::with_position(geyser_id, position);
        base.set_uuid(uuid);
        base.set_nametag(username.clone().unwrap_or_default());
        base.set_custom_name_visible_raw(true);
        // See `PlayerEntity::new()` above - matches Java's `PlayerEntity.initializeMetadata()`.
        base.set_nametag_always_show(true);
        show_skin_layers(&base, NO_SKIN_LAYERS);
        Self {
            base,
            uuid,
            username: RwLock::new(username),
            textures: RwLock::new(textures),
            listed: RwLock::new(false),
            tab_list_uuid: uuid,
            cached_score: RwLock::new(String::new()),
            score_visible: RwLock::new(true),
            health: RwLock::new(1.0), // Matches Java: default before any entity metadata is sent
            max_health: RwLock::new(20.0), // Matches Java: default if no attribute is given
            equipment: RwLock::default(),
        }
    }

    /// Get the player's UUID
    pub fn uuid(&self) -> uuid::Uuid {
        self.uuid
    }

    /// Get the player's username
    pub fn username(&self) -> Option<String> {
        self.username.read().clone()
    }

    /// Set the player's username
    pub fn set_username(&self, username: Option<String>) {
        *self.username.write() = username;
    }

    pub fn textures(&self) -> Option<Arc<Textures>> {
        self.textures.read().clone()
    }

    /// Check if this player is listed in the tab list
    pub fn is_listed(&self) -> bool {
        *self.listed.read()
    }

    /// Set whether this player is listed in the tab list
    pub fn set_listed(&self, listed: bool) {
        *self.listed.write() = listed;
    }

    /// Get the UUID used for the tab list
    pub fn tab_list_uuid(&self) -> uuid::Uuid {
        self.tab_list_uuid
    }

    /// Spawn this player on the Bedrock client
    ///
    /// Ported from: PlayerEntity.sendPlayer()
    ///
    /// This spawns the player entity in the world if they exist in the entity cache.
    /// The player must have been added to the cache first via player list update.
    pub fn send_player(self: &Arc<Self>, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::{
            Ability, AbilityCommandPermission, AbilityLayer, AbilityLayerType,
            AbilityPlayerPermission, AddPlayerPacket, BUILD_PLATFORM_UNKNOWN,
        };

        // A second body of the session's own player isn't in the cache of the other players
        let known = self.uuid == session.player_entity().base().uuid()
            || session.entity_cache().read().get_player_entity(&self.uuid).is_some();
        if !known {
            tracing::warn!("Attempted to spawn player, but player could not be found in entity cache!");
            return;
        }

        let entity: Arc<dyn Entity> = self.clone();
        if !session.spawn_entity(&entity) {
            return;
        }

        // The client shows no other player as a visitor if it knows the abilities
        let mut abilities = AbilityLayer { layer_type: AbilityLayerType::Base, ..Default::default() };
        for &ability in Ability::ALL {
            abilities.set_ability(ability, true, true);
        }

        // No offset applied here, matching Java's AvatarEntity#addPlayerPacket comment.
        let position = super::base::spawn_position(session, self.base.position());
        let motion = self.base.motion();
        session.send_packet(&AddPlayerPacket {
            uuid: self.uuid,
            username: self.username().unwrap_or_else(|| "Player".to_string()),
            unique_entity_id: self.geyser_id() as i64,
            runtime_entity_id: self.geyser_id(),
            platform_chat_id: String::new(),
            position: (position.x, position.y, position.z),
            motion: (motion.x, motion.y, motion.z),
            rotation: (self.base.pitch(), self.base.yaw(), self.base.head_yaw()),
            hand: item_to_item_data_with_session(session, &self.item_in(EquipmentSlot::MainHand)),
            game_type: Default::default(),
            metadata: self.base.build_dirty_entity_data(),
            properties: Default::default(),
            player_permission: AbilityPlayerPermission::Member,
            command_permission: AbilityCommandPermission::Any,
            ability_layers: vec![abilities],
            entity_links: Vec::new(),
            device_id: String::new(),
            build_platform: BUILD_PLATFORM_UNKNOWN,
        });
    }

    /// Bedrock has the position of players at the height of their eyes, except when they spawn.
    fn send_position(&self, session: &GeyserSession, teleported: bool) {
        let position = self.base.position();
        session.send_packet(&build_move_player_packet(
            self.geyser_id(),
            Vec3f::new(position.x, position.y + PLAYER_OFFSET, position.z),
            self.base.pitch(),
            self.base.yaw(),
            self.base.head_yaw(),
            self.base.is_on_ground(),
            teleported,
        ));
    }

    fn item_in(&self, slot: EquipmentSlot) -> GeyserItemStack {
        self.equipment.read().get(&slot).cloned().unwrap_or(GeyserItemStack::EMPTY)
    }

    /// Set position
    pub fn set_position(&self, position: Vec3f) {
        self.base.set_position(position);
    }

    /// Set rotation (yaw, pitch, head_yaw)
    pub fn set_rotation(&self, yaw: f32, pitch: f32, head_yaw: f32) {
        self.base.set_rotation(yaw, pitch, head_yaw);
    }

    /// Set motion
    pub fn set_motion(&self, motion: Vec3f) {
        self.base.set_motion(motion);
    }

    /// Set Java entity ID
    pub fn set_entity_id(&self, entity_id: i32) {
        self.base.set_entity_id(entity_id);
    }

    /// Get the Geyser runtime ID
    pub fn geyser_id(&self) -> u64 {
        self.base.geyser_id()
    }

    /// Set the text displayed below the player's name (scoreboard score)
    ///
    /// Ported from: Java's AvatarEntity.setBelowNameText(String text)
    /// Sets the score text displayed below the player's name tag. If text is None, it's
    /// treated as empty. Only pushes `EntityDataTypes.SCORE` to the client when the score is
    /// currently visible *and* the value actually changed - matching Java exactly.
    pub fn set_below_name_text(&self, text: Option<&str>) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let text = text.unwrap_or("").to_string();
        let changed = *self.cached_score.read() != text;
        *self.cached_score.write() = text.clone();
        if *self.score_visible.read() && changed {
            self.base
                .set_entity_data(entity_data_id::SCORE, EntityDataValue::String(text));
        }
    }

    /// Get the cached score text
    pub fn cached_score(&self) -> String {
        self.cached_score.read().clone()
    }

    /// The next text is sent even if it's the same
    #[cfg(test)]
    pub(crate) fn forget_below_name_text(&self) {
        *self.cached_score.write() = "forgotten".to_string();
    }

    /// Check if the score below the name is visible
    ///
    /// Ported from: Java's AvatarEntity.isScoreVisible()
    pub fn is_score_visible(&self) -> bool {
        *self.score_visible.read()
    }

    /// Set whether the score below the name is visible
    ///
    /// Ported from: Java's AvatarEntity.setScoreVisible(boolean)
    pub fn set_score_visible(&self, visible: bool) {
        *self.score_visible.write() = visible;
    }

    /// Show or hide the below-name score in lockstep with the nametag's visibility.
    ///
    /// Ported from: Java's `AvatarEntity.scoreVisibility(boolean)`. Called from the `Entity`
    /// trait's `score_visibility()` override below, itself invoked by `apply_nametag()`
    /// whenever the entity's nametag changes from empty to non-empty or vice versa.
    fn apply_score_visibility(&self, show: bool) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let visibility_changed = *self.score_visible.read() != show;
        *self.score_visible.write() = show;
        if !visibility_changed {
            return;
        }
        // If the player has no cachedScore, we never have to change the score:
        // hide = set to "" (does nothing), show = change from "" (does nothing).
        let cached = self.cached_score.read().clone();
        if cached.is_empty() {
            return;
        }
        let value = if show { cached } else { String::new() };
        self.base
            .set_entity_data(entity_data_id::SCORE, EntityDataValue::String(value));
    }

    /// Get current health
    pub fn health(&self) -> f32 {
        *self.health.read()
    }

    /// Get max health
    pub fn max_health(&self) -> f32 {
        *self.max_health.read()
    }

    /// Set max health.
    ///
    /// Matches Java `LivingEntity.setMaxHealth()`: since 1.18.0, setting max health
    /// to 0 or below kills the entity on Bedrock, so it's clamped to a minimum of 1.0.
    pub fn set_max_health(&self, max_health: f32) {
        let clamped = max_health.max(1.0);
        *self.max_health.write() = clamped;
    }

    /// Set current health.
    ///
    /// Matches Java: `LivingEntity.setHealth(FloatEntityMetadata)` - clamps health to
    /// >= 0, and if it exceeds the current max health, raises max health to match.
    /// Returns true if the stored health value actually changed.
    pub fn set_health(&self, health: f32) -> bool {
        let max = self.max_health();
        let clamped = health.max(0.0);
        let mut h = self.health.write();
        let changed = *h != clamped;
        *h = clamped;
        if clamped > max {
            *self.max_health.write() = clamped;
        }
        changed
    }
}

impl Entity for PlayerEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn as_player(self: Arc<Self>) -> Option<Arc<PlayerEntity>> {
        Some(self)
    }


    fn set_equipment_slot(&self, slot: EquipmentSlot, item: GeyserItemStack) -> bool {
        self.equipment.write().insert(slot, item);
        true
    }

    fn equipment_item(&self, slot: EquipmentSlot) -> GeyserItemStack {
        self.item_in(slot)
    }

    fn update_armor(&self, session: &GeyserSession) {
        if self.base.is_valid() {
            send_armor(session, self.geyser_id(), |slot| self.item_in(slot));
        }
    }

    fn update_main_hand(&self, session: &GeyserSession) {
        if self.base.is_valid() {
            let item = self.item_in(EquipmentSlot::MainHand);
            send_mob_equipment_main_hand(session, self.geyser_id(), &item);
        }
    }

    fn update_off_hand(&self, session: &GeyserSession) {
        if self.base.is_valid() {
            let item = self.item_in(EquipmentSlot::OffHand);
            send_mob_equipment_off_hand(session, self.geyser_id(), &item);
        }
    }

    fn bedrock_entity_type(&self) -> &str {
        "minecraft:player"
    }

    fn is_living_entity(&self) -> bool {
        true
    }

    /// The same entity is used again when the player comes back, so nothing may stay behind.
    /// The text below the name stays: the scoreboard sends it only when it changes.
    ///
    /// Ported from: `PlayerEntity.despawnEntity`
    fn despawn(&self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.base.set_valid(false);
        self.base.reset_entity_data();
        self.equipment.write().clear();
        self.base.set_nametag(self.username().unwrap_or_default());
        self.base.set_nametag_always_show(true);
        show_skin_layers(&self.base, NO_SKIN_LAYERS);

        self.set_score_visible(true);
        let score = self.cached_score();
        if !score.is_empty() {
            self.base.set_entity_data(entity_data_id::SCORE, EntityDataValue::String(score));
        }
    }

    /// Override team_identifier for players to return the username
    ///
    /// Ported from: Java's PlayerEntity.teamIdentifier() which returns getUsername().
    /// For players, the team identifier is the player's username, not their UUID.
    fn team_identifier(&self) -> Option<String> {
        self.username()
    }

    /// Matches Java: `AvatarEntity.getDisplayName(boolean)` - `this instanceof
    /// PlayerEntity` always returns the username, regardless of `include_standard_name` (a
    /// player's displayed name is never their custom name or entity type fallback). Both
    /// parameters are intentionally unused here - `include_standard_name` and `locale` only
    /// matter for the base `Entity::display_name()` fallback (translated mob-type names),
    /// which players never fall back to.
    fn display_name(&self, _include_standard_name: bool, _locale: &str) -> Option<String> {
        self.username()
    }

    /// Matches Java: `PlayerEntity.setNametag()` - "nametag = null means reset, so reset
    /// it back to username". The `locale` parameter is intentionally unused here - it only
    /// matters for the base `Entity::nametag_null_fallback()`, which players never fall back to.
    fn nametag_null_fallback(&self, _locale: &str) -> Option<String> {
        self.username()
    }

    /// Matches Java: intentionally empty. `AvatarEntity.setCustomName()` only forwards to
    /// `super.setCustomName()` `if (!(this instanceof PlayerEntity))` - for a `PlayerEntity`
    /// it "doesn't do anything for players", since a player's nametag is always their
    /// username (see `display_name()` above), never a settable custom name.
    fn set_custom_name(&self, _name: Option<String>, _ctx: &NametagContext) {}

    /// Matches Java: intentionally empty. `AvatarEntity.setCustomNameVisible()` only forwards
    /// to `super.setCustomNameVisible()` `if (!(this instanceof PlayerEntity))` - "doesn't do
    /// anything for players", for the same reason as `set_custom_name()` above.
    fn set_custom_name_visible(&self, _visible: bool, _ctx: &NametagContext) {}

    /// Ported from: Java's `AvatarEntity.scoreVisibility(boolean)`.
    fn score_visibility(&self, show: bool) {
        PlayerEntity::apply_score_visibility(self, show);
    }

    fn health(&self) -> f32 {
        PlayerEntity::health(self)
    }

    fn max_health(&self) -> f32 {
        PlayerEntity::max_health(self)
    }

    fn set_max_health(&self, max_health: f32) {
        PlayerEntity::set_max_health(self, max_health);
    }

    fn set_health(&self, health: f32) -> bool {
        PlayerEntity::set_health(self, health)
    }

    /// The player entity already lerps client-side on Bedrock.
    ///
    /// Ported from: Java's `AvatarEntity.shouldLerp()` ("The player entity already lerps
    /// client-sided on bedrock"). Not consulted by `move_absolute`/`move_relative` below
    /// (those unconditionally send `MovePlayerPacket`, matching Java's `moveAbsoluteRaw`/
    /// `moveRelativeRaw` - the methods `AvatarEntity` actually overrides), kept for
    /// documentation parity with Java and in case a future caller checks it directly.
    fn should_lerp(&self) -> bool {
        false
    }

    /// Ported from: `AvatarEntity.moveAbsoluteRaw`
    fn move_absolute(
        &self,
        position: Vec3f,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        on_ground: bool,
        teleported: bool,
        session: &GeyserSession,
    ) {
        self.base.move_absolute_raw(position, yaw, pitch, head_yaw, on_ground, teleported);
        self.send_position(session, teleported);
        if teleported {
            // As of 1.19.0, head yaw seems to be ignored during teleports
            self.send_position(session, false);
        }
    }

    /// Ported from: `AvatarEntity.moveRelativeRaw`
    fn move_relative(
        &self,
        delta_x: f64,
        delta_y: f64,
        delta_z: f64,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        on_ground: bool,
        session: &GeyserSession,
    ) {
        self.base.move_relative_raw(delta_x, delta_y, delta_z, yaw, pitch, head_yaw, on_ground);
        self.send_position(session, false);
    }

    /// Ported from: `Entity.teleport`
    fn teleport(
        &self,
        session: &GeyserSession,
        position: vek::Vec3<f32>,
        yaw: f32,
        pitch: f32,
        on_ground: bool,
    ) {
        let position = Vec3f::new(position.x, position.y, position.z);
        self.move_absolute(position, yaw, pitch, yaw, on_ground, false, session);
    }
}

/// Builds the `MovePlayerPacket` for another player or a placed head. Split out as a pure function (no `&GeyserSession` dependency) so the
/// mode/teleportation-cause selection logic - the part most likely to regress - is directly
/// unit-testable; see `move_player_packet_tests` below.
///
/// Ported from: the `MovePlayerPacket` construction shared by Java's
/// `AvatarEntity.moveAbsoluteRaw`/`moveRelativeRaw`. `this instanceof SessionPlayerEntity`
/// is always `false` for callers of this function (only `PlayerEntity` calls it), so the
/// mode simplifies to `teleported ? TELEPORT : NORMAL`.
pub(crate) fn build_move_player_packet(
    geyser_id: u64,
    position: Vec3f,
    pitch: f32,
    yaw: f32,
    head_yaw: f32,
    on_ground: bool,
    teleported: bool,
) -> bedrock_protocol_rs::packet::MovePlayerPacket {
    use bedrock_protocol_rs::packet::{MoveMode, MovePlayerPacket, TeleportationCause};
    use bedrock_protocol_rs::types::Vector3f;

    MovePlayerPacket {
        runtime_entity_id: geyser_id,
        position: Vector3f::new(position.x, position.y, position.z),
        rotation: Vector3f::new(pitch, yaw, head_yaw),
        mode: if teleported {
            MoveMode::Teleport
        } else {
            MoveMode::Normal
        },
        on_ground,
        riding_runtime_entity_id: 0,
        teleportation_cause: if teleported {
            TeleportationCause::Behavior
        } else {
            TeleportationCause::Unknown
        },
        entity_type: 0,
        tick: 0,
    }
}

#[cfg(test)]
mod player_health_tests {
    use super::*;
    use crate::entity::base::Entity;

    /// Regression test: `PlayerEntity` (representing OTHER players, not the
    /// session's own player) previously had no health/max_health storage at all
    /// and relied entirely on the base `Entity` trait's no-op defaults. Since
    /// `is_living_entity()` is true for `PlayerEntity`, `JavaSetEntityDataTranslator`
    /// would unconditionally build and send an `UpdateAttributesPacket` using
    /// `entity.health()`/`entity.max_health()` whenever health metadata arrived for
    /// another player - which always returned 0.0/0.0, making every other player
    /// appear to have near-zero health on the Bedrock client regardless of their
    /// actual health.
    #[test]
    fn test_other_player_health_is_tracked() {
        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);

        assert_eq!(player.health(), 1.0, "default health before any metadata");
        assert_eq!(player.max_health(), 20.0, "default max health");

        let as_dyn: &dyn Entity = &player;
        let changed = as_dyn.set_health(18.0);
        assert!(changed);
        assert_eq!(
            as_dyn.health(),
            18.0,
            "other players' health must actually be stored, not silently dropped"
        );
        assert_eq!(player.health(), 18.0);

        // Health exceeding max bumps max, matching Java's LivingEntity.setHealth()
        as_dyn.set_health(25.0);
        assert_eq!(player.health(), 25.0);
        assert_eq!(player.max_health(), 25.0);
    }

    #[test]
    fn test_other_player_set_max_health_floor() {
        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);
        // Matches Java: setting max health to 0 or below kills the entity on
        // Bedrock since 1.18.0, so it's clamped to a minimum of 1.0.
        player.set_max_health(0.0);
        assert_eq!(player.max_health(), 1.0);
        player.set_max_health(-5.0);
        assert_eq!(player.max_health(), 1.0);
    }
}

#[cfg(test)]
mod player_movement_tests {
    //! Regression tests for the dead-dispatch bug fixed alongside these tests:
    //! `PlayerEntity` (other players) previously had no `move_absolute`/`move_relative`/
    //! `should_lerp` overrides at all, so calls through `&dyn Entity` (the only way the
    //! live translators in `crate::translator::protocol::java::{move_entity_pos,
    //! move_entity_pos_rot, entity_position_sync}` ever reach an entity) silently used the
    //! base `Entity` trait's defaults - which only mutate stored position/rotation and send
    //! no packet at all - instead of Java's `AvatarEntity.moveAbsoluteRaw`/`moveRelativeRaw`
    //! (which send `MovePlayerPacket`). Other players would stop moving on the Bedrock
    //! client after their initial spawn packet. Same architectural gap PR #71 fixed for
    //! `BlockCollision`'s per-box hook, here manifesting as a missing per-type override on
    //! a composed-into-nothing leaf `Entity` impl rather than a composition delegation bug.
    use super::*;
    use crate::entity::base::Entity;
    use bedrock_protocol_rs::packet::{MoveMode, TeleportationCause};

    /// Proves `PlayerEntity`'s `should_lerp` override is actually reached via `&dyn Entity`
    /// dispatch, not the base `Entity` trait default (`true`) - the same dispatch mechanism
    /// `move_absolute`/`move_relative` rely on below.
    #[test]
    fn test_other_player_should_lerp_overrides_dyn_entity_default() {
        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);
        let as_dyn: &dyn Entity = &player;
        assert!(
            !as_dyn.should_lerp(),
            "PlayerEntity must override should_lerp() to false via &dyn Entity dispatch, \
             matching Java's AvatarEntity.shouldLerp() - the base Entity trait default is true"
        );
    }

    /// A teleporting absolute move must use `MoveMode::Teleport` with
    /// `TeleportationCause::Behavior`, matching Java's `moveAbsoluteRaw`:
    /// `this instanceof SessionPlayerEntity || teleported ? TELEPORT : NORMAL`
    /// (always the `teleported` branch here, since `PlayerEntity` is never
    /// `SessionPlayerEntity`).
    #[test]
    fn test_move_player_packet_absolute_teleport() {
        let packet = build_move_player_packet(
            42,
            Vec3f::new(1.0, 65.0, -2.0),
            10.0,
            90.0,
            90.0,
            true,
            true,
        );
        assert_eq!(packet.runtime_entity_id, 42);
        assert_eq!(packet.position.x, 1.0);
        assert_eq!(packet.position.y, 65.0);
        assert_eq!(packet.position.z, -2.0);
        // rotation is (pitch, yaw, head_yaw)
        assert_eq!(packet.rotation.x, 10.0);
        assert_eq!(packet.rotation.y, 90.0);
        assert_eq!(packet.rotation.z, 90.0);
        assert_eq!(packet.mode, MoveMode::Teleport);
        assert_eq!(packet.teleportation_cause, TeleportationCause::Behavior);
        assert!(packet.on_ground);
    }

    /// A non-teleporting absolute move must use `MoveMode::Normal` /
    /// `TeleportationCause::Unknown` (Java only sets `TELEPORT` mode/`BEHAVIOR` cause when
    /// the move is actually a teleport).
    #[test]
    fn test_move_player_packet_absolute_normal() {
        let packet =
            build_move_player_packet(42, Vec3f::new(0.0, 64.0, 0.0), 0.0, 0.0, 0.0, false, false);
        assert_eq!(packet.mode, MoveMode::Normal);
        assert_eq!(packet.teleportation_cause, TeleportationCause::Unknown);
        assert!(!packet.on_ground);
    }

    /// Relative moves are never teleports, matching Java's `moveRelativeRaw` (which always
    /// uses `MovePlayerPacket.Mode.NORMAL` for a `PlayerEntity` - `this instanceof
    /// SessionPlayerEntity` is always false here).
    #[test]
    fn test_move_player_packet_relative_is_never_teleport() {
        let packet = build_move_player_packet(
            7,
            Vec3f::new(5.0, 70.0, 5.0),
            0.0,
            180.0,
            180.0,
            true,
            false,
        );
        assert_eq!(packet.mode, MoveMode::Normal);
        assert_eq!(packet.teleportation_cause, TeleportationCause::Unknown);
    }
}

#[cfg(test)]
mod player_nametag_tests {
    //! Ported from: Java's `AvatarEntity`/`PlayerEntity` overrides added/touched by
    //! GeyserMC/Geyser@ca842a226 - a player's own nametag is always their username, never a
    //! custom name or the entity type fallback, and custom name metadata is a no-op for them.

    use super::*;
    use crate::entity::base::{Entity, NametagContext};
    use crate::scoreboard::Scoreboard;

    fn ctx(scoreboard: &Scoreboard) -> NametagContext<'_> {
        NametagContext {
            locale: "en_US",
            scoreboard,
            viewer_identifier: None,
            spectated_geyser_id: None,
        }
    }

    #[test]
    fn new_player_entity_starts_with_username_as_nametag() {
        // Matches Java's AvatarEntity constructor (`this.nametag = username`).
        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);
        assert_eq!(player.base().nametag(), "Alex");
        // Matches Java's PlayerEntity constructor (customNameVisible = true, added by
        // ca842a226 - "the nametag does not show properly if this is not set").
        assert!(player.base().custom_name_visible());
        // Matches Java's `PlayerEntity.initializeMetadata()` (called from `Entity`'s
        // constructor): "Since 1.20.60, the nametag does not show properly if this is not
        // set". See commit 3e9112967's refactor of this line into `setNametagAlwaysShow(true)`.
        assert!(player.base().is_nametag_always_show());
    }

    #[test]
    fn player_entity_with_position_also_sets_nametag_always_show() {
        let player = PlayerEntity::with_position(
            1,
            uuid::Uuid::nil(),
            crate::entity::Vec3f::zero(),
            Some("Alex".to_string()),
            None,
        );
        assert!(player.base().is_nametag_always_show());
    }

    #[test]
    fn session_player_entity_sets_nametag_always_show() {
        let player = super::SessionPlayerEntity::new(1);
        assert!(player.base().custom_name_visible());
        assert!(player.base().is_nametag_always_show());
    }

    #[test]
    fn set_custom_name_is_a_no_op_for_players() {
        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);
        let scoreboard = Scoreboard::default();

        let as_dyn: &dyn Entity = &player;
        as_dyn.set_custom_name(Some("Fake Name".to_string()), &ctx(&scoreboard));

        assert_eq!(player.base().nametag(), "Alex");
        assert_eq!(player.base().custom_name(), None);
    }

    #[test]
    fn set_custom_name_visible_is_a_no_op_for_players() {
        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);
        let scoreboard = Scoreboard::default();

        let as_dyn: &dyn Entity = &player;
        as_dyn.set_custom_name_visible(false, &ctx(&scoreboard));

        // Still true - the no-op override never runs the base logic that would flip it.
        assert!(player.base().custom_name_visible());
    }

    #[test]
    fn display_name_always_returns_username_regardless_of_args() {
        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);
        let as_dyn: &dyn Entity = &player;

        assert_eq!(as_dyn.display_name(true, "en_US"), Some("Alex".to_string()));
        assert_eq!(
            as_dyn.display_name(false, "en_US"),
            Some("Alex".to_string())
        );
    }

    #[test]
    fn team_reset_falls_back_to_username_not_empty_string() {
        // Matches Java's PlayerEntity.setNametag(): "nametag = null means reset, so reset it
        // back to username" - unlike a generic entity, whose nametag falls back to "".
        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);
        let scoreboard = Scoreboard::default();
        let as_dyn: &dyn Entity = &player;

        as_dyn.update_nametag(None, &ctx(&scoreboard));

        assert_eq!(player.base().nametag(), "Alex");
    }

    #[test]
    fn score_visibility_toggles_below_name_text() {
        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);
        player.set_below_name_text(Some("42 kills"));
        assert!(player.is_score_visible(), "visible by default");

        let as_dyn: &dyn Entity = &player;
        as_dyn.score_visibility(false);
        assert!(!player.is_score_visible());

        as_dyn.score_visibility(true);
        assert!(player.is_score_visible());
    }

    #[test]
    fn below_name_text_pushes_empty_string_while_hidden() {
        use bedrock_protocol_rs::types::EntityDataValue;

        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);
        player.set_below_name_text(Some("10"));
        assert_eq!(player.cached_score(), "10");
        assert_eq!(
            player
                .base()
                .build_dirty_entity_data()
                .entries
                .get(&entity_data_id::SCORE)
                .cloned(),
            Some(EntityDataValue::String("10".to_string()))
        );

        // Hide the score: cachedScore is preserved, but the entity data value sent to the
        // client is cleared (matches Java's AvatarEntity.scoreVisibility: "hide = set to \"\"").
        let as_dyn: &dyn Entity = &player;
        as_dyn.score_visibility(false);
        assert_eq!(
            player.cached_score(),
            "10",
            "cached score is preserved while hidden"
        );
        assert_eq!(
            player
                .base()
                .build_dirty_entity_data()
                .entries
                .get(&entity_data_id::SCORE)
                .cloned(),
            Some(EntityDataValue::String(String::new()))
        );

        // Showing it again restores the cached text.
        as_dyn.score_visibility(true);
        assert_eq!(
            player
                .base()
                .build_dirty_entity_data()
                .entries
                .get(&entity_data_id::SCORE)
                .cloned(),
            Some(EntityDataValue::String("10".to_string()))
        );
    }
}
