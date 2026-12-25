//! Ported from: org/geysermc/geyser/entity/type/living/animal/HoglinEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::{Cx, EntityClass, Field};
use super::AnimalEntity;
use crate::entity::class::FoodTag;
use crate::session::cache::tags::ItemTag;

#[derive(Default)]
pub struct HoglinEntity {
    parent: AnimalEntity,
    is_immune_to_zombification: Field<bool>,
}

impl EntityClass for HoglinEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.target_player();
        cx.update_shaking();
    }

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::HOGLIN_FOOD)
    }

    fn is_shaking(&self, cx: Cx) -> bool {
        !self.is_immune_to_zombification.get() && !cx.is_piglin_safe() || self.parent.is_shaking(cx)
    }

    fn can_be_leashed(&self, _cx: Cx) -> bool {
        true
    }

    fn is_enemy(&self, _cx: Cx) -> bool {
        true
    }

    fn use_arm_swing_attack(&self, _cx: Cx) -> bool {
        true
    }
}

impl HoglinEntity {
    pub fn set_immune_to_zombification(&self, cx: Cx, is_immune: bool) {
        self.is_immune_to_zombification.set(is_immune);
        cx.update_shaking();
    }
}

impl Cx<'_> {
    /// Without a target, some animations of Bedrock don't play.
    pub fn target_player(self) {
        let player = self.session.player_entity().geyser_id();
        self.put_long(entity_data_id::TARGET_EID, player as i64);
    }

    /// Whether piglins and hoglins don't turn into zombies here
    pub fn is_piglin_safe(self) -> bool {
        self.session.dimension_type().is_some_and(|dimension| dimension.piglin_safe)
    }
}
