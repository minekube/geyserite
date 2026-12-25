//! Ported from: org/geysermc/geyser/entity/type/living/monster/ZombieEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/monster/ZombieVillagerEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/monster/ZombifiedPiglinEntity.java

use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass, Field};
use super::super::merchant::villager::show_villager_data;
use super::MonsterEntity;
use crate::entity::metadata::VillagerData;
use crate::entity::EntityFlag;
use crate::inventory::GeyserItemStack;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct ZombieEntity {
    parent: MonsterEntity,
    is_converting_to_drowned: Field<bool>,
    is_converting_to_frostbite: Field<bool>,
}

impl EntityClass for ZombieEntity {
    inherit!();

    fn is_shaking(&self, cx: Cx) -> bool {
        self.is_converting_to_drowned.get() || self.is_converting_to_frostbite.get() || self.parent.is_shaking(cx)
    }

    fn use_arm_swing_attack(&self, _cx: Cx) -> bool {
        true
    }
}

impl ZombieEntity {
    pub fn set_zombie_baby(&self, cx: Cx, baby: bool) {
        cx.set_baby_scale(baby);
    }

    pub fn set_converting_to_drowned(&self, cx: Cx, is_converting: bool) {
        self.is_converting_to_drowned.set(is_converting);
        cx.update_shaking();
    }

    pub fn set_converting_to_frostbite(&self, cx: Cx, is_converting: bool) {
        self.is_converting_to_frostbite.set(is_converting);
        cx.update_shaking();
    }
}

#[derive(Default)]
pub struct ZombieVillagerEntity {
    parent: ZombieEntity,
}

impl EntityClass for ZombieVillagerEntity {
    inherit!();

    fn is_shaking(&self, cx: Cx) -> bool {
        cx.flag(EntityFlag::IsTransforming) || self.parent.is_shaking(cx)
    }

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if cx.is(item, "golden_apple") {
            InteractiveTag::Cure
        } else {
            self.parent.test_mob_interaction(cx, hand, item)
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if cx.is(item, "golden_apple") {
            // Java doesn't send if it is weak enough for that
            InteractionResult::Consume
        } else {
            self.parent.mob_interact(cx, hand, item)
        }
    }
}

impl ZombieVillagerEntity {
    pub fn set_transforming(&self, cx: Cx, is_transforming: bool) {
        cx.set_flag(EntityFlag::IsTransforming, is_transforming);
        cx.update_shaking();
    }

    /// The clothes only show with a resource pack.
    pub fn set_zombie_villager_data(&self, cx: Cx, data: VillagerData) {
        show_villager_data(cx, data);
    }
}

#[derive(Default)]
pub struct ZombifiedPiglinEntity {
    parent: ZombieEntity,
}

impl EntityClass for ZombifiedPiglinEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.set_flag(EntityFlag::FireImmune, true);
    }
}
