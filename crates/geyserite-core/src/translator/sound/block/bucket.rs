//! Bucket interaction sound
//!
//! Ported from: org/geysermc/geyser/translator/sound/block/BucketSoundInteractionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/sound/block/BucketSoundInteractionTranslator.java
//!
//! `@SoundTranslator(items = "bucket", ignoreSneakingWhileHolding = true)`

use bedrock_protocol_rs::packet::{sound_events, LevelSoundEventPacket};
use bedrock_protocol_rs::types::Vector3f;

use crate::translator::sound::block_sound_interaction_translator::{
    can_interact, item_java_identifier, InteractionBlockState,
};
use crate::session::GeyserSession;
use crate::translator::sound::SoundInteractionTranslator;

/// Plays the bucket fill/empty sound when a player right-clicks a block with a bucket.
pub struct BucketSoundInteractionTranslator;

impl SoundInteractionTranslator<InteractionBlockState> for BucketSoundInteractionTranslator {
    fn translate(&self, session: &GeyserSession, position: (f32, f32, f32), state: InteractionBlockState) {
        if !session.placed_bucket() {
            // No bucket was really interacted with
            return;
        }

        let item_in_hand = session.player_inventory().read().item_in_hand().clone();
        let hand_identifier = item_java_identifier(session, &item_in_hand);
        if !can_interact(session, &item_in_hand) {
            return;
        }

        // Matches Java's `identifier.contains("water[")`/`"lava["`/`"powder_snow"` checks against
        // `state.toString()`. Those Java checks are really just testing the block's base type
        // (the "[" only ever appears once, right after the block name, in Java's `toString()`) -
        // this port's `InteractionBlockState::identifier` doesn't carry state-property brackets
        // (see that type's doc comment), so this compares the base identifier directly instead,
        // which is behaviorally equivalent for this purpose.
        let sound_event = match hand_identifier.as_str() {
            "minecraft:bucket" => {
                if state.identifier == "minecraft:water" {
                    Some(sound_events::BUCKET_FILL_WATER)
                } else if state.identifier == "minecraft:lava" {
                    Some(sound_events::BUCKET_FILL_LAVA)
                } else if state.identifier.contains("powder_snow") {
                    Some(sound_events::BUCKET_FILL_POWDER_SNOW)
                } else {
                    None
                }
            }
            "minecraft:lava_bucket" => Some(sound_events::BUCKET_EMPTY_LAVA),
            "minecraft:axolotl_bucket"
            | "minecraft:cod_bucket"
            | "minecraft:salmon_bucket"
            | "minecraft:pufferfish_bucket"
            | "minecraft:tropical_fish_bucket"
            | "minecraft:tadpole_bucket" => Some(sound_events::BUCKET_EMPTY_FISH),
            "minecraft:water_bucket" => Some(sound_events::BUCKET_EMPTY_WATER),
            "minecraft:powder_snow_bucket" => Some(sound_events::BUCKET_EMPTY_POWDER_SNOW),
            _ => None,
        };

        if let Some(sound) = sound_event {
            let packet = LevelSoundEventPacket::new(sound, Vector3f::new(position.0, position.1, position.2))
                .with_extra_data(-1)
                .with_identifier(":");
            session.send_packet(&packet);
            session.set_placed_bucket(false);
        }
    }
}
