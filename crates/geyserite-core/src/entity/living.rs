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

    /// Whether the entity is at max frozen ticks (shaking effect)
    /// Set via entity metadata when frozen ticks reach max.
    /// Synced to Bedrock via EntityFlag.SHAKING in setFreezeTicksField.
    #[allow(dead_code)]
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

        let mut helmet = self.get_item_in_slot(EquipmentSlot::Helmet);
        let mut chestplate = self.get_item_in_slot(EquipmentSlot::Chestplate);
        let leggings = self.get_item_in_slot(EquipmentSlot::Leggings);
        let boots = self.get_item_in_slot(EquipmentSlot::Boots);
        let body = self.get_item_in_slot(EquipmentSlot::Body);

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
}

/// Send MobArmorEquipmentPacket to Bedrock client with full item translation
fn send_mob_armor_equipment(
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
fn send_mob_equipment_main_hand(session: &GeyserSession, runtime_id: u64, item: &GeyserItemStack) {
    use bedrock_protocol_rs::packet::MobEquipmentPacket;

    // ContainerId::Inventory = 0
    let packet = MobEquipmentPacket::new(runtime_id, item_to_item_data_with_session(session, item))
        .with_inventory_slot(0)
        .with_hotbar_slot(0)
        .with_container_id(0); // Inventory

    session.send_packet(&packet);
}

/// Send MobEquipmentPacket for off hand with full item translation
fn send_mob_equipment_off_hand(session: &GeyserSession, runtime_id: u64, item: &GeyserItemStack) {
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
    ItemData::new(item.java_id(), item.amount() as u8, damage as i32)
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
        bedrock_data.count as u8,
        bedrock_data.damage as i32,
    );

    // Set block runtime ID if this is a block item
    if bedrock_data.block_runtime_id != 0 {
        item_data.block_runtime_id = bedrock_data.block_runtime_id;
    }

    // Set NBT if present (serialize to bytes)
    if let Some(ref nbt) = bedrock_data.nbt {
        // Serialize NBT to bytes for the protocol
        if let Ok(bytes) = nbtx::to_net_bytes(nbt) {
            item_data.nbt_data = bytes;
        }
    }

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
