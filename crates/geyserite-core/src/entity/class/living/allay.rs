//! Ported from: org/geysermc/geyser/entity/type/living/AllayEntity.java

use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::{Cx, EntityClass, Field};
use super::MobEntity;
use crate::entity::EntityFlag;
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct AllayEntity {
    parent: MobEntity,
    can_duplicate: Field<bool>,
}

impl EntityClass for AllayEntity {
    inherit!();

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if self.takes_or_gives_item(cx, hand, item) {
            InteractiveTag::GiveItemToAllay
        } else {
            self.parent.test_mob_interaction(cx, hand, item)
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if self.takes_or_gives_item(cx, hand, item) {
            InteractionResult::Success
        } else {
            self.parent.mob_interact(cx, hand, item)
        }
    }
}

impl AllayEntity {
    pub fn set_dancing(&self, cx: Cx, dancing: bool) {
        cx.set_flag(EntityFlag::Dancing, dancing);
    }

    pub fn set_can_duplicate(&self, _cx: Cx, can_duplicate: bool) {
        self.can_duplicate.set(can_duplicate);
    }

    fn takes_or_gives_item(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> bool {
        let duplicates = self.can_duplicate.get()
            && cx.flag(EntityFlag::Dancing)
            && cx.is_in_tag(item, &ItemTag::DUPLICATES_ALLAYS);
        let holds_item = !cx.main_hand().is_empty();
        duplicates || if holds_item { hand == Hand::MainHand && item.is_empty() } else { !item.is_empty() }
    }
}
