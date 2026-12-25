//! Stops one or all sounds
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaStopSoundTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaStopSoundTranslator.java

use bedrock_protocol_rs::packet::StopSoundPacket;
use geyserite_protocol_java::packets::ClientboundStopSoundPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::sound::translate_sound_event;

pub struct JavaStopSoundTranslator;

impl PacketTranslator<ClientboundStopSoundPacket> for JavaStopSoundTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundStopSoundPacket) {
        let Some(java) = packet.sound else {
            session.send_packet(&StopSoundPacket::stop_all());
            return;
        };
        let bedrock = translate_sound_event(&java.to_string());
        session.send_packet(&StopSoundPacket::stop_sound(bedrock.sound.as_str()));
        tracing::debug!("[StopSound] Stopped {java} -> {}", bedrock.sound);
    }
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::data::ResourceKey;

    use super::*;

    #[tokio::test]
    async fn sounds_stop_by_their_bedrock_name() {
        let session = GeyserSession::for_test().await;
        for (java, bedrock, all) in [
            (Some("minecraft:entity.parrot.imitate.evoker"), "mob.evocation_illager.cast_spell", false),
            (Some("custom:sound"), "custom:sound", false),
            (None, "", true),
        ] {
            let packet = ClientboundStopSoundPacket { category: None, sound: java.map(ResourceKey::parse) };
            JavaStopSoundTranslator.translate(&session, packet);
            let sent = session.take_sent::<StopSoundPacket>();
            assert_eq!(sent.len(), 1);
            assert_eq!((sent[0].sound_name.as_str(), sent[0].stopping_all_sound), (bedrock, all));
        }
    }
}
