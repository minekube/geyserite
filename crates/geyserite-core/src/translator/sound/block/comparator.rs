//! Comparator interaction sound
//!
//! Ported from: org/geysermc/geyser/translator/sound/block/ComparatorSoundInteractionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/sound/block/ComparatorSoundInteractionTranslator.java
//!
//! `@SoundTranslator(blocks = "comparator")`

use bedrock_protocol_rs::packet::{level_events, LevelEventPacket};
use bedrock_protocol_rs::types::Vector3f;

use crate::registry::BlockRegistries;
use crate::session::GeyserSession;
use crate::translator::sound::block_sound_interaction_translator::InteractionBlockState;
use crate::translator::sound::SoundInteractionTranslator;

/// Plays the click level event when a player right-clicks a comparator to change its mode.
pub struct ComparatorSoundInteractionTranslator;

impl SoundInteractionTranslator<InteractionBlockState> for ComparatorSoundInteractionTranslator {
    fn translate(&self, session: &GeyserSession, position: (f32, f32, f32), state: InteractionBlockState) {
        // Matches Java's `state.getValue(Properties.MODE_COMPARATOR).equals("compare")`.
        let compare_mode = BlockRegistries::comparator_compare_mode()
            .get(&state.java_block_state)
            .unwrap_or(true);
        // Java reuses the generic `SOUND_CLICK` level event here rather than a dedicated
        // comparator sound (the Java source itself has an inline comment musing whether a new,
        // comparator-specific ID should exist instead - it doesn't, so this matches Java as-is).
        let data = if compare_mode { 500 } else { 550 };

        let packet = LevelEventPacket {
            event_type: level_events::SOUND_CLICK,
            position: Vector3f::new(position.0, position.1, position.2),
            data,
        };
        session.send_packet(&packet);
    }
}
