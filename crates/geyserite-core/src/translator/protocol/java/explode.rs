//! Explosions of TNT, creepers and others
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaExplodeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaExplodeTranslator.java

use bedrock_protocol_rs::packet::LevelEventGenericPacket;
use bedrock_protocol_rs::types::{LevelEvent, Vector3f};
use nbtx::Value;

use super::level_particles::particle_sender;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::nbt_map::Compound;
use crate::util::sound::play_sound;

pub use geyserite_protocol_java::packets::ClientboundExplodePacket;

pub struct JavaExplodeTranslator;

impl PacketTranslator<ClientboundExplodePacket> for JavaExplodeTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundExplodePacket) {
        let center =
            Vector3f::new(packet.center_x as f32, packet.center_y as f32, packet.center_z as f32);
        let particle = packet.explosion_particle.as_ref();
        if let Some(show) = particle.and_then(|particle| particle_sender(session, particle)) {
            show(center);
        }
        // Bedrock may show nothing for this one, but its own server sends it too
        session.send_packet(
            &LevelEventGenericPacket::new(LevelEvent::ParticleBlockExplosion.id()).with_tag(
                Compound::from([
                    ("originX".to_string(), Value::Float(center.x)),
                    ("originY".to_string(), Value::Float(center.y)),
                    ("originZ".to_string(), Value::Float(center.z)),
                ]),
            ),
        );

        // The formula of the Java client
        let pitch = (1.0 + (rand::random::<f32>() - rand::random::<f32>()) * 0.2) * 0.7;
        if let Some(sound) = &packet.explosion_sound {
            play_sound(session, sound, center, 4.0, pitch);
        }
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::PlaySoundPacket;
    use geyserite_protocol_java::data::{Particle, ParticleType, Sound, WeightedList};

    use super::*;
    use crate::registry::{ParticleRegistries, SoundRegistries};

    #[tokio::test]
    async fn an_explosion_is_seen_and_heard() {
        ParticleRegistries::load();
        SoundRegistries::load();
        let session = GeyserSession::for_test().await;
        let explode = || {
            let packet = ClientboundExplodePacket {
                center_x: 1.0,
                center_y: 2.0,
                center_z: 3.0,
                radius: 4.0,
                block_count: 0,
                explosion_particle: Some(Particle::new(ParticleType::Explosion)),
                explosion_sound: Some(Sound::Custom {
                    name: "minecraft:entity.generic.explode".to_string(),
                    range: None,
                }),
                block_particles: WeightedList::new(),
            };
            JavaExplodeTranslator.translate(&session, packet);
        };

        explode();
        let generic: Vec<LevelEventGenericPacket> = session.take_sent();
        assert_eq!(generic[0].event_type, LevelEvent::ParticleBlockExplosion.id());
        assert_eq!(generic[0].tag["originZ"], Value::Float(3.0));
        explode();
        let sound: Vec<PlaySoundPacket> = session.take_sent();
        assert_eq!((sound[0].sound.as_str(), sound[0].volume), ("random.explode", 4.0));
        assert!((0.56..=0.84).contains(&sound[0].pitch));
    }
}
