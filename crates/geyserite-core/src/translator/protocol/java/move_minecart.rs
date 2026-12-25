//! Java move minecart translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveMinecartTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveMinecartTranslator.java

use crate::entity::class::vehicle::MinecartEntity;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet and types for java_handler
pub use geyserite_protocol_java::packets::{ClientboundMoveMinecartPacket, MinecartStep};

/// Translator for Java move minecart packets
pub struct JavaMoveMinecartTranslator;

impl PacketTranslator<ClientboundMoveMinecartPacket> for JavaMoveMinecartTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveMinecartPacket) {
        let Some(entity) = session.get_entity_by_java_id(packet.entity_id) else { return };
        if let Some(minecart) = entity.class().find::<MinecartEntity>() {
            minecart.add_steps(packet.lerp_steps);
        }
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
    use crate::entity::Vec3f;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{
        finish_movement, spawn, standing_player,
    };

    #[tokio::test]
    async fn minecarts_go_to_the_last_step() {
        let session = standing_player().await;
        session.set_using_experimental_minecart_logic(true);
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
        finish_movement(&session, minecart.as_ref());
        assert_eq!(minecart.position(), Vec3f::new(9.5, 64.0, 8.5));
        assert_eq!(minecart.base().yaw(), 90.0);
    }
}
