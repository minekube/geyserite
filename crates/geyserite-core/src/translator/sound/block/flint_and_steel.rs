//! Flint and steel interaction sound
//!
//! Ported from: org/geysermc/geyser/translator/sound/block/FlintAndSteelInteractionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/sound/block/FlintAndSteelInteractionTranslator.java
//!
//! `@SoundTranslator(items = "flint_and_steel", ignoreSneakingWhileHolding = true)`

use bedrock_protocol_rs::packet::{sound_events, LevelSoundEventPacket};
use bedrock_protocol_rs::types::Vector3f;

use crate::session::GeyserSession;
use crate::translator::sound::block_sound_interaction_translator::InteractionBlockState;
use crate::translator::sound::SoundInteractionTranslator;

/// Plays the ignite sound when a player right-clicks a block with flint and steel.
pub struct FlintAndSteelInteractionTranslator;

impl SoundInteractionTranslator<InteractionBlockState> for FlintAndSteelInteractionTranslator {
    /// `state` is intentionally unused - matches Java, which never reads `state` in this
    /// translator either (the ignite sound doesn't depend on which block was right-clicked).
    fn translate(&self, session: &GeyserSession, position: (f32, f32, f32), _state: InteractionBlockState) {
        let packet = LevelSoundEventPacket::new(sound_events::IGNITE, Vector3f::new(position.0, position.1, position.2))
            .with_extra_data(-1)
            .with_identifier(":");
        session.send_packet(&packet);
    }
}
