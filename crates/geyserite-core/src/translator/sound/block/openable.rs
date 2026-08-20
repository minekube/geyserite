//! Door/trapdoor/fence gate interaction sound
//!
//! Ported from: org/geysermc/geyser/translator/sound/block/OpenableSoundInteractionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/sound/block/OpenableSoundInteractionTranslator.java
//!
//! `@SoundTranslator(blocks = {"door", "fence_gate"})`
//!
//! Note: the `"door"` block constraint above (checked by the registration/dispatch layer against
//! `state.identifier.contains("door")`) also matches trapdoors, since e.g. `"oak_trapdoor"`
//! contains the substring `"door"` - that's intentional and matches Java's own annotation value
//! exactly (this translator handles all three block families internally, see [`get_sound`]).

use bedrock_protocol_rs::packet::{sound_events, LevelSoundEventPacket};
use bedrock_protocol_rs::types::Vector3f;

use crate::registry::BlockRegistries;
use crate::session::GeyserSession;
use crate::translator::sound::block_sound_interaction_translator::InteractionBlockState;
use crate::translator::sound::SoundInteractionTranslator;

/// Plays the door/trapdoor/fence gate open or close sound.
pub struct OpenableSoundInteractionTranslator;

impl SoundInteractionTranslator<InteractionBlockState> for OpenableSoundInteractionTranslator {
    fn translate(&self, session: &GeyserSession, position: (f32, f32, f32), state: InteractionBlockState) {
        // Iron doors/trapdoors don't make this sound (they use a different, unported mechanism -
        // matches Java's early `if (identifier.contains("iron")) return;`).
        if state.identifier.contains("iron") {
            return;
        }

        // Matches Java's `state.getValue(Properties.OPEN, false)`.
        let open = BlockRegistries::open()
            .get(&state.java_block_state)
            .unwrap_or(false);
        let event = get_sound(open, &state.identifier);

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

/// Ported from `OpenableSoundInteractionTranslator#getSound`.
///
/// Checks `"_door"` (underscore-prefixed) before `"_trapdoor"`, matching Java exactly: a
/// trapdoor's base identifier (e.g. `"minecraft:oak_trapdoor"`) contains the substring `"door"`
/// but *not* `"_door"` (the character before "door" is "p", not "_"), so this correctly falls
/// through to the trapdoor branch rather than matching the door branch first.
fn get_sound(open: bool, identifier: &str) -> u32 {
    if identifier.contains("_door") {
        return if open { sound_events::DOOR_OPEN } else { sound_events::DOOR_CLOSE };
    }
    if identifier.contains("_trapdoor") {
        return if open { sound_events::TRAPDOOR_OPEN } else { sound_events::TRAPDOOR_CLOSE };
    }
    // Fence Gate
    if open {
        sound_events::FENCE_GATE_OPEN
    } else {
        sound_events::FENCE_GATE_CLOSE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn door_identifier_uses_door_sounds() {
        assert_eq!(get_sound(true, "minecraft:oak_door"), sound_events::DOOR_OPEN);
        assert_eq!(get_sound(false, "minecraft:oak_door"), sound_events::DOOR_CLOSE);
    }

    #[test]
    fn trapdoor_identifier_uses_trapdoor_sounds_not_door_sounds() {
        // Regression check for the "_door" vs "_trapdoor" ordering: a naive `contains("door")`
        // check would incorrectly match the door branch first.
        assert_eq!(get_sound(true, "minecraft:oak_trapdoor"), sound_events::TRAPDOOR_OPEN);
        assert_eq!(get_sound(false, "minecraft:oak_trapdoor"), sound_events::TRAPDOOR_CLOSE);
    }

    #[test]
    fn fence_gate_identifier_uses_fence_gate_sounds() {
        assert_eq!(get_sound(true, "minecraft:oak_fence_gate"), sound_events::FENCE_GATE_OPEN);
        assert_eq!(get_sound(false, "minecraft:oak_fence_gate"), sound_events::FENCE_GATE_CLOSE);
    }
}
