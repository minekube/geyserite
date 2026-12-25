//! Donkeys, mules and llamas
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/horse/ChestedHorseEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::super::{Cx, EntityClass};
use super::AbstractHorseEntity;

#[derive(Default)]
pub struct ChestedHorseEntity {
    parent: AbstractHorseEntity,
}

impl EntityClass for ChestedHorseEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.can_have_chest.set(true);
        self.parent.initialize_metadata(cx);
        cx.put_int(entity_data_id::CONTAINER_SIZE, 16);
    }
}
