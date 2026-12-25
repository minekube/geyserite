//! Button interaction sound
//!
//! Ported from: org/geysermc/geyser/translator/sound/block/ButtonSoundInteractionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/sound/block/ButtonSoundInteractionTranslator.java
//!
//! `@SoundTranslator(blocks = "button")`

use bedrock_protocol_rs::packet::{sound_events, LevelSoundEventPacket};
use bedrock_protocol_rs::types::Vector3f;

use crate::level::block::BlockState;
use crate::session::GeyserSession;
use crate::translator::sound::block_sound_interaction_translator::InteractionBlockState;
use crate::translator::sound::SoundInteractionTranslator;

/// Plays the button click sound when a player right-clicks a button.
pub struct ButtonSoundInteractionTranslator;

impl SoundInteractionTranslator<InteractionBlockState> for ButtonSoundInteractionTranslator {
    fn translate(&self, session: &GeyserSession, position: (f32, f32, f32), state: InteractionBlockState) {
        let powered = BlockState::from_java_id(state.java_block_state).is_true("powered");
        let event = if powered {
            sound_events::BUTTON_CLICK_ON
        } else {
            sound_events::BUTTON_CLICK_OFF
        };

        let extra_data = session
            .block_mappings()
            .map(|mappings| mappings.get_bedrock_block_id(state.java_block_state))
            .unwrap_or(0);

        let packet = LevelSoundEventPacket::new(
            event,
            Vector3f::new(position.0 + 0.5, position.1 + 0.5, position.2 + 0.5),
        )
        .with_extra_data(extra_data)
        .with_identifier(":");
        session.send_packet(&packet);
    }
}
