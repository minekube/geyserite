//! Evokers and illusioners
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/raid/SpellcasterIllagerEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::super::{Cx, EntityClass};
use super::RaidParticipantEntity;
use crate::entity::{EntityFlag, JavaEntityType};

#[derive(Default)]
pub struct SpellcasterIllagerEntity {
    parent: RaidParticipantEntity,
}

impl EntityClass for SpellcasterIllagerEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // Illusioners only exist on Java, a resource pack can show them
        cx.set_flag(EntityFlag::Bribed, cx.java_type() == JavaEntityType::Illusioner);
    }
}

impl SpellcasterIllagerEntity {
    pub fn set_spell_type(&self, cx: Cx, spell: i8) {
        let particle_color = match spell {
            // Summons vexes
            1 => Some(0xb3_b3_cc),
            // Attacks with fangs
            2 => Some(0x66_4d_59),
            // Dyes a sheep
            3 => Some(0xb3_80_33),
            _ => None,
        };
        cx.set_flag(EntityFlag::Casting, particle_color.is_some());
        cx.put_int(entity_data_id::EVOKER_SPELL_CASTING_COLOR, particle_color.unwrap_or(0));
    }
}
