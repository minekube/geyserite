//! Ported from: org/geysermc/geyser/entity/type/living/animal/SheepEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass, Field};
use super::AnimalEntity;
use crate::entity::class::FoodTag;
use crate::entity::EntityFlag;
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct SheepEntity {
    parent: AnimalEntity,
    color: Field<u8>,
}

impl EntityClass for SheepEntity {
    inherit!();

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::SHEEP_FOOD)
    }

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if cx.is(item, "shears") {
            return InteractiveTag::Shear;
        }
        match self.parent.test_mob_interaction(cx, hand, item) {
            InteractiveTag::None if self.can_dye(cx, item) => InteractiveTag::Dye,
            tag => tag,
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if cx.is(item, "shears") {
            return InteractionResult::Consume;
        }
        let result = self.parent.mob_interact(cx, hand, item);
        if result.consumes_action() {
            result
        } else if self.can_dye(cx, item) {
            InteractionResult::Success
        } else {
            InteractionResult::Pass
        }
    }
}

impl SheepEntity {
    pub fn set_sheep_flags(&self, cx: Cx, flags: i8) {
        cx.set_flag(EntityFlag::Sheared, flags & 0x10 != 0);
        let color = flags & 0x0f;
        self.color.set(color as u8);
        cx.put_byte(entity_data_id::COLOR, color);
    }

    fn can_dye(&self, cx: Cx, item: &GeyserItemStack) -> bool {
        !cx.flag(EntityFlag::Sheared) && cx.dye_color(item).is_some_and(|color| color != self.color.get())
    }
}
