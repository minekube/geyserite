//! Grass path interaction sound
//!
//! Ported from: org/geysermc/geyser/translator/sound/block/GrassPathInteractionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/sound/block/GrassPathInteractionTranslator.java
//!
//! `@SoundTranslator(blocks = "grass_path", items = "shovel", ignoreSneakingWhileHolding = true)`

use bedrock_protocol_rs::packet::{sound_events, LevelSoundEventPacket};
use bedrock_protocol_rs::types::Vector3f;

use crate::session::GeyserSession;
use crate::translator::sound::block_sound_interaction_translator::InteractionBlockState;
use crate::translator::sound::SoundInteractionTranslator;

/// Plays the item-use-on sound when a player right-clicks a grass path with a shovel.
pub struct GrassPathInteractionTranslator;

impl SoundInteractionTranslator<InteractionBlockState> for GrassPathInteractionTranslator {
    fn translate(&self, session: &GeyserSession, position: (f32, f32, f32), state: InteractionBlockState) {
        let extra_data = session
            .block_mappings()
            .map(|mappings| mappings.get_bedrock_block_id(state.java_block_state))
            .unwrap_or(0);
        let packet = LevelSoundEventPacket::new(sound_events::ITEM_USE_ON, Vector3f::new(position.0, position.1, position.2))
            .with_extra_data(extra_data)
            .with_identifier(":");
        session.send_packet(&packet);
    }
}
