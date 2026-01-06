//! Java sound translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSoundTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSoundTranslator.java
//!
//! Translates Java sound packets to Bedrock sound packets.

use geyserite_protocol_java::packets::ClientboundSoundPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::sound::play_sound;

/// Translates Java sound packets
///
/// Converts Java sound events to appropriate Bedrock sound packets.
pub struct JavaSoundTranslator;

impl PacketTranslator<ClientboundSoundPacket> for JavaSoundTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSoundPacket) {
        let position = vek::Vec3::new(
            packet.x as f32,
            packet.y as f32,
            packet.z as f32,
        );

        play_sound(
            session,
            &packet.sound,
            position,
            packet.volume,
            packet.pitch,
        );
    }
}
