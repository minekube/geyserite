//! Lever interaction sound
//!
//! Ported from: org/geysermc/geyser/translator/sound/block/LeverSoundInteractionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/sound/block/LeverSoundInteractionTranslator.java
//!
//! `@SoundTranslator(blocks = "lever")`

use bedrock_protocol_rs::packet::{level_events, LevelEventPacket};
use bedrock_protocol_rs::types::Vector3f;

use crate::registry::BlockRegistries;
use crate::session::GeyserSession;
use crate::translator::sound::block_sound_interaction_translator::InteractionBlockState;
use crate::translator::sound::SoundInteractionTranslator;

/// Plays the click level event when a player right-clicks a lever.
pub struct LeverSoundInteractionTranslator;

impl SoundInteractionTranslator<InteractionBlockState> for LeverSoundInteractionTranslator {
    fn translate(&self, session: &GeyserSession, position: (f32, f32, f32), state: InteractionBlockState) {
        // Matches Java's `state.getValue(Properties.POWERED)` (no default - Java would throw if
        // absent, but every lever state is populated by
        // `BlockRegistryPopulator::register_bedrock_blocks`'s derivation, so this only falls back
        // for a state this port failed to register, which should never happen for a real lever).
        let powered = BlockRegistries::powered()
            .get(&state.java_block_state)
            .unwrap_or(false);
        let data = if powered { 600 } else { 500 };

        let packet = LevelEventPacket {
            event_type: level_events::SOUND_CLICK,
            position: Vector3f::new(position.0, position.1, position.2),
            data,
        };
        session.send_packet(&packet);
    }
}
