//! Particles that the server shows
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaLevelParticlesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaLevelParticlesTranslator.java

use crate::level::particle::{particle_sender, ParticleRandomization};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub use geyserite_protocol_java::packets::ClientboundLevelParticlesPacket;

const MAX_PARTICLES: i32 = 100;

pub struct JavaLevelParticlesTranslator;

impl PacketTranslator<ClientboundLevelParticlesPacket> for JavaLevelParticlesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundLevelParticlesPacket) {
        let Some(show) = particle_sender(session, &packet.particle) else {
            tracing::debug!("Unhandled particle: {:?}", packet.particle);
            return;
        };
        // Zero means one without an offset
        let amount = if packet.amount == 0 { 1 } else { packet.amount.min(MAX_PARTICLES) };
        for _ in 0..amount {
            show(&ParticleRandomization::of_packet(&packet));
        }
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::SpawnParticleEffectPacket;
    use bedrock_protocol_rs::types::Vector3f;
    use geyserite_protocol_java::data::{Particle, ParticleType};
    use geyserite_protocol_java::packets::clientbound::ParticleRandomization as Kind;

    use super::*;

    fn flames(amount: i32, randomization: Kind) -> ClientboundLevelParticlesPacket {
        ClientboundLevelParticlesPacket {
            long_distance: false,
            always_show: false,
            x: 1.0,
            y: 2.0,
            z: 3.0,
            offset_x: 0.5,
            offset_y: 0.0,
            offset_z: 0.0,
            max_speed_x: 2.0,
            max_speed_y: 0.0,
            max_speed_z: 0.0,
            randomization,
            amount,
            particle: Particle::new(ParticleType::Flame),
        }
    }

    #[tokio::test]
    async fn the_amount_decides_whether_particles_spread() {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let show = |amount, randomization| -> Vec<SpawnParticleEffectPacket> {
            JavaLevelParticlesTranslator.translate(&session, flames(amount, randomization));
            session.take_sent()
        };
        let exact = show(0, Kind::Default);
        assert_eq!(exact.len(), 1);
        assert_eq!(exact[0].identifier, "minecraft:basic_flame_particle");
        assert_eq!(exact[0].position, Vector3f::new(1.0, 2.0, 3.0));

        let spread = show(1000, Kind::Default);
        assert_eq!(spread.len(), 100);
        assert!(spread.iter().all(|it| it.position.y == 2.0 && it.position.z == 3.0));
        // Normally distributed around the center: some are farther away than the offset
        let far = spread.iter().filter(|it| (it.position.x - 1.0).abs() > 0.5).count();
        assert!((5..75).contains(&far), "{far}");
        // These are never farther away, and all on one side
        let spread = show(1000, Kind::Alternative);
        assert!(spread.iter().all(|it| (1.0..=1.5).contains(&it.position.x)));
        assert!(show(-1, Kind::Default).is_empty());
    }

    #[test]
    fn the_randomization_decides_about_the_speed() {
        let speed = |amount, kind| ParticleRandomization::of_packet(&flames(amount, kind)).speed;
        assert_eq!(speed(0, Kind::Default), [1.0, 0.0, 0.0]);
        assert_eq!(speed(1, Kind::Alternative), [2.0, 0.0, 0.0]);
        assert!((0.0..2.0).contains(&speed(1, Kind::AlternativeWithSpeed)[0]));
    }
}
