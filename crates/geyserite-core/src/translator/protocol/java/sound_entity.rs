//! Sounds that come from an entity
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSoundEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSoundEntityTranslator.java

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::sound::play_entity_sound;

pub use geyserite_protocol_java::packets::ClientboundSoundEntityPacket;

pub struct JavaSoundEntityTranslator;

impl PacketTranslator<ClientboundSoundEntityPacket> for JavaSoundEntityTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSoundEntityPacket) {
        if let Some(entity) = session.get_entity_by_java_id(packet.entity_id) {
            play_entity_sound(session, &packet.sound.name(), &entity, packet.volume, packet.pitch);
        }
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{PlaySoundPacket, SoundAttachOptions};
    use geyserite_protocol_java::data::{Sound, SoundCategory};

    use super::*;
    use crate::entity::Vec3f;
    use crate::session::cache::{TeleportCache, TeleportType};

    fn play(session: &GeyserSession, entity_id: i32) -> Vec<PlaySoundPacket> {
        let packet = ClientboundSoundEntityPacket {
            sound: Sound::Custom { name: "minecraft:entity.pig.death".to_string(), range: None },
            category: SoundCategory::Neutral,
            entity_id,
            volume: 0.5,
            pitch: 2.0,
            seed: 0,
        };
        JavaSoundEntityTranslator.translate(session, packet);
        session.take_sent()
    }

    #[tokio::test]
    async fn the_sound_follows_the_entity() {
        let session = GeyserSession::for_test().await;
        let player = session.player_entity();
        player.set_position(&session, Vec3f::new(1.0, 64.0, 3.0));
        // Positions of sounds are sent in eighths of a block, so the 1.62 of the player are 1.5
        let expected = |x| PlaySoundPacket {
            sound_attach_options: Some(SoundAttachOptions { runtime_entity_id: player.geyser_id() }),
            ..PlaySoundPacket::new("mob.pig.death", Vec3f::new(x, 65.5, 3.0).into(), 0.5, 2.0)
        };
        assert_eq!(play(&session, player.entity_id()), [expected(1.0)]);
        assert!(play(&session, 1234).is_empty());

        // The client is about to be there
        let target = Vec3f::new(5.0, 64.0, 3.0);
        session.set_unconfirmed_teleport(Some(TeleportCache::new(
            &session,
            target,
            Vec3f::zero(),
            0.0,
            0.0,
            1,
            TeleportType::KeepVelocity,
        )));
        assert_eq!(play(&session, player.entity_id()), [expected(5.0)]);
    }
}
