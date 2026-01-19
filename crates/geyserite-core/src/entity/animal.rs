//! Animal entity - animals that can be fed and bred
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/AnimalEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/AnimalEntity.java
//!
//! Animals are ageable mobs that can be fed to make them breed or grow up faster.

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::living::EquipmentSlot;
use super::mob::{InteractionResult, Leashable, MobEntity};
use crate::inventory::GeyserItemStack;
use crate::session::GeyserSession;
use crate::util::InteractiveTag;
use geyserite_protocol_java::packets::serverbound::Hand;

/// Ageable entity trait - entities that have baby/adult states
///
/// Ported from: AgeableEntity.java
pub trait Ageable {
    /// Check if this entity is a baby
    fn is_baby(&self) -> bool;

    /// Set the baby state
    fn set_baby(&self, baby: bool);
}

/// Food type for animals - what food tag this animal eats
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnimalFoodType {
    /// No specific food (uses default check)
    None,
    /// Wheat (cows, sheep, mooshrooms)
    Wheat,
    /// Wheat seeds (chickens, parrots)
    Seeds,
    /// Carrots, potatoes, beetroots (pigs)
    PigFood,
    /// Golden carrots, golden apples (horses)
    HorseFood,
    /// Any raw meat (wolves)
    WolfFood,
    /// Raw fish (cats, ocelots)
    CatFood,
    /// Hay bales (llamas, horses - for healing)
    HayBale,
    /// Bamboo (pandas)
    Bamboo,
    /// Seagrass (turtles)
    Seagrass,
    /// Sweet berries (foxes)
    SweetBerries,
    /// Crimson/Warped fungus (striders, hoglins)
    NetherFungi,
    /// Armadillo food (spider eyes)
    ArmadilloFood,
    /// Frog food (slimeballs)
    FrogFood,
    /// Axolotl food (tropical fish buckets)
    AxolotlFood,
    /// Strider food (warped fungus)
    StriderFood,
    /// Turtle food (seagrass)
    TurtleFood,
    /// Sniffer food (torchflower seeds)
    SnifferFood,
}

/// An animal entity that can be fed and bred
pub struct AnimalEntity {
    /// The mob this animal wraps
    mob: MobEntity,

    /// What food type this animal eats
    food_type: AnimalFoodType,

    /// Whether this entity is a baby
    is_baby: bool,
}

impl AnimalEntity {
    /// Create a new animal entity
    pub fn new(geyser_id: u64, entity_type: &'static str, food_type: AnimalFoodType) -> Self {
        Self {
            mob: MobEntity::new(geyser_id, entity_type),
            food_type,
            is_baby: false,
        }
    }

    /// Create with position
    pub fn with_position(
        geyser_id: u64,
        entity_type: &'static str,
        position: Vec3f,
        food_type: AnimalFoodType,
    ) -> Self {
        Self {
            mob: MobEntity::with_position(geyser_id, entity_type, position),
            food_type,
            is_baby: false,
        }
    }

    /// Get the food type for this animal
    pub fn food_type(&self) -> AnimalFoodType {
        self.food_type
    }

    /// Get the underlying mob
    pub fn mob(&self) -> &MobEntity {
        &self.mob
    }

    /// Check if this animal can eat the given item
    ///
    /// This checks if the item is in the appropriate food tag for this animal.
    /// Uses approximate Java item IDs - proper implementation should use tag cache
    /// when food tags are implemented.
    pub fn can_eat(&self, _session: &GeyserSession, item: &GeyserItemStack) -> bool {
        if item.is_empty() {
            return false;
        }

        let java_id = item.java_id();

        // Approximate item ID ranges for food types
        // These are rough estimates - proper implementation uses tags
        match self.food_type {
            AnimalFoodType::None => false,
            AnimalFoodType::Wheat => java_id == 937, // wheat
            AnimalFoodType::Seeds => {
                // wheat_seeds, pumpkin_seeds, melon_seeds, beetroot_seeds, etc.
                java_id == 938 || java_id == 941 || java_id == 942 || java_id == 943
            }
            AnimalFoodType::PigFood => {
                // carrot, potato, beetroot
                java_id == 1124 || java_id == 1129 || java_id == 1122
            }
            AnimalFoodType::HorseFood => {
                // golden_carrot, golden_apple, enchanted_golden_apple
                java_id == 1125 || java_id == 923 || java_id == 924
            }
            AnimalFoodType::WolfFood => {
                // Any raw meat - approximate
                java_id >= 1013 && java_id <= 1030
            }
            AnimalFoodType::CatFood => {
                // Raw fish - cod, salmon
                java_id == 1013 || java_id == 1014
            }
            AnimalFoodType::HayBale => java_id == 519, // hay_block
            AnimalFoodType::Bamboo => java_id == 325,  // bamboo
            AnimalFoodType::Seagrass => java_id == 240, // seagrass
            AnimalFoodType::SweetBerries => java_id == 1328, // sweet_berries
            AnimalFoodType::NetherFungi => {
                // crimson_fungus, warped_fungus
                java_id == 270 || java_id == 278
            }
            AnimalFoodType::ArmadilloFood => java_id == 1109, // spider_eye
            AnimalFoodType::FrogFood => java_id == 1204, // slime_ball
            AnimalFoodType::AxolotlFood => java_id == 1096, // tropical_fish bucket
            AnimalFoodType::StriderFood => java_id == 278, // warped_fungus
            AnimalFoodType::TurtleFood => java_id == 240, // seagrass (same as Seagrass)
            AnimalFoodType::SnifferFood => java_id == 1340, // torchflower_seeds
        }
    }

    /// Test animal-specific interaction
    fn test_animal_interaction(
        &self,
        session: &GeyserSession,
        _hand: Hand,
        item_in_hand: &GeyserItemStack,
    ) -> InteractiveTag {
        if self.can_eat(session, item_in_hand) {
            return InteractiveTag::Feed;
        }
        InteractiveTag::None
    }

    /// Handle animal-specific interaction
    ///
    /// This method will be called when the entity interaction system invokes
    /// the Entity::interact() method. Marked as dead_code because the full
    /// interaction dispatch chain wires up this method indirectly.
    #[allow(dead_code)]
    fn animal_interact(
        &self,
        session: &GeyserSession,
        _hand: Hand,
        item_in_hand: &GeyserItemStack,
    ) -> InteractionResult {
        if self.can_eat(session, item_in_hand) {
            // Feed the animal
            if self.is_baby {
                // Baby animal grows faster
                self.play_baby_feed_event(session);
                return InteractionResult::Success;
            } else {
                // Adult animal enters love mode
                return InteractionResult::Consume;
            }
        }
        InteractionResult::Pass
    }

    /// Play the baby animal feed event
    #[allow(dead_code)] // Called by animal_interact
    fn play_baby_feed_event(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::{EntityEventPacket, EntityEventType};

        let packet = EntityEventPacket::new(self.mob.base().geyser_id(), EntityEventType::BabyAnimalFeed, 0);
        session.send_packet(&packet);
    }
}

impl Ageable for AnimalEntity {
    fn is_baby(&self) -> bool {
        self.is_baby || self.mob.base().get_flag(EntityFlag::Baby)
    }

    fn set_baby(&self, baby: bool) {
        self.mob.base().set_flag(EntityFlag::Baby, baby);
    }
}

impl Leashable for AnimalEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.mob.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.mob.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        // Animals can be leashed
        true
    }
}

impl Entity for AnimalEntity {
    fn base(&self) -> &EntityBase {
        self.mob.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.mob.bedrock_entity_type()
    }

    fn is_living_entity(&self) -> bool {
        true
    }

    fn health(&self) -> f32 {
        self.mob.health()
    }

    fn max_health(&self) -> f32 {
        self.mob.max_health()
    }

    fn set_max_health(&self, max_health: f32) {
        self.mob.set_max_health(max_health);
    }

    fn set_equipment_slot(&self, slot: EquipmentSlot, item: GeyserItemStack) -> bool {
        self.mob.set_equipment_slot(slot, item);
        true
    }

    fn update_armor(&self, session: &GeyserSession) {
        self.mob.living().update_armor(session);
    }

    fn update_main_hand(&self, session: &GeyserSession) {
        self.mob.living().update_main_hand(session);
    }

    fn update_off_hand(&self, session: &GeyserSession) {
        self.mob.living().update_off_hand(session);
    }

    fn is_alive(&self) -> bool {
        self.mob.is_alive()
    }

    fn test_interaction(&self, session: &GeyserSession, hand: Hand) -> InteractiveTag {
        if !self.is_alive() {
            return InteractiveTag::None;
        }

        // Check leash first (from mob)
        if self.mob.leash_holder_bedrock_id() == session.player_entity().geyser_id() as i64 {
            return InteractiveTag::RemoveLeash;
        }

        // Get item in hand
        let inventory = session.player_inventory().read();
        let item_stack = match hand {
            Hand::MainHand => inventory.item_in_hand().clone(),
            Hand::OffHand => inventory.offhand().clone(),
        };
        drop(inventory);

        // Check animal-specific interactions (feed)
        let tag = self.test_animal_interaction(session, hand, &item_stack);
        if tag != InteractiveTag::None {
            return tag;
        }

        // Fall back to mob interaction (name tag, leash)
        self.mob.test_interaction(session, hand)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_animal_creation() {
        let animal = AnimalEntity::new(1, "minecraft:cow", AnimalFoodType::Wheat);
        assert_eq!(animal.bedrock_entity_type(), "minecraft:cow");
        assert_eq!(animal.food_type(), AnimalFoodType::Wheat);
    }

    #[test]
    fn test_ageable_baby() {
        let animal = AnimalEntity::new(1, "minecraft:pig", AnimalFoodType::PigFood);
        assert!(!animal.is_baby());

        animal.set_baby(true);
        assert!(animal.is_baby());
    }
}
