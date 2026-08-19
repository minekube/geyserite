//! Mob entity - living entities with AI that can be leashed
//!
//! Ported from: org/geysermc/geyser/entity/type/living/MobEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/MobEntity.java
//!
//! Mob entities extend living entities with AI, leashing, and name tag interactions.

use parking_lot::RwLock;

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::living::{EquipmentSlot, LivingEntity};
use crate::inventory::GeyserItemStack;
use crate::session::GeyserSession;
use crate::util::InteractiveTag;
use geyserite_protocol_java::packets::serverbound::Hand;

/// Leashable trait for entities that can be held by a lead
///
/// Ported from: org/geysermc/geyser/entity/type/Leashable.java
pub trait Leashable {
    /// Set the Bedrock entity ID of the leash holder
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64);

    /// Get the Bedrock entity ID of the leash holder (-1 if not leashed)
    fn leash_holder_bedrock_id(&self) -> i64;

    /// Check if this entity can be leashed (default: true)
    fn can_be_leashed(&self) -> bool {
        true
    }

    /// Check if this entity is currently leashed
    fn is_leashed(&self) -> bool {
        self.leash_holder_bedrock_id() != -1
    }
}

/// Interaction result for entity interactions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionResult {
    /// Interaction passed through (no action taken)
    Pass,
    /// Interaction succeeded
    Success,
    /// Interaction consumed the action
    Consume,
    /// Interaction failed
    Fail,
}

impl InteractionResult {
    /// Check if this result consumes the action
    pub fn consumes_action(&self) -> bool {
        matches!(self, Self::Success | Self::Consume)
    }
}

/// A mob entity with AI and leash support
///
/// Ported from: org/geysermc/geyser/entity/type/living/MobEntity.java
pub struct MobEntity {
    /// The living entity this mob wraps
    living: LivingEntity,

    /// Bedrock entity ID of the entity holding this mob's leash (-1 if not leashed)
    leash_holder_bedrock_id: RwLock<i64>,
}

impl MobEntity {
    /// Create a new mob entity
    pub fn new(geyser_id: u64, entity_type: &'static str) -> Self {
        Self {
            living: LivingEntity::new(geyser_id, entity_type),
            leash_holder_bedrock_id: RwLock::new(-1),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, entity_type: &'static str, position: Vec3f) -> Self {
        Self {
            living: LivingEntity::with_position(geyser_id, entity_type, position),
            leash_holder_bedrock_id: RwLock::new(-1),
        }
    }

    /// Get the living entity base
    pub fn living(&self) -> &LivingEntity {
        &self.living
    }

    /// Get mutable living entity base
    pub fn living_mut(&mut self) -> &mut LivingEntity {
        &mut self.living
    }

    /// Set mob flags from Java metadata
    ///
    /// Java mob flags byte (metadata ID 15 for mobs):
    /// - Bit 0: No AI
    /// - Bit 1: Left-handed
    /// - Bit 2: Aggressive (for some mobs)
    pub fn set_mob_flags(&self, flags: i8) {
        self.base().set_flag(EntityFlag::NoAi, (flags & 0x01) != 0);
        // Left-handed is handled differently in Bedrock
        // Aggressive flag varies by entity type
    }

    /// Check if this mob is an enemy (hostile)
    ///
    /// Used to determine if the mob can be leashed.
    /// Hostile mobs cannot be leashed in vanilla Minecraft.
    pub fn is_enemy(&self) -> bool {
        // Default: not hostile. Subclasses should override.
        false
    }

    /// Test mob-specific interaction
    ///
    /// Override in subclasses for specific mob interactions (feed, tame, etc.)
    pub fn test_mob_interaction(
        &self,
        _session: &GeyserSession,
        _hand: Hand,
        _item_in_hand: &GeyserItemStack,
    ) -> InteractiveTag {
        InteractiveTag::None
    }

    /// Handle mob-specific interaction
    ///
    /// Override in subclasses for specific mob interactions
    pub fn mob_interact(
        &self,
        _session: &GeyserSession,
        _hand: Hand,
        _item_in_hand: &GeyserItemStack,
    ) -> InteractionResult {
        InteractionResult::Pass
    }

    /// Check if this mob can have its equipment sheared off
    ///
    /// Ported from: MobEntity.canShearEquipment()
    pub fn can_shear_equipment(&self) -> bool {
        // Check if mob has passengers (can't shear if being ridden)
        // A mob cannot have equipment sheared off if it has passengers
        self.base().passengers().is_empty()
    }

    /// Check if interacting with a name tag would work
    fn check_interact_with_name_tag(
        &self,
        session: &GeyserSession,
        item_stack: &GeyserItemStack,
    ) -> InteractionResult {
        // Check if the name tag has a custom name component
        if let Some(components) = item_stack.components() {
            if components.custom_name.is_some() {
                // Name tag with a name - can be applied
                // Game mode 3 = spectator
                if session.game_mode() != 3 {
                    return InteractionResult::Success;
                }
            }
        }
        InteractionResult::Pass
    }

    // Forward LivingEntity methods

    /// Get current health
    pub fn health(&self) -> f32 {
        self.living.health()
    }

    /// Set current health
    pub fn set_health(&self, health: f32) -> bool {
        self.living.set_health(health)
    }

    /// Get max health
    pub fn max_health(&self) -> f32 {
        self.living.max_health()
    }

    /// Set max health
    pub fn set_max_health(&self, max_health: f32) {
        self.living.set_max_health(max_health);
    }

    /// Check if entity is alive
    pub fn is_alive(&self) -> bool {
        self.living.is_alive()
    }

    /// Get item in a slot
    pub fn get_item_in_slot(&self, slot: EquipmentSlot) -> GeyserItemStack {
        self.living.get_item_in_slot(slot)
    }

    /// Set equipment slot
    pub fn set_equipment_slot(&self, slot: EquipmentSlot, item: GeyserItemStack) {
        match slot {
            EquipmentSlot::Helmet => self.living.set_helmet(item),
            EquipmentSlot::Chestplate => self.living.set_chestplate(item),
            EquipmentSlot::Leggings => self.living.set_leggings(item),
            EquipmentSlot::Boots => self.living.set_boots(item),
            EquipmentSlot::Body => self.living.set_body(item),
            EquipmentSlot::Saddle => self.living.set_saddle(item),
            EquipmentSlot::MainHand => self.living.set_hand(item),
            EquipmentSlot::OffHand => self.living.set_offhand(item),
        }
    }
}

impl Leashable for MobEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        *self.leash_holder_bedrock_id.write() = bedrock_id;
        // Update LEASH_HOLDER entity data (ID 38)
        use bedrock_protocol_rs::types::EntityDataValue;
        self.base().set_entity_data(38, EntityDataValue::Long(bedrock_id));
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        *self.leash_holder_bedrock_id.read()
    }

    fn can_be_leashed(&self) -> bool {
        !self.is_enemy()
    }
}

impl Entity for MobEntity {
    fn base(&self) -> &EntityBase {
        self.living.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.living.bedrock_entity_type()
    }

    fn is_living_entity(&self) -> bool {
        true
    }

    fn health(&self) -> f32 {
        MobEntity::health(self)
    }

    fn max_health(&self) -> f32 {
        MobEntity::max_health(self)
    }

    fn set_max_health(&self, max_health: f32) {
        MobEntity::set_max_health(self, max_health);
    }

    fn set_health(&self, health: f32) -> bool {
        MobEntity::set_health(self, health)
    }

    fn set_equipment_slot(&self, slot: EquipmentSlot, item: GeyserItemStack) -> bool {
        MobEntity::set_equipment_slot(self, slot, item);
        true
    }

    fn update_armor(&self, session: &GeyserSession) {
        self.living.update_armor(session);
    }

    fn update_main_hand(&self, session: &GeyserSession) {
        self.living.update_main_hand(session);
    }

    fn update_off_hand(&self, session: &GeyserSession) {
        self.living.update_off_hand(session);
    }

    fn is_alive(&self) -> bool {
        MobEntity::is_alive(self)
    }

    fn test_interaction(&self, session: &GeyserSession, hand: Hand) -> InteractiveTag {
        if !self.is_alive() {
            // Dead entities can't be interacted with
            return InteractiveTag::None;
        }

        // Check if player is holding this mob's leash
        if self.leash_holder_bedrock_id() == session.player_entity().geyser_id() as i64 {
            return InteractiveTag::RemoveLeash;
        }

        // Get item in hand based on which hand
        let inventory = session.player_inventory().read();
        let item_stack = match hand {
            Hand::MainHand => inventory.item_in_hand().clone(),
            Hand::OffHand => inventory.offhand().clone(),
        };
        drop(inventory);

        // Check name tag interaction
        const NAME_TAG_ID: i32 = 1200; // Approximate - should use Items registry
        if item_stack.is(NAME_TAG_ID) {
            let result = self.check_interact_with_name_tag(session, &item_stack);
            if result.consumes_action() {
                return InteractiveTag::Name;
            }
        }

        // Check lead interaction
        const LEAD_ID: i32 = 1168; // Approximate - should use Items registry
        if item_stack.is(LEAD_ID) && self.can_be_leashed() {
            return InteractiveTag::Leash;
        }

        // Check mob-specific interactions
        let tag = self.test_mob_interaction(session, hand, &item_stack);
        if tag != InteractiveTag::None {
            return tag;
        }

        InteractiveTag::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mob_entity_creation() {
        let mob = MobEntity::new(1, "minecraft:zombie");
        assert_eq!(mob.bedrock_entity_type(), "minecraft:zombie");
        assert!(!mob.is_enemy());
    }

    #[test]
    fn test_leash_holder() {
        let mob = MobEntity::new(1, "minecraft:pig");
        assert_eq!(mob.leash_holder_bedrock_id(), -1);
        assert!(!mob.is_leashed());

        mob.set_leash_holder_bedrock_id(5);
        assert_eq!(mob.leash_holder_bedrock_id(), 5);
        assert!(mob.is_leashed());
    }

    #[test]
    fn test_mob_flags() {
        let mob = MobEntity::new(1, "minecraft:zombie");
        assert!(!mob.base().get_flag(EntityFlag::NoAi));

        mob.set_mob_flags(0x01); // NO_AI flag
        assert!(mob.base().get_flag(EntityFlag::NoAi));
    }

    #[test]
    fn test_can_be_leashed() {
        let mob = MobEntity::new(1, "minecraft:pig");
        assert!(mob.can_be_leashed()); // Passive mobs can be leashed
    }
}
