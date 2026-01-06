//! Living entity - entities with health and equipment
//!
//! Ported from: org/geysermc/geyser/entity/type/LivingEntity.java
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
    Health,
    MovementSpeed,
    AttackDamage,
    FollowRange,
    KnockbackResistance,
    HorseJumpStrength,
    FlyingSpeed,
    Scale,
}

impl GeyserAttributeType {
    /// Get the Bedrock identifier
    pub fn bedrock_identifier(&self) -> &'static str {
        match self {
            Self::Health => "minecraft:health",
            Self::MovementSpeed => "minecraft:movement",
            Self::AttackDamage => "minecraft:attack_damage",
            Self::FollowRange => "minecraft:follow_range",
            Self::KnockbackResistance => "minecraft:knockback_resistance",
            Self::HorseJumpStrength => "minecraft:horse.jump_strength",
            Self::FlyingSpeed => "minecraft:flying_speed",
            Self::Scale => "minecraft:scale",
        }
    }

    /// Get minimum value
    pub fn minimum(&self) -> f32 {
        match self {
            Self::Health => 0.0,
            Self::MovementSpeed => 0.0,
            Self::AttackDamage => 0.0,
            Self::FollowRange => 0.0,
            Self::KnockbackResistance => 0.0,
            Self::HorseJumpStrength => 0.0,
            Self::FlyingSpeed => 0.0,
            Self::Scale => 0.0625,
        }
    }

    /// Get maximum value
    pub fn maximum(&self) -> f32 {
        match self {
            Self::Health => 1024.0,
            Self::MovementSpeed => 1024.0,
            Self::AttackDamage => 2048.0,
            Self::FollowRange => 2048.0,
            Self::KnockbackResistance => 1.0,
            Self::HorseJumpStrength => 2.0,
            Self::FlyingSpeed => 1024.0,
            Self::Scale => 16.0,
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

    /// Create from a Geyser attribute type with a value
    pub fn from_type(attr_type: GeyserAttributeType, value: f32) -> Self {
        Self {
            name: attr_type.bedrock_identifier(),
            min: attr_type.minimum(),
            max: attr_type.maximum(),
            value,
            default: value,
        }
    }
}

/// A living entity with health, equipment, and attributes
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

    /// Whether the entity is at max frozen ticks (shaking)
    is_max_frozen_state: RwLock<bool>,

    /// Base scale (for baby variants, etc.)
    scale: RwLock<f32>,

    /// Attribute scale (from Java attributes)
    attribute_scale: RwLock<f32>,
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
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, entity_type: &'static str, position: Vec3f) -> Self {
        let entity = Self::new(geyser_id, entity_type);
        entity.base.set_position(position);
        entity
    }

    // Health methods

    /// Get current health
    pub fn health(&self) -> f32 {
        *self.health.read()
    }

    /// Set current health
    pub fn set_health(&self, health: f32) {
        let max = self.max_health();
        // Ensure health doesn't exceed max
        let clamped = health.max(0.0);
        let mut h = self.health.write();
        *h = clamped;
        // If health > max, bump max health
        if clamped > max {
            *self.max_health.write() = clamped;
        }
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
            GeyserAttributeType::Health.bedrock_identifier(),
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
    pub fn set_saddle(&self, stack: GeyserItemStack) {
        self.equipment.write().insert(EquipmentSlot::Saddle, stack);
        // TODO: Update SADDLED flag based on whether stack has equippable component
    }

    /// Set main hand
    pub fn set_hand(&self, stack: GeyserItemStack) {
        self.equipment
            .write()
            .insert(EquipmentSlot::MainHand, stack);
    }

    /// Set off hand
    pub fn set_offhand(&self, stack: GeyserItemStack) {
        self.equipment
            .write()
            .insert(EquipmentSlot::OffHand, stack);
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
    pub fn update_armor(&self, session: &GeyserSession) {
        if !self.base.is_valid() {
            return;
        }

        let helmet = self.get_item_in_slot(EquipmentSlot::Helmet);
        let chestplate = self.get_item_in_slot(EquipmentSlot::Chestplate);
        let leggings = self.get_item_in_slot(EquipmentSlot::Leggings);
        let boots = self.get_item_in_slot(EquipmentSlot::Boots);
        let body = self.get_item_in_slot(EquipmentSlot::Body);

        // TODO: Handle banner helmet swap for Java->Bedrock

        send_mob_armor_equipment(
            session,
            self.base.geyser_id(),
            &helmet,
            &chestplate,
            &leggings,
            &boots,
            &body,
        );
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
}

impl Entity for LivingEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.entity_type
    }
}

/// Send MobArmorEquipmentPacket to Bedrock client
fn send_mob_armor_equipment(
    session: &GeyserSession,
    runtime_id: u64,
    helmet: &GeyserItemStack,
    chestplate: &GeyserItemStack,
    leggings: &GeyserItemStack,
    boots: &GeyserItemStack,
    body: &GeyserItemStack,
) {
    use bedrockrs_proto::v786::packets::MobArmorEquipmentPacket;
    use bedrockrs_proto::v786::types::ActorRuntimeID;
    use bedrockrs_proto::v786::GamePackets;

    let packet = MobArmorEquipmentPacket {
        target_runtime_id: ActorRuntimeID(runtime_id),
        head: item_to_network_descriptor(helmet),
        torso: item_to_network_descriptor(chestplate),
        legs: item_to_network_descriptor(leggings),
        feet: item_to_network_descriptor(boots),
        body: item_to_network_descriptor(body),
    };

    session.queue_upstream_packet(GamePackets::MobArmorEquipment(packet));
}

/// Send MobEquipmentPacket for main hand
fn send_mob_equipment_main_hand(
    session: &GeyserSession,
    runtime_id: u64,
    item: &GeyserItemStack,
) {
    use bedrockrs_proto::v786::enums::ContainerID;
    use bedrockrs_proto::v786::packets::MobEquipmentPacket;
    use bedrockrs_proto::v786::types::ActorRuntimeID;
    use bedrockrs_proto::v786::GamePackets;

    let packet = MobEquipmentPacket {
        target_runtime_id: ActorRuntimeID(runtime_id),
        item: item_to_network_descriptor(item),
        slot: 0,
        selected_slot: -1,
        container_id: ContainerID::Inventory,
    };

    session.queue_upstream_packet(GamePackets::MobEquipment(packet));
}

/// Send MobEquipmentPacket for off hand
fn send_mob_equipment_off_hand(
    session: &GeyserSession,
    runtime_id: u64,
    item: &GeyserItemStack,
) {
    use bedrockrs_proto::v786::enums::ContainerID;
    use bedrockrs_proto::v786::packets::MobEquipmentPacket;
    use bedrockrs_proto::v786::types::ActorRuntimeID;
    use bedrockrs_proto::v786::GamePackets;

    let packet = MobEquipmentPacket {
        target_runtime_id: ActorRuntimeID(runtime_id),
        item: item_to_network_descriptor(item),
        slot: 0,
        selected_slot: -1,
        container_id: ContainerID::Offhand,
    };

    session.queue_upstream_packet(GamePackets::MobEquipment(packet));
}

/// Convert a GeyserItemStack to NetworkItemStackDescriptor
///
/// TODO: This is a simplified version. Full implementation needs item translation.
fn item_to_network_descriptor(
    item: &GeyserItemStack,
) -> bedrockrs_proto::v786::types::NetworkItemStackDescriptor {
    use bedrockrs_proto::v786::types::NetworkItemStackDescriptor;

    if item.is_empty() {
        // Empty/air item
        NetworkItemStackDescriptor::air()
    } else {
        // TODO: Proper item translation through ItemTranslator
        // For now, create a basic descriptor
        NetworkItemStackDescriptor::from_runtime_id(
            item.java_id(), // This should be Bedrock runtime ID after translation
            item.amount() as u16,
            0, // aux value/damage
            item.net_id(),
            0, // block runtime ID
        )
    }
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
}
