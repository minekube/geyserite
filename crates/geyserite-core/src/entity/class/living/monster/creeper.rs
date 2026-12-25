//! Ported from: org/geysermc/geyser/entity/type/living/monster/CreeperEntity.java

use bedrock_protocol_rs::packet::sound_events;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass, Field};
use super::MonsterEntity;
use crate::entity::EntityFlag;
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct CreeperEntity {
    parent: MonsterEntity,
    /// By a player with flint and steel
    is_ignited: Field<bool>,
}

impl EntityClass for CreeperEntity {
    inherit!();

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if cx.is_in_tag(item, &ItemTag::CREEPER_IGNITERS) {
            InteractiveTag::IgniteCreeper
        } else {
            self.parent.test_mob_interaction(cx, hand, item)
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if cx.is_in_tag(item, &ItemTag::CREEPER_IGNITERS) {
            cx.play_sound_event(sound_events::IGNITE);
            InteractionResult::Success
        } else {
            self.parent.mob_interact(cx, hand, item)
        }
    }
}

impl CreeperEntity {
    pub fn set_swelling(&self, cx: Cx, direction: i32) {
        // Java sends -1 for one that is ignited, although it swells
        if !self.is_ignited.get() {
            cx.set_flag(EntityFlag::Ignited, direction == 1);
        }
    }

    pub fn set_ignited(&self, cx: Cx, is_ignited: bool) {
        self.is_ignited.set(is_ignited);
        cx.set_flag(EntityFlag::Ignited, is_ignited);
    }
}
