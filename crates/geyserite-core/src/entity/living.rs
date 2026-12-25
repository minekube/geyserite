//! Living entity - entities with health and equipment
//!
//! Ported from: org/geysermc/geyser/entity/type/LivingEntity.java
//! Ported from: org/geysermc/geyser/entity/attribute/GeyserAttributeType.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/LivingEntity.java
//!
//! Living entities have health, can wear equipment, and have attributes.

use std::collections::HashMap;

use parking_lot::RwLock;

use super::base::{Entity, EntityBase, Vec3f};
use crate::inventory::GeyserItemStack;
use crate::session::GeyserSession;

/// Equipment slots for living entities
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EquipmentSlot {
    MainHand,
    OffHand,
    Boots,
    Leggings,
    Chestplate,
    Helmet,
    Body,
    Saddle,
}

impl EquipmentSlot {
    /// Convert from Java ordinal
    pub fn from_java_ordinal(ordinal: i32) -> Option<Self> {
        match ordinal {
            0 => Some(Self::MainHand),
            1 => Some(Self::OffHand),
            2 => Some(Self::Boots),
            3 => Some(Self::Leggings),
            4 => Some(Self::Chestplate),
            5 => Some(Self::Helmet),
            6 => Some(Self::Body),
            7 => Some(Self::Saddle),
            _ => None,
        }
    }
}

/// Geyser attribute types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GeyserAttributeType {
    FollowRange,
    KnockbackResistance,
    MovementSpeed,
    FlyingSpeed,
    AttackDamage,
    HorseJumpStrength,
    Luck,
    FrictionModifier,
    Bounciness,
    AirDragModifier,
    Armor,
    ArmorToughness,
    AttackKnockback,
    AttackSpeed,
    MaxHealth,
    Scale,
    BlockInteractionRange,
    MiningEfficiency,
    BlockBreakSpeed,
    SubmergedMiningSpeed,
    Absorption,
    Exhaustion,
    Experience,
    ExperienceLevel,
    Health,
    Hunger,
    Saturation,
}

impl GeyserAttributeType {
    /// Returns the Java registry identifier, where the attribute exists on Java Edition.
    pub fn java_identifier(&self) -> Option<&'static str> {
        match self {
            Self::Absorption | Self::Exhaustion | Self::Experience | Self::ExperienceLevel
            | Self::Health | Self::Hunger | Self::Saturation => None,
            Self::FollowRange => Some("minecraft:follow_range"),
            Self::KnockbackResistance => Some("minecraft:knockback_resistance"),
            Self::MovementSpeed => Some("minecraft:movement_speed"),
            Self::FlyingSpeed => Some("minecraft:flying_speed"),
            Self::AttackDamage => Some("minecraft:attack_damage"),
            Self::HorseJumpStrength => Some("minecraft:jump_strength"),
            Self::Luck => Some("minecraft:luck"),
            Self::FrictionModifier => Some("minecraft:friction_modifier"),
            Self::Bounciness => Some("minecraft:bounciness"),
            Self::AirDragModifier => Some("minecraft:air_drag_modifier"),
            Self::Armor => Some("minecraft:armor"),
            Self::ArmorToughness => Some("minecraft:armor_toughness"),
            Self::AttackKnockback => Some("minecraft:attack_knockback"),
            Self::AttackSpeed => Some("minecraft:attack_speed"),
            Self::MaxHealth => Some("minecraft:max_health"),
            Self::Scale => Some("minecraft:scale"),
            Self::BlockInteractionRange => Some("minecraft:block_interaction_range"),
            Self::MiningEfficiency => Some("minecraft:mining_efficiency"),
            Self::BlockBreakSpeed => Some("minecraft:block_break_speed"),
            Self::SubmergedMiningSpeed => Some("minecraft:submerged_mining_speed"),
        }
    }

    /// Returns the Bedrock identifier, where the attribute can be sent to Bedrock.
    pub fn bedrock_identifier(&self) -> Option<&'static str> {
        match self {
            Self::Armor
            | Self::ArmorToughness
            | Self::AttackKnockback
            | Self::AttackSpeed
            | Self::MaxHealth
            | Self::Scale
            | Self::BlockInteractionRange
            | Self::MiningEfficiency
            | Self::BlockBreakSpeed
            | Self::SubmergedMiningSpeed => None,
            Self::FollowRange => Some("minecraft:follow_range"),
            Self::KnockbackResistance => Some("minecraft:knockback_resistance"),
            Self::MovementSpeed | Self::FlyingSpeed => Some("minecraft:movement"),
            Self::AttackDamage => Some("minecraft:attack_damage"),
            Self::HorseJumpStrength => Some("minecraft:horse.jump_strength"),
            Self::Luck => Some("minecraft:luck"),
            Self::FrictionModifier => Some("minecraft:friction_modifier"),
            Self::Bounciness => Some("minecraft:bounciness"),
            Self::AirDragModifier => Some("minecraft:air_drag_modifier"),
            Self::Absorption => Some("minecraft:absorption"),
            Self::Exhaustion => Some("minecraft:player.exhaustion"),
            Self::Experience => Some("minecraft:player.experience"),
            Self::ExperienceLevel => Some("minecraft:player.level"),
            Self::Health => Some("minecraft:health"),
            Self::Hunger => Some("minecraft:player.hunger"),
            Self::Saturation => Some("minecraft:player.saturation"),
        }
    }

    /// Get minimum value
    pub fn minimum(&self) -> f32 {
        match self {
            Self::FollowRange => 0.0,
            Self::KnockbackResistance => 0.0,
            Self::MovementSpeed => 0.0,
            Self::FlyingSpeed => 0.0,
            Self::AttackDamage => 0.0,
            Self::HorseJumpStrength => 0.0,
            Self::Luck => -1024.0,
            Self::FrictionModifier => 0.0,
            Self::Bounciness => 0.0,
            Self::AirDragModifier => 0.0,
            Self::Armor => 0.0,
            Self::ArmorToughness => 0.0,
            Self::AttackKnockback => 1.5,
            Self::AttackSpeed => 0.0,
            Self::MaxHealth => 0.0,
            Self::Scale => 0.0625,
            Self::BlockInteractionRange => 0.0,
            Self::MiningEfficiency => 0.0,
            Self::BlockBreakSpeed => 0.0,
            Self::SubmergedMiningSpeed => 0.0,
            Self::Absorption => 0.0,
            Self::Exhaustion => 0.0,
            Self::Experience => 0.0,
            Self::ExperienceLevel => 0.0,
            Self::Health => 0.0,
            Self::Hunger => 0.0,
            Self::Saturation => 0.0,
        }
    }

    /// Get maximum value
    pub fn maximum(&self) -> f32 {
        match self {
            Self::FollowRange => 2048.0,
            Self::KnockbackResistance => 1.0,
            Self::MovementSpeed => 1024.0,
            Self::FlyingSpeed => 1024.0,
            Self::AttackDamage => 2048.0,
            Self::HorseJumpStrength => 2.0,
            Self::Luck => 1024.0,
            Self::FrictionModifier => 2048.0,
            Self::Bounciness => 2048.0,
            Self::AirDragModifier => 1.0,
            Self::Armor => 30.0,
            Self::ArmorToughness => 20.0,
            Self::AttackKnockback => f32::MAX,
            Self::AttackSpeed => 1024.0,
            Self::MaxHealth => 1024.0,
            Self::Scale => 16.0,
            Self::BlockInteractionRange => 64.0,
            Self::MiningEfficiency => 1024.0,
            Self::BlockBreakSpeed => 1024.0,
            Self::SubmergedMiningSpeed => 20.0,
            Self::Absorption => 1024.0,
            Self::Exhaustion => 20.0,
            Self::Experience => 1.0,
            Self::ExperienceLevel => 24791.0,
            Self::Health => 1024.0,
            Self::Hunger => 20.0,
            Self::Saturation => 20.0,
        }
    }

    /// Returns the Java-defined default value.
    pub fn default_value(&self) -> f32 {
        match self {
            Self::FollowRange => 32.0,
            Self::KnockbackResistance | Self::Luck | Self::AirDragModifier | Self::Armor
            | Self::ArmorToughness | Self::AttackKnockback | Self::MiningEfficiency
            | Self::Absorption | Self::Exhaustion | Self::Experience | Self::ExperienceLevel => 0.0,
            Self::MovementSpeed => 0.1,
            Self::FlyingSpeed => 0.4000000059604645,
            Self::AttackDamage => 1.0,
            Self::HorseJumpStrength => 0.7,
            Self::FrictionModifier | Self::Bounciness | Self::BlockBreakSpeed | Self::Scale => 1.0,
            Self::AttackSpeed => 4.0,
            Self::MaxHealth | Self::Health | Self::Hunger | Self::Saturation => 20.0,
            Self::BlockInteractionRange => 4.5,
            Self::SubmergedMiningSpeed => 0.2,
        }
    }
}

/// Bedrock attribute data
#[derive(Debug, Clone, Copy)]
pub struct BedrockAttribute {
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub value: f32,
    pub default: f32,
}

impl BedrockAttribute {
    pub fn new(name: &'static str, min: f32, max: f32, value: f32, default: f32) -> Self {
        Self {
            name,
            min,
            max,
            value,
            default,
        }
    }

    /// Creates the Bedrock representation when the attribute has a Bedrock equivalent.
    ///
    /// Matches `GeyserAttributeType.getAttribute(value, maximum)`: the caller controls the
    /// current and maximum values while Java's minimum/default domain remains canonical.
    pub fn from_type(attr_type: GeyserAttributeType, value: f32) -> Option<Self> {
        Self::from_type_with_maximum(attr_type, value, attr_type.maximum())
    }

    pub fn from_type_with_maximum(
        attr_type: GeyserAttributeType,
        value: f32,
        maximum: f32,
    ) -> Option<Self> {
        Some(Self {
            name: attr_type.bedrock_identifier()?,
            min: attr_type.minimum(),
            max: maximum,
            value,
            default: attr_type.default_value(),
        })
    }
}

/// A living entity with health, equipment, and attributes
///
/// Implements Tickable for position lerping support (upstream commit 192c7551f).
pub struct LivingEntity {
    /// Base entity data
    base: EntityBase,

    /// Entity type identifier
    entity_type: &'static str,

    /// Health value (0.0 - maxHealth)
    health: RwLock<f32>,

    /// Max health value
    max_health: RwLock<f32>,

    /// Equipment slots
    equipment: RwLock<HashMap<EquipmentSlot, GeyserItemStack>>,

    /// Whether the entity is at max frozen ticks (shaking effect)
    /// Set via entity metadata when frozen ticks reach max.
    /// Synced to Bedrock via EntityFlag.SHAKING in setFreezeTicksField.
    #[allow(dead_code)]
    is_max_frozen_state: RwLock<bool>,

    /// Base scale (for baby variants, etc.)
    scale: RwLock<f32>,

    /// Attribute scale (from Java attributes)
    attribute_scale: RwLock<f32>,

    // ==================== Position Lerping (upstream 192c7551f) ====================
    /// Target position for lerping
    lerp_position: RwLock<Vec3f>,

    /// Number of lerp steps remaining
    lerp_steps: RwLock<i32>,

    /// Whether yaw needs to be sent in the next delta packet
    dirty_yaw: RwLock<bool>,

    /// Whether head yaw needs to be sent in the next delta packet
    dirty_head_yaw: RwLock<bool>,

    /// Whether pitch needs to be sent in the next delta packet
    dirty_pitch: RwLock<bool>,
}

impl LivingEntity {
    /// Create a new living entity
    pub fn new(geyser_id: u64, entity_type: &'static str) -> Self {
        Self {
            base: EntityBase::new(geyser_id),
            entity_type,
            health: RwLock::new(1.0), // Default before metadata
            max_health: RwLock::new(20.0),
            equipment: RwLock::new(HashMap::new()),
            is_max_frozen_state: RwLock::new(false),
            scale: RwLock::new(1.0),
            attribute_scale: RwLock::new(1.0),
            // Lerping fields (upstream 192c7551f)
            lerp_position: RwLock::new(Vec3f::zero()),
            lerp_steps: RwLock::new(0),
            dirty_yaw: RwLock::new(false),
            dirty_head_yaw: RwLock::new(false),
            dirty_pitch: RwLock::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, entity_type: &'static str, position: Vec3f) -> Self {
        let entity = Self::new(geyser_id, entity_type);
        entity.base.set_position(position);
        // Initialize lerp position to starting position
        *entity.lerp_position.write() = position;
        entity
    }

    // Health methods

    /// Get current health
    pub fn health(&self) -> f32 {
        *self.health.read()
    }

    /// Set current health.
    ///
    /// Matches Java: `LivingEntity.setHealth(FloatEntityMetadata)` - clamps health to
    /// >= 0, and if it exceeds the current max health, raises max health to match
    /// (the server can send health before maxHealth, per upstream GeyserMC/Geyser#5918).
    /// Returns true if the stored health value actually changed.
    pub fn set_health(&self, health: f32) -> bool {
        let max = self.max_health();
        // Ensure health doesn't go negative
        let clamped = health.max(0.0);
        let mut h = self.health.write();
        let changed = *h != clamped;
        *h = clamped;
        // If health > max, bump max health
        if clamped > max {
            *self.max_health.write() = clamped;
        }
        changed
    }

    /// Get max health
    pub fn max_health(&self) -> f32 {
        *self.max_health.read()
    }

    /// Set max health
    pub fn set_max_health(&self, max_health: f32) {
        // Since 1.18.0, setting max health to 0 or below kills entity on Bedrock
        let clamped = max_health.max(1.0);
        *self.max_health.write() = clamped;
    }

    /// Create health attribute data for Bedrock
    pub fn create_health_attribute(&self) -> BedrockAttribute {
        let health = self.health();
        let max_health = self.max_health();
        // Round health up so Bedrock doesn't think entity is dead when between 0 and 1
        BedrockAttribute::new(
            GeyserAttributeType::Health
                .bedrock_identifier()
                .expect("HEALTH is a Bedrock attribute"),
            0.0,
            max_health,
            health.ceil(),
            max_health,
        )
    }

    /// Check if entity is alive
    pub fn is_alive(&self) -> bool {
        self.base.is_valid() && self.health() > 0.0
    }

    // Equipment methods

    /// Get item in a slot
    pub fn get_item_in_slot(&self, slot: EquipmentSlot) -> GeyserItemStack {
        self.equipment
            .read()
            .get(&slot)
            .cloned()
            .unwrap_or(GeyserItemStack::EMPTY)
    }

    /// Get main hand item
    pub fn main_hand_item(&self) -> GeyserItemStack {
        self.get_item_in_slot(EquipmentSlot::MainHand)
    }

    /// Get off hand item
    pub fn off_hand_item(&self) -> GeyserItemStack {
        self.get_item_in_slot(EquipmentSlot::OffHand)
    }

    /// Set helmet
    pub fn set_helmet(&self, stack: GeyserItemStack) {
        self.equipment.write().insert(EquipmentSlot::Helmet, stack);
    }

    /// Set chestplate
    pub fn set_chestplate(&self, stack: GeyserItemStack) {
        self.equipment
            .write()
            .insert(EquipmentSlot::Chestplate, stack);
    }

    /// Set leggings
    pub fn set_leggings(&self, stack: GeyserItemStack) {
        self.equipment
            .write()
            .insert(EquipmentSlot::Leggings, stack);
    }

    /// Set boots
    pub fn set_boots(&self, stack: GeyserItemStack) {
        self.equipment.write().insert(EquipmentSlot::Boots, stack);
    }

    /// Set body armor (for wolves, llamas, etc.)
    pub fn set_body(&self, stack: GeyserItemStack) {
        self.equipment.write().insert(EquipmentSlot::Body, stack);
    }

    /// Set saddle
    ///
    /// Based on Java's LivingEntity.setSaddle()
    pub fn set_saddle(&self, stack: GeyserItemStack) {
        // Check if item is equippable in saddle slot
        let saddled = !stack.is_empty() && stack.is_equippable_in(EquipmentSlot::Saddle);

        // Store the item
        self.equipment.write().insert(EquipmentSlot::Saddle, stack);

        // Update the SADDLED flag
        self.update_saddled(saddled);
    }

    /// Update the SADDLED flag
    ///
    /// Based on Java's LivingEntity.updateSaddled()
    fn update_saddled(&self, saddled: bool) {
        use super::base::EntityFlag;
        self.base.set_flag(EntityFlag::Saddled, saddled);
    }

    /// Set main hand
    pub fn set_hand(&self, stack: GeyserItemStack) {
        self.equipment
            .write()
            .insert(EquipmentSlot::MainHand, stack);
    }

    /// Set off hand
    pub fn set_offhand(&self, stack: GeyserItemStack) {
        self.equipment.write().insert(EquipmentSlot::OffHand, stack);
    }

    /// Switch hands
    pub fn switch_hands(&self) {
        let mut equipment = self.equipment.write();
        let main = equipment.remove(&EquipmentSlot::MainHand);
        let off = equipment.remove(&EquipmentSlot::OffHand);
        if let Some(m) = main {
            equipment.insert(EquipmentSlot::OffHand, m);
        }
        if let Some(o) = off {
            equipment.insert(EquipmentSlot::MainHand, o);
        }
    }

    /// Update armor on Bedrock client
    ///
    /// Handles banner helmet swap: in Java Edition, illager captains wear
    /// banners in the helmet slot, but in Bedrock Edition, banners are
    /// displayed in the chestplate slot.
    pub fn update_armor(&self, session: &GeyserSession) {
        if !self.base.is_valid() {
            return;
        }

        send_armor(session, self.base.geyser_id(), |slot| self.get_item_in_slot(slot));
    }

    /// Update main hand on Bedrock client
    pub fn update_main_hand(&self, session: &GeyserSession) {
        if !self.base.is_valid() {
            return;
        }

        let main_hand = self.main_hand_item();
        send_mob_equipment_main_hand(session, self.base.geyser_id(), &main_hand);
    }

    /// Update off hand on Bedrock client
    pub fn update_off_hand(&self, session: &GeyserSession) {
        if !self.base.is_valid() {
            return;
        }

        let off_hand = self.off_hand_item();
        send_mob_equipment_off_hand(session, self.base.geyser_id(), &off_hand);
    }

    // Scale methods

    /// Get current effective scale
    pub fn effective_scale(&self) -> f32 {
        *self.scale.read() * *self.attribute_scale.read()
    }

    /// Set base scale
    pub fn set_scale(&self, scale: f32) {
        *self.scale.write() = scale;
    }

    /// Set attribute scale
    pub fn set_attribute_scale(&self, scale: f32) {
        let min = GeyserAttributeType::Scale.minimum();
        let max = GeyserAttributeType::Scale.maximum();
        *self.attribute_scale.write() = scale.clamp(min, max);
    }

    // ==================== Position Lerping (upstream 192c7551f) ====================

    /// Whether this entity should lerp its position
    ///
    /// Based on Java's LivingEntity.shouldLerp().
    /// AvatarEntity (players) override this to return false since
    /// Bedrock already lerps player positions.
    ///
    /// In Java, this method checks `if (this instanceof ClientVehicle)` to return
    /// `!clientVehicle.isClientControlled()`. In Rust, vehicle entities override
    /// the `Entity::should_lerp()` trait method instead (per 4c9ca8ab7).
    pub fn should_lerp(&self) -> bool {
        true
    }

    /// Set the lerp target position
    ///
    /// Also updates the internal lerp_position to match.
    /// Based on Java's override of setPosition() in LivingEntity.
    pub fn set_lerp_position(&self, position: Vec3f) {
        *self.lerp_position.write() = position;
    }

    /// Get the current lerp target position
    pub fn lerp_position(&self) -> Vec3f {
        *self.lerp_position.read()
    }

    /// Get the number of lerp steps remaining
    pub fn lerp_steps(&self) -> i32 {
        *self.lerp_steps.read()
    }

    /// Set the number of lerp steps
    fn set_lerp_steps(&self, steps: i32) {
        *self.lerp_steps.write() = steps;
    }

    /// Set the dirty flags for rotation components
    fn set_dirty_rotation(&self, yaw: bool, head_yaw: bool, pitch: bool) {
        *self.dirty_yaw.write() = yaw;
        *self.dirty_head_yaw.write() = head_yaw;
        *self.dirty_pitch.write() = pitch;
    }

    /// Clear dirty rotation flags
    fn clear_dirty_rotation(&self) {
        *self.dirty_yaw.write() = false;
        *self.dirty_head_yaw.write() = false;
        *self.dirty_pitch.write() = false;
    }

    /// Linear interpolation helper
    #[inline]
    fn lerp(start: f32, end: f32, t: f32) -> f32 {
        start + (end - start) * t
    }
}

impl Entity for LivingEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &str {
        self.entity_type
    }

    fn is_living_entity(&self) -> bool {
        true
    }

    fn set_equipment_slot(&self, slot: EquipmentSlot, item: GeyserItemStack) -> bool {
        match slot {
            EquipmentSlot::Helmet => self.set_helmet(item),
            EquipmentSlot::Chestplate => self.set_chestplate(item),
            EquipmentSlot::Leggings => self.set_leggings(item),
            EquipmentSlot::Boots => self.set_boots(item),
            EquipmentSlot::Body => self.set_body(item),
            EquipmentSlot::Saddle => self.set_saddle(item),
            EquipmentSlot::MainHand => self.set_hand(item),
            EquipmentSlot::OffHand => self.set_offhand(item),
        }
        true
    }

    fn update_armor(&self, session: &GeyserSession) {
        LivingEntity::update_armor(self, session);
    }

    fn update_main_hand(&self, session: &GeyserSession) {
        LivingEntity::update_main_hand(self, session);
    }

    fn update_off_hand(&self, session: &GeyserSession) {
        LivingEntity::update_off_hand(self, session);
    }

    fn health(&self) -> f32 {
        LivingEntity::health(self)
    }

    fn max_health(&self) -> f32 {
        LivingEntity::max_health(self)
    }

    fn set_max_health(&self, max_health: f32) {
        LivingEntity::set_max_health(self, max_health);
    }

    fn set_health(&self, health: f32) -> bool {
        LivingEntity::set_health(self, health)
    }

    // ==================== Position Lerping (upstream 192c7551f) ====================

    fn is_tickable(&self) -> bool {
        true
    }

    fn tick(&self, session: &GeyserSession) {
        let lerp_steps = self.lerp_steps();
        if lerp_steps > 0 {
            let time = 1.0 / lerp_steps as f32;
            let current_pos = self.base.position();
            let target_pos = self.lerp_position();

            let lerp_x = LivingEntity::lerp(current_pos.x, target_pos.x, time);
            let lerp_y = LivingEntity::lerp(current_pos.y, target_pos.y, time);
            let lerp_z = LivingEntity::lerp(current_pos.z, target_pos.z, time);

            use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};

            // Build flags bitfield
            let mut flags: u16 = 0;

            // Add position flags only if position actually changed
            if lerp_x != current_pos.x {
                flags |= MoveEntityDeltaFlag::HasX.bit();
            }
            if lerp_y != current_pos.y {
                flags |= MoveEntityDeltaFlag::HasY.bit();
            }
            if lerp_z != current_pos.z {
                flags |= MoveEntityDeltaFlag::HasZ.bit();
            }

            // Add rotation flags based on dirty state
            if *self.dirty_yaw.read() {
                flags |= MoveEntityDeltaFlag::HasYaw.bit();
            }
            if *self.dirty_head_yaw.read() {
                flags |= MoveEntityDeltaFlag::HasHeadYaw.bit();
            }
            if *self.dirty_pitch.read() {
                flags |= MoveEntityDeltaFlag::HasPitch.bit();
            }

            // Add ground and teleporting flags
            if self.base.is_on_ground() {
                flags |= MoveEntityDeltaFlag::OnGround.bit();
            }
            flags |= MoveEntityDeltaFlag::Teleporting.bit();

            let packet = MoveEntityDeltaPacket {
                runtime_entity_id: self.base.geyser_id(),
                flags,
                // Delta fields (for older protocol versions)
                delta_x: 0,
                delta_y: 0,
                delta_z: 0,
                // Absolute position fields (for v419+)
                x: lerp_x,
                y: lerp_y,
                z: lerp_z,
                // Rotation
                pitch: self.base.pitch(),
                yaw: self.base.yaw(),
                head_yaw: self.base.head_yaw(),
            };

            // Clear dirty rotation flags
            self.clear_dirty_rotation();

            // Queue this packet for immediate sending at end of tick
            session.queue_packet_immediately(&packet);

            // Update internal position
            self.base.set_position(Vec3f::new(lerp_x, lerp_y, lerp_z));
            self.set_lerp_steps(lerp_steps - 1);
        }
    }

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
        // In Java, this method has ClientVehicle handling:
        // 1. If client-controlled vehicle: return early (skip server movement)
        // 2. If vehicle but not client-controlled: update VehicleComponent bounding box
        //
        // In Rust, vehicle entities override Entity::move_relative() directly to
        // implement this behavior, since we use composition rather than instanceof.
        // The should_lerp() check below will return false for client-controlled vehicles.

        // Convert deltas from Java format (already divided by 4096 in the caller)
        let rel_x = delta_x / 4096.0;
        let rel_y = delta_y / 4096.0;
        let rel_z = delta_z / 4096.0;

        // Check if we should lerp: position changed, close to player, and lerping enabled
        let has_movement = rel_x != 0.0 || rel_y != 0.0 || rel_z != 0.0;
        let current_pos = self.base.position();
        let player_pos = session.player_entity().position();
        let distance_sq = current_pos.distance_squared(player_pos);

        if self.should_lerp() && has_movement && distance_sq < 4096.0 {
            // Mark rotations as dirty if they changed
            self.set_dirty_rotation(
                pitch != self.base.pitch(),
                yaw != self.base.yaw(),
                head_yaw != self.base.head_yaw(),
            );

            // Update rotation and on_ground (per 9aa51fbf9)
            self.base.set_yaw(yaw);
            self.base.set_pitch(pitch);
            self.base.set_head_yaw(head_yaw);
            self.base.set_on_ground(on_ground);

            // Lerp position should be used as base if we have lerp steps left to ensure
            // we don't de-sync with the position provided by the server (per 4c9ca8ab7)
            let base_pos = if self.lerp_steps() == 0 {
                current_pos
            } else {
                self.lerp_position()
            };
            let new_lerp_pos = Vec3f::new(
                base_pos.x + rel_x as f32,
                base_pos.y + rel_y as f32,
                base_pos.z + rel_z as f32,
            );
            self.set_lerp_position(new_lerp_pos);

            // Set lerp steps to 3 (same as Java)
            self.set_lerp_steps(3);
        } else {
            // Fall back to raw movement (no lerping)
            self.base
                .move_relative_raw(delta_x, delta_y, delta_z, yaw, pitch, head_yaw, on_ground);
        }
    }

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
        // Check if we should lerp:
        // - Position within 64 blocks of current position (vanilla behavior)
        // - Position within 64 blocks of player (to save network)
        let current_pos = self.base.position();
        let player_pos = session.player_entity().position();
        let pos_distance_sq = position.distance_squared(current_pos);
        let player_distance_sq = position.distance_squared(player_pos);

        if self.should_lerp() && pos_distance_sq < 4096.0 && player_distance_sq < 4096.0 {
            // Mark all rotations as dirty
            self.set_dirty_rotation(true, true, true);

            // Update rotation and on_ground only when lerping (per 9aa51fbf9)
            self.base.set_yaw(yaw);
            self.base.set_pitch(pitch);
            self.base.set_head_yaw(head_yaw);
            self.base.set_on_ground(on_ground);

            // Update lerp position
            self.set_lerp_position(position);

            // Set lerp steps to 3 (same as Java)
            self.set_lerp_steps(3);
        } else {
            // Fall back to raw movement (no lerping)
            self.base
                .move_absolute_raw(position, yaw, pitch, head_yaw, on_ground, teleported);
        }
    }
}

/// Shows what an entity wears.
///
/// Ported from: `LivingEntity.updateArmor`
pub(crate) fn send_armor(
    session: &GeyserSession,
    runtime_id: u64,
    item_in: impl Fn(EquipmentSlot) -> GeyserItemStack,
) {
    let mut helmet = item_in(EquipmentSlot::Helmet);
    let mut chestplate = item_in(EquipmentSlot::Chestplate);
    let leggings = item_in(EquipmentSlot::Leggings);
    let boots = item_in(EquipmentSlot::Boots);
    let body = item_in(EquipmentSlot::Body);

    // Handle banner helmet swap for Java->Bedrock
    // If an entity has a banner on them, it will be in the helmet slot in Java
    // but the chestplate spot in Bedrock
    let helmet_is_banner = session.tag_cache().is_banner(helmet.java_id());
    let chestplate_is_banner = session.tag_cache().is_banner(chestplate.java_id());

    if chestplate.is_empty() && helmet_is_banner {
        // Move banner from helmet to chestplate
        chestplate = helmet;
        helmet = GeyserItemStack::EMPTY;
    } else if chestplate_is_banner {
        // Prevent chestplate banners from showing erroneously
        chestplate = GeyserItemStack::EMPTY;
    }

    send_mob_armor_equipment(
        session,
        runtime_id,
        &helmet,
        &chestplate,
        &leggings,
        &boots,
        &body,
    );
}

/// Send MobArmorEquipmentPacket to Bedrock client with full item translation
pub(crate) fn send_mob_armor_equipment(
    session: &GeyserSession,
    runtime_id: u64,
    helmet: &GeyserItemStack,
    chestplate: &GeyserItemStack,
    leggings: &GeyserItemStack,
    boots: &GeyserItemStack,
    body: &GeyserItemStack,
) {
    use bedrock_protocol_rs::packet::MobArmorEquipmentPacket;

    let packet = MobArmorEquipmentPacket::new(runtime_id)
        .with_helmet(item_to_item_data_with_session(session, helmet))
        .with_chestplate(item_to_item_data_with_session(session, chestplate))
        .with_leggings(item_to_item_data_with_session(session, leggings))
        .with_boots(item_to_item_data_with_session(session, boots))
        .with_body(item_to_item_data_with_session(session, body));

    session.send_packet(&packet);
}

/// Send MobEquipmentPacket for main hand with full item translation
pub(crate) fn send_mob_equipment_main_hand(session: &GeyserSession, runtime_id: u64, item: &GeyserItemStack) {
    use bedrock_protocol_rs::packet::MobEquipmentPacket;

    // ContainerId::Inventory = 0
    let packet = MobEquipmentPacket::new(runtime_id, item_to_item_data_with_session(session, item))
        .with_inventory_slot(0)
        .with_hotbar_slot(0)
        .with_container_id(0); // Inventory

    session.send_packet(&packet);
}

/// Send MobEquipmentPacket for off hand with full item translation
pub(crate) fn send_mob_equipment_off_hand(session: &GeyserSession, runtime_id: u64, item: &GeyserItemStack) {
    use bedrock_protocol_rs::packet::MobEquipmentPacket;

    // ContainerId::Offhand = 119
    let packet = MobEquipmentPacket::new(runtime_id, item_to_item_data_with_session(session, item))
        .with_inventory_slot(0)
        .with_hotbar_slot(0)
        .with_container_id(119); // Offhand

    session.send_packet(&packet);
}

/// Convert a GeyserItemStack to ItemData for Bedrock
///
/// This uses a simplified translation approach since we don't have session context.
/// For proper translation with NBT data, use ItemTranslator with a GeyserSession.
#[allow(dead_code)]
fn item_to_item_data(item: &GeyserItemStack) -> bedrock_protocol_rs::packet::ItemData {
    use bedrock_protocol_rs::packet::ItemData;

    if item.is_empty() {
        return ItemData::air();
    }

    // Get damage value from components if present
    let damage = item.components().and_then(|c| c.damage).unwrap_or(0) as u16;

    // Create basic item data
    // Note: For full translation with NBT, use ItemTranslator::translate_to_bedrock
    // which requires session context for item mappings and locale
    ItemData::new(item.java_id(), item.amount() as u16, damage as i32)
}

/// Convert a GeyserItemStack to ItemData with session context for full translation
///
/// This provides proper Java->Bedrock item translation including NBT.
pub fn item_to_item_data_with_session(
    session: &GeyserSession,
    item: &GeyserItemStack,
) -> bedrock_protocol_rs::packet::ItemData {
    use crate::translator::item::ItemTranslator;
    use bedrock_protocol_rs::packet::ItemData;

    if item.is_empty() {
        return ItemData::air();
    }

    // Use ItemTranslator for full translation
    let bedrock_data = ItemTranslator::translate_to_bedrock(session, item);

    // Convert BedrockItemData to the protocol's ItemData
    let mut item_data = ItemData::new(
        bedrock_data.runtime_id,
        bedrock_data.count,
        bedrock_data.damage as i32,
    );

    // Set block runtime ID if this is a block item
    if bedrock_data.block_runtime_id != 0 {
        item_data.block_runtime_id = bedrock_data.block_runtime_id;
    }

    // Item translator already produces the little-endian NBT root tag used by
    // Cloudburst's item user-data format.
    if let Some(ref nbt) = bedrock_data.nbt {
        item_data.nbt_data = nbt.clone();
    }

    // A shield's user-data blob carries a trailing blockingTicks long in every item wire format,
    // keyed off its Bedrock definition identifier - dropping it truncates the equipment packet.
    item_data.has_blocking_ticks = bedrock_data.has_blocking_ticks;

    item_data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_equipment_slot_from_ordinal() {
        assert_eq!(
            EquipmentSlot::from_java_ordinal(0),
            Some(EquipmentSlot::MainHand)
        );
        assert_eq!(
            EquipmentSlot::from_java_ordinal(5),
            Some(EquipmentSlot::Helmet)
        );
        assert_eq!(EquipmentSlot::from_java_ordinal(10), None);
    }

    #[test]
    fn test_living_entity_health() {
        let entity = LivingEntity::new(1, "minecraft:zombie");
        assert_eq!(entity.health(), 1.0);
        assert_eq!(entity.max_health(), 20.0);

        entity.set_health(10.0);
        assert_eq!(entity.health(), 10.0);

        // Health can exceed max (max gets bumped)
        entity.set_health(30.0);
        assert_eq!(entity.health(), 30.0);
        assert_eq!(entity.max_health(), 30.0);
    }

    /// Regression test: `Entity::set_health` must actually store the value when
    /// called through `&dyn Entity` dynamic dispatch, not just through the
    /// concrete inherent method. Previously, `LivingEntity` (and every type built
    /// on it - MobEntity, PlayerEntity, SessionPlayerEntity) relied on the base
    /// trait's no-op default because they only had an inherent `set_health` and
    /// never overrode the trait method, so `translate_living_health` in
    /// `entity/metadata.rs` (which dispatches via `&dyn Entity`) silently dropped
    /// every health metadata update for any entity other than the session's own
    /// player - other mobs/players would render with stale or default health.
    #[test]
    fn test_set_health_via_dyn_entity_trait_object() {
        let entity = LivingEntity::new(1, "minecraft:zombie");
        let as_dyn: &dyn Entity = &entity;

        assert_eq!(as_dyn.health(), 1.0, "default health before any update");

        let changed = as_dyn.set_health(15.0);
        assert!(changed, "set_health should report the value changed");
        assert_eq!(
            as_dyn.health(),
            15.0,
            "health must be stored via the trait object, not silently dropped"
        );
        assert_eq!(
            entity.health(),
            15.0,
            "inherent accessor sees the same value"
        );

        let changed_again = as_dyn.set_health(15.0);
        assert!(
            !changed_again,
            "setting the same value again should report unchanged"
        );
    }

    #[test]
    fn test_living_entity_equipment() {
        let entity = LivingEntity::new(1, "minecraft:zombie");

        // Start empty
        assert!(entity.get_item_in_slot(EquipmentSlot::Helmet).is_empty());

        // Set helmet
        entity.set_helmet(GeyserItemStack::new(1, 1));
        assert!(!entity.get_item_in_slot(EquipmentSlot::Helmet).is_empty());

        // Switch hands
        entity.set_hand(GeyserItemStack::new(2, 1));
        entity.set_offhand(GeyserItemStack::new(3, 1));
        entity.switch_hands();
        assert_eq!(entity.main_hand_item().java_id(), 3);
        assert_eq!(entity.off_hand_item().java_id(), 2);
    }

    #[test]
    fn test_health_attribute() {
        let entity = LivingEntity::new(1, "minecraft:zombie");
        entity.set_health(15.0);
        entity.set_max_health(20.0);

        let attr = entity.create_health_attribute();
        assert_eq!(attr.name, "minecraft:health");
        assert_eq!(attr.min, 0.0);
        assert_eq!(attr.max, 20.0);
        assert_eq!(attr.value, 15.0);
    }

    #[test]
    fn geyser_attribute_type_preserves_java_and_bedrock_domains() {
        assert_eq!(
            GeyserAttributeType::MovementSpeed.java_identifier(),
            Some("minecraft:movement_speed")
        );
        assert_eq!(
            GeyserAttributeType::MovementSpeed.bedrock_identifier(),
            Some("minecraft:movement")
        );
        assert_eq!(GeyserAttributeType::Luck.minimum(), -1024.0);
        assert_eq!(GeyserAttributeType::BlockInteractionRange.default_value(), 4.5);

        let health = BedrockAttribute::from_type_with_maximum(
            GeyserAttributeType::Health,
            13.0,
            40.0,
        )
        .expect("health has a Bedrock representation");
        assert_eq!(health.name, "minecraft:health");
        assert_eq!(health.min, 0.0);
        assert_eq!(health.max, 40.0);
        assert_eq!(health.value, 13.0);
        assert_eq!(health.default, 20.0);

        assert!(BedrockAttribute::from_type(GeyserAttributeType::Armor, 6.0).is_none());
        assert_eq!(GeyserAttributeType::Absorption.java_identifier(), None);
    }
}
