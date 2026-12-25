//! Everything that is ridden like a horse
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/horse/AbstractHorseEntity.java

use bedrock_protocol_rs::packet::{ContainerType, EntityEventType};
use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::super::{Cx, EntityClass, Field};
use super::super::AnimalEntity;
use crate::entity::class::FoodTag;
use crate::entity::{BedrockAttribute, EntityFlag, EquipmentSlot, GeyserAttributeType};
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

pub struct AbstractHorseEntity {
    parent: AnimalEntity,
    /// Whether it can carry a chest. Those don't wear armor.
    pub(super) can_have_chest: Field<bool>,
}

impl Default for AbstractHorseEntity {
    fn default() -> Self {
        Self { parent: AnimalEntity::default(), can_have_chest: Field::new(false) }
    }
}

impl EntityClass for AbstractHorseEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // Bedrock needs to know the size to open the inventory
        cx.put_int(entity_data_id::CONTAINER_SIZE, 2);
        cx.set_flag(EntityFlag::WasdControlled, true);
    }

    fn spawn(&self, cx: Cx) {
        self.parent.spawn(cx);
        // The server doesn't send it for donkeys and mules, which can't jump without it. As part of
        // the spawn packet, it makes them jump much too high.
        cx.send_attributes(&BedrockAttribute::from_type(GeyserAttributeType::HorseJumpStrength, 0.5).into_iter().collect::<Vec<_>>());
    }

    fn update_saddled(&self, cx: Cx, saddled: bool) {
        // Shows the jump bar
        cx.set_flag(EntityFlag::CanPowerJump, saddled);
        self.parent.update_saddled(cx, saddled);
        cx.update_jump_lock();
    }

    fn does_jump_dismount(&self, cx: Cx) -> bool {
        !cx.flag(EntityFlag::Saddled)
    }

    fn set_horse_flags(&self, cx: Cx, flags: i8) {
        let is_tamed = flags & 0x02 != 0;
        cx.set_flag(EntityFlag::Tamed, is_tamed);
        cx.set_eating_flags(flags);
        let container = if is_tamed { ContainerType::Horse as i8 } else { 0 };
        cx.put_byte(entity_data_id::CONTAINER_TYPE, container);
    }

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::HORSE_FOOD)
    }

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        let is_baby = cx.class().is_baby(cx);
        if !is_baby {
            if cx.flag(EntityFlag::Tamed) && cx.session.sneaking() {
                return InteractiveTag::OpenContainer;
            }
            if cx.has_passengers() {
                return self.parent.test_mob_interaction(cx, hand, item);
            }
        }
        if !item.is_empty() {
            if cx.can_eat(item) {
                return InteractiveTag::Feed;
            }
            if self.test_saddle(cx) {
                return InteractiveTag::Saddle;
            }
            if !cx.flag(EntityFlag::Tamed) {
                // It gets angry
                return InteractiveTag::None;
            }
            if self.can_attach_chest(cx, item) {
                return InteractiveTag::AttachChest;
            }
            if self.opens_inventory(cx, item, is_baby) {
                return InteractiveTag::OpenContainer;
            }
        }
        if is_baby {
            self.parent.test_mob_interaction(cx, hand, item)
        } else {
            InteractiveTag::Mount
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        let is_baby = cx.class().is_baby(cx);
        if !is_baby {
            if cx.flag(EntityFlag::Tamed) && cx.session.sneaking() {
                return InteractionResult::Success;
            }
            if cx.has_passengers() {
                return self.parent.mob_interact(cx, hand, item);
            }
        }
        if !item.is_empty() {
            if cx.can_eat(item) {
                if is_baby {
                    cx.play_entity_event(EntityEventType::BabyAnimalFeed, 0);
                }
                return InteractionResult::Consume;
            }
            if self.test_saddle(cx)
                || !cx.flag(EntityFlag::Tamed)
                || self.can_attach_chest(cx, item)
                || self.opens_inventory(cx, item, is_baby)
            {
                return InteractionResult::Success;
            }
        }
        if is_baby {
            self.parent.mob_interact(cx, hand, item)
        } else {
            // Gets on it
            InteractionResult::Success
        }
    }

    fn can_use_slot(&self, cx: Cx, slot: EquipmentSlot) -> bool {
        slot != EquipmentSlot::Saddle
            || cx.is_alive() && !cx.class().is_baby(cx) && cx.flag(EntityFlag::Tamed)
    }
}

impl AbstractHorseEntity {
    /// It opens the inventory for every item that has no other use, also if it's not a saddle.
    pub fn test_saddle(&self, cx: Cx) -> bool {
        !self.can_have_chest.get() && cx.is_alive() && !cx.flag(EntityFlag::Baby) && cx.flag(EntityFlag::Tamed)
    }

    fn can_attach_chest(&self, cx: Cx, item: &GeyserItemStack) -> bool {
        self.can_have_chest.get() && cx.is(item, "chest") && !cx.flag(EntityFlag::Chested)
    }

    fn opens_inventory(&self, cx: Cx, item: &GeyserItemStack, is_baby: bool) -> bool {
        !self.can_have_chest.get() && cx.identifier(item).ends_with("_horse_armor")
            || !is_baby && !cx.flag(EntityFlag::Saddled) && cx.is(item, "saddle")
    }
}

impl Cx<'_> {
    /// What the flags of all horses and camels have in common
    pub(super) fn set_eating_flags(self, flags: i8) {
        const EATING: i32 = 0x20;
        const MOUTH_OPEN: i32 = 0x80;
        let is_eating = flags & 0x10 != 0;
        let is_mouth_open = flags & 0x40 != 0;
        self.set_flag(EntityFlag::Eating, is_eating);
        self.set_flag(EntityFlag::Standing, flags & 0x20 != 0);
        // A horse that a player feeds doesn't lower its head
        let horse_flags = match (is_mouth_open, is_eating) {
            (true, _) => MOUTH_OPEN,
            (false, true) => EATING,
            (false, false) => 0,
        };
        // Bedrock 26.40 made it a long
        if self.session.protocol_version() >= 2168 {
            self.put_long(entity_data_id::HORSE_FLAGS, horse_flags.into());
        } else {
            self.put_int(entity_data_id::HORSE_FLAGS, horse_flags);
        }
        if is_mouth_open {
            // Java doesn't send what it eats
            let wheat = self.session.item_mappings().get_by_identifier("minecraft:wheat");
            self.play_eating(wheat.map_or(0, |wheat| wheat.bedrock_runtime_id));
        }
    }

    /// The player may only press jump if that doesn't throw them off.
    pub fn update_jump_lock(self) {
        let player = self.session.player_entity();
        if self.base().passengers().contains(&player.geyser_id()) {
            player.lock_jump_in_vehicle(self.session, Some(self.entity));
        }
    }
}
