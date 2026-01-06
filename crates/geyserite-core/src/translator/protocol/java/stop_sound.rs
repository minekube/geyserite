//! Java stop sound translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaStopSoundTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaStopSoundTranslator.java
//!
//! Translates Java stop sound packets to Bedrock stop sound packets.

use bedrockrs_proto::v786::packets::StopSoundPacket;
use bedrockrs_proto::v786::GamePackets;
use geyserite_protocol_java::packets::ClientboundStopSoundPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::sound::translate_play_sound;

/// Translates Java stop sound packets
///
/// Stops playing sounds on the Bedrock client.
pub struct JavaStopSoundTranslator;

impl PacketTranslator<ClientboundStopSoundPacket> for JavaStopSoundTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundStopSoundPacket) {
        // If sound is None, stop all sounds
        if packet.sound.is_none() {
            let stop_packet = StopSoundPacket {
                sound_name: String::new(),
                stop_all_sounds: true,
                stop_music_legacy: false,
            };
            session.queue_upstream_packet(GamePackets::StopSound(stop_packet));
            return;
        }

        // Translate the specific sound to stop
        let sound_key = packet.sound.as_ref().unwrap();
        let bedrock_sound = translate_play_sound(&sound_key.to_string());

        let stop_packet = StopSoundPacket {
            sound_name: bedrock_sound.clone(),
            stop_all_sounds: false,
            stop_music_legacy: false,
        };

        session.queue_upstream_packet(GamePackets::StopSound(stop_packet));

        tracing::debug!(
            "[StopSound] Stopped {} -> {}",
            sound_key,
            bedrock_sound
        );
    }
}
