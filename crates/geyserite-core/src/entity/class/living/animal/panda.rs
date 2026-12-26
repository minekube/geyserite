//! Ported from: org/geysermc/geyser/entity/type/living/animal/PandaEntity.java

use bedrock_protocol_rs::packet::EntityEventType;
use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass, Field};
use super::AnimalEntity;
use crate::entity::EntityFlag;
use crate::entity::class::FoodTag;
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

/// The value is the variant on Bedrock
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Gene {
    #[default]
    Normal,
    Lazy,
    Worried,
    Playful,
    Brown,
    Weak,
    Aggressive,
}

impl Gene {
    fn from_id(id: i8) -> Self {
        match id {
            1 => Self::Lazy,
            2 => Self::Worried,
            3 => Self::Playful,
            4 => Self::Brown,
            5 => Self::Weak,
            6 => Self::Aggressive,
            _ => Self::Normal,
        }
    }

    fn is_recessive(self) -> bool {
        matches!(self, Self::Brown | Self::Weak)
    }
}

#[derive(Default)]
pub struct PandaEntity {
    parent: AnimalEntity,
    main_gene: Field<Gene>,
    hidden_gene: Field<Gene>,
}

impl EntityClass for PandaEntity {
    inherit!();

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::PANDA_FOOD)
    }

    /// On Java nobody can put a lead on it
    fn can_be_leashed(&self, _cx: Cx) -> bool {
        false
    }

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if self.is_scared_by_thunder(cx) {
            InteractiveTag::None
        } else {
            self.parent.test_mob_interaction(cx, hand, item)
        }
    }

    fn mob_interact(&self, cx: Cx, _hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if self.is_scared_by_thunder(cx) {
            InteractionResult::Pass
        } else if cx.flag(EntityFlag::LayingDown) {
            // Stands up
            InteractionResult::Success
        } else if cx.can_eat(item) {
            if cx.flag(EntityFlag::Baby) {
                cx.play_entity_event(EntityEventType::BabyAnimalFeed, 0);
            }
            InteractionResult::Success
        } else {
            InteractionResult::Pass
        }
    }
}

impl PandaEntity {
    pub fn set_eating_counter(&self, cx: Cx, count: i32) {
        cx.set_flag(EntityFlag::Eating, count > 0);
        cx.put_int(entity_data_id::EATING_COUNTER, count);
        if count != 0 {
            // Also air has a number that isn't 0
            let item = cx.session.item_mappings().get_mapping(cx.main_hand().java_id());
            cx.play_eating(item.map_or(0, |item| item.bedrock_runtime_id));
        }
    }

    pub fn set_main_gene(&self, cx: Cx, gene: i8) {
        self.main_gene.set(Gene::from_id(gene));
        self.update_appearance(cx);
    }

    pub fn set_hidden_gene(&self, cx: Cx, gene: i8) {
        self.hidden_gene.set(Gene::from_id(gene));
        self.update_appearance(cx);
    }

    pub fn set_panda_flags(&self, cx: Cx, flags: i8) {
        let is_sitting = flags & 0x08 != 0;
        cx.set_flag(EntityFlag::Sneezing, flags & 0x02 != 0);
        cx.set_flag(EntityFlag::Rolling, flags & 0x04 != 0);
        cx.set_flag(EntityFlag::Sitting, is_sitting);
        // The flag alone doesn't show it
        let amount = if is_sitting { 1.0 } else { 0.0 };
        cx.put_float(entity_data_id::SITTING_AMOUNT, amount);
        cx.put_float(entity_data_id::SITTING_AMOUNT_PREVIOUS, amount);
        cx.set_flag(EntityFlag::LayingDown, flags & 0x10 != 0);
    }

    fn update_appearance(&self, cx: Cx) {
        let main_gene = self.main_gene.get();
        let is_visible = !main_gene.is_recessive() || main_gene == self.hidden_gene.get();
        let shown = if is_visible { main_gene } else { Gene::Normal };
        cx.put_int(entity_data_id::VARIANT, shown as i32);
    }

    fn is_scared_by_thunder(&self, cx: Cx) -> bool {
        self.main_gene.get() == Gene::Worried && cx.session.is_thunder()
    }
}

impl Cx<'_> {
    /// Shows the particles of an item that the entity eats.
    pub fn play_eating(self, bedrock_item_id: i32) {
        self.play_entity_event(EntityEventType::EatingItem, bedrock_item_id << 16);
    }
}
