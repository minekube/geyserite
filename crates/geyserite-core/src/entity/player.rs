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

use bedrock_protocol_rs::packet::AttributeData as BedrockAttributeData;
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use parking_lot::RwLock;

use super::base::{Entity, EntityBase, NametagContext, Vec3f};
use super::class::{EntityClass, PlayerClass, SessionPlayerClass};
use super::{EntityDefinition, JavaEntityType, ENTITY_DEFINITIONS};
use crate::session::GeyserSession;
use crate::skin::manager::request_and_handle_skin_and_cape;
use crate::skin::{Avatar, Textures};

/// Exact player offset sent by Bedrock, verified against Bedrock 26.23.
///
/// Ported from: `EntityDefinitions.PLAYER.offset()`.
pub const PLAYER_OFFSET: f32 = 1.62001;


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

    pub(super) fn to_bedrock(self, data: AttributeData) -> BedrockAttributeData {
        BedrockAttributeData {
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
            AttributeType::Saturation => 20.0,
            AttributeType::MovementSpeed => 0.1,
            AttributeType::AttackDamage => 1.0,
            AttributeType::Absorption => 0.0,
            AttributeType::Luck => 0.0,
            AttributeType::Experience => 0.0,
            AttributeType::ExperienceLevel => 0.0,
            AttributeType::BlockInteractionRange => 4.5,
            AttributeType::EntityInteractionRange => 3.0,
            AttributeType::MiningEfficiency => 0.0,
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
            AttributeType::MovementSpeed => Self::new(default, 0.0, 1024.0),
            AttributeType::AttackDamage => Self::new(default, 0.0, 2048.0),
            // Bedrock usually has at most 16, but plugins can give more
            AttributeType::Absorption => Self::new(default, 0.0, 1024.0),
            _ => Self::new(default, 0.0, default * 2.0),
        }
    }
}

/// The session player entity - represents the Bedrock client's player
pub struct SessionPlayerEntity {
    /// Base entity data
    base: EntityBase,

    class: SessionPlayerClass,

    /// Player attributes (health, hunger, etc.)
    pub(super) attributes: RwLock<HashMap<AttributeType, AttributeData>>,

    /// The air of the player before the last change
    pub(super) last_air_supply: AtomicI32,

    /// Current experience level
    experience_level: AtomicI32,

    /// Current experience progress (0.0 - 1.0)
    experience_progress: RwLock<f32>,

    /// Total experience points
    total_experience: AtomicI32,

    /// The body of the player, see `session_player.rs`
    pub(super) body: super::session_player::Body,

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
        base.set_entity_data(entity_data_id::COLOR, EntityDataValue::Byte(0));
        base.set_entity_data(entity_data_id::STRUCTURAL_INTEGRITY, EntityDataValue::Int(1));
        // Java hides all layers of the skin until the server says something else
        base.set_entity_data(entity_data_id::MARK_VARIANT, EntityDataValue::Int(0xff));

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

        base.set_offset(PLAYER_OFFSET);
        Self {
            last_air_supply: AtomicI32::new(base.air_supply_max().into()),
            base,
            class: SessionPlayerClass::default(),
            attributes: RwLock::new(attributes),
            experience_level: AtomicI32::new(0),
            experience_progress: RwLock::new(0.0),
            total_experience: AtomicI32::new(0),
            body: Default::default(),
            vehicle_geyser_id: RwLock::new(None),
            removed_player_vehicle_id: RwLock::new(None),
            colliding_vertically: AtomicBool::new(false),
            last_tick_end_velocity: RwLock::new(Vec3f::zero()),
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
            let clamped = crate::util::math::clamp(health, attr.min, attr.max);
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
        result.push(self.experience_level_attribute());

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

    pub fn experience_level_attribute(&self) -> bedrock_protocol_rs::packet::AttributeData {
        bedrock_protocol_rs::packet::AttributeData {
            name: "minecraft:player.level".to_string(),
            minimum: 0.0,
            maximum: 24791.0,
            value: self.experience_level.load(Ordering::Acquire) as f32,
            default_minimum: 0.0,
            default_maximum: 24791.0,
            default_value: 0.0,
            modifiers: vec![],
        }
    }

    /// Set the interactive tag text displayed when another entity is targeted
    ///
    /// This is sent via entity metadata to the Bedrock client.
    pub fn set_interact_text(&self, text: &str) {
        use bedrock_protocol_rs::types::EntityDataValue;
        self.base
            .set_entity_data(entity_data_id::INTERACT_TEXT, EntityDataValue::String(text.to_string()));
    }

    /// Tells the client its size again, which it needs after a respawn since 1.19.40
    pub fn update_bounding_box(&self, session: &crate::session::GeyserSession) {
        self.base.set_bounding_box_width(self.base.bounding_box_width());
        self.base.set_bounding_box_height(self.base.bounding_box_height());
        self.update_bedrock_metadata(session);
    }
}

impl Entity for SessionPlayerEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn class(&self) -> &dyn EntityClass {
        &self.class
    }

    fn definition(&self) -> &'static EntityDefinition {
        player_definition()
    }

    fn bedrock_offset(&self) -> f32 {
        self.offset()
    }
}

fn player_definition() -> &'static EntityDefinition {
    ENTITY_DEFINITIONS.get(JavaEntityType::Player).expect("players are in the table")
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

    class: PlayerClass,
}

impl PlayerEntity {
    /// Create a new player entity
    pub fn new(
        geyser_id: u64,
        uuid: uuid::Uuid,
        username: Option<String>,
        textures: Option<Arc<Textures>>,
    ) -> Self {
        Self::with_position(geyser_id, uuid, Vec3f::zero(), username, textures)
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
        base.set_offset(PLAYER_OFFSET);
        base.set_nametag(username.clone().unwrap_or_default());
        // Since 1.20.60 the name of a player is not shown right without these
        base.set_custom_name_visible_raw(true);
        base.set_nametag_always_show(true);
        Self {
            base,
            class: PlayerClass::default(),
            uuid,
            username: RwLock::new(username),
            textures: RwLock::new(textures),
            listed: RwLock::new(false),
            tab_list_uuid: uuid,
            cached_score: RwLock::new(String::new()),
            score_visible: RwLock::new(true),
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

    /// The same entity is used again when the player comes back, so nothing may stay behind.
    /// The text below the name stays: the scoreboard sends it only when it changes.
    ///
    /// Ported from: `PlayerEntity.resetMetadata`
    pub fn reset(&self) {
        self.base.reset_entity_data();
        self.base.set_nametag(self.username().unwrap_or_default());
        self.base.set_nametag_always_show(true);

        self.set_score_visible(true);
        let score = self.cached_score();
        if !score.is_empty() {
            self.base.set_entity_data(entity_data_id::SCORE, EntityDataValue::String(score));
        }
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
        // A second body of the session's own player isn't in the cache of the other players
        let known = self.uuid == session.player_entity().base().uuid()
            || session.entity_cache().read().get_player_entity(&self.uuid).is_some();
        if !known {
            tracing::warn!("Attempted to spawn player, but player could not be found in entity cache!");
            return;
        }

        session.spawn_entity(&(self.clone() as Arc<dyn Entity>));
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

}

impl Entity for PlayerEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn class(&self) -> &dyn EntityClass {
        &self.class
    }

    fn definition(&self) -> &'static EntityDefinition {
        player_definition()
    }

    fn as_player(&self) -> Option<&PlayerEntity> {
        Some(self)
    }

    fn as_player_arc(self: Arc<Self>) -> Option<Arc<PlayerEntity>> {
        Some(self)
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
mod move_player_packet_tests {
    use bedrock_protocol_rs::packet::{MoveMode, TeleportationCause};

    use super::*;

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
                .take_entity_data()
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
                .take_entity_data()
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
                .take_entity_data()
                .entries
                .get(&entity_data_id::SCORE)
                .cloned(),
            Some(EntityDataValue::String("10".to_string()))
        );
    }
}
