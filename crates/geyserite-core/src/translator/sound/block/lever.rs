//! Lever interaction sound
//!
//! Ported from: org/geysermc/geyser/translator/sound/block/LeverSoundInteractionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/sound/block/LeverSoundInteractionTranslator.java
//!
//! `@SoundTranslator(blocks = "lever")`

use bedrock_protocol_rs::packet::{level_events, LevelEventPacket};
use bedrock_protocol_rs::types::Vector3f;

use crate::level::block::types::BlockState;
use crate::session::GeyserSession;
use crate::translator::sound::SoundInteractionTranslator;

/// Plays the click level event when a player right-clicks a lever.
pub struct LeverSoundInteractionTranslator;

impl SoundInteractionTranslator<BlockState> for LeverSoundInteractionTranslator {
    fn translate(&self, session: &GeyserSession, position: (f32, f32, f32), state: BlockState) {
        let powered = state.is_true("powered");
        let data = if powered { 600 } else { 500 };

        let packet = LevelEventPacket {
            event_type: level_events::SOUND_CLICK,
            position: Vector3f::new(position.0, position.1, position.2),
            data,
        };
        session.send_packet(&packet);
    }
}
