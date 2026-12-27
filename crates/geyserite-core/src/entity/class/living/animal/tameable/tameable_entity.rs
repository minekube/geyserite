//! Animals that can belong to a player
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/tameable/TameableEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use uuid::Uuid;

use super::super::super::super::{Cx, EntityClass, Field};
use super::super::AnimalEntity;
use crate::entity::EntityFlag;

/// The owner is a player that is not here
const UNKNOWN_OWNER: i64 = i64::MAX;
const NO_OWNER: i64 = 0;

#[derive(Default)]
pub struct TameableEntity {
    parent: AnimalEntity,
    /// The id that the player has on Bedrock
    owner: Field<i64>,
}

impl EntityClass for TameableEntity {
    inherit!();

    fn set_tameable_flags(&self, cx: Cx, flags: i8) {
        cx.set_flag(EntityFlag::Sitting, flags & 0x01 != 0);
        cx.set_flag(EntityFlag::Angry, flags & 0x02 != 0);
        cx.set_flag(EntityFlag::Tamed, flags & 0x04 != 0);
    }

    fn can_be_leashed(&self, _cx: Cx) -> bool {
        true
    }
}

impl TameableEntity {
    pub fn set_owner(&self, cx: Cx, owner: Option<Uuid>) {
        let player = cx.session.player_entity();
        let owner = match owner {
            None => NO_OWNER,
            Some(uuid) if uuid == player.base().uuid() => player.geyser_id() as i64,
            Some(uuid) => {
                let owner = cx.session.entity_cache().read().get_player(&uuid);
                owner.map_or(UNKNOWN_OWNER, |owner| owner.geyser_id() as i64)
            }
        };
        self.owner.set(owner);
        cx.put_long(entity_data_id::OWNER_EID, owner);
    }

    pub fn is_owned_by_player(&self, cx: Cx) -> bool {
        self.owner.get() == cx.session.player_entity().geyser_id() as i64
    }

    pub fn has_owner(&self) -> bool {
        self.owner.get() != NO_OWNER
    }
}

/// Lets it sit down or stand up
pub fn sit_or_stand(cx: Cx) -> crate::util::InteractiveTag {
    use crate::util::InteractiveTag::{Sit, Stand};
    if cx.flag(EntityFlag::Sitting) {
        Stand
    } else {
        Sit
    }
}
