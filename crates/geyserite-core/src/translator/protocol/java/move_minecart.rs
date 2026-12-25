//! Java move minecart translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveMinecartTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveMinecartTranslator.java
//!
//! Unlike Java Geyser, which spreads the steps over three ticks, this moves to the last step at once.

use crate::entity::Vec3f;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet and types for java_handler
pub use geyserite_protocol_java::packets::{ClientboundMoveMinecartPacket, MinecartStep};

/// Translator for Java move minecart packets
pub struct JavaMoveMinecartTranslator;

impl PacketTranslator<ClientboundMoveMinecartPacket> for JavaMoveMinecartTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveMinecartPacket) {
        let Some(step) = packet.lerp_steps.last() else { return };
        let Some(minecart) = session.get_entity_by_java_id(packet.entity_id) else { return };
        let position = Vec3f::new(step.x as f32, step.y as f32, step.z as f32);
        let on_ground = minecart.is_on_ground();
        minecart.move_absolute(position, 180.0 - step.y_rot, step.x_rot, 0.0, on_ground, false, session);
    }
}

impl JavaMoveMinecartTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaMoveMinecartTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::data::EntityType;

    use super::*;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{spawn, standing_player};

    #[tokio::test]
    async fn minecarts_go_to_the_last_step() {
        let session = standing_player().await;
        let minecart = spawn(&session, 7, EntityType::Minecart, (8.5, 64.0, 8.5));
        let step = |x, y_rot| MinecartStep {
            x,
            y: 64.0,
            z: 8.5,
            mov_x: 0.0,
            mov_y: 0.0,
            mov_z: 0.0,
            y_rot,
            x_rot: 0.0,
            weight: 1.0,
        };
        let lerp_steps = vec![step(9.0, 0.0), step(9.5, 90.0)];
        let packet = ClientboundMoveMinecartPacket { entity_id: 7, lerp_steps };
        JavaMoveMinecartTranslator.translate(&session, packet);
        assert_eq!(minecart.position(), Vec3f::new(9.5, 64.0, 8.5));
        assert_eq!(minecart.yaw(), 90.0);
    }
}
