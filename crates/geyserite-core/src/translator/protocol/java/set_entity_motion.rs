//! Java entity motion/velocity translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityMotionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityMotionTranslator.java
//!
//! Handles entity velocity updates from the Java server.

use bedrock_protocol_rs::packet::{SetEntityMotionPacket, Vector3f};

use geyserite_protocol_java::packets::clientbound::ClientboundSetEntityMotionPacket;

use crate::entity::{Entity, Vec3f as EntityVec3f};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java entity motion packets to Bedrock SetEntityMotion packets
pub struct JavaSetEntityMotionTranslator;

impl PacketTranslator<ClientboundSetEntityMotionPacket> for JavaSetEntityMotionTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetEntityMotionPacket) {
        // Look up entity in cache
        let entity = match session.entity_cache().read().get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!("SetEntityMotion for unknown entity {}", packet.entity_id);
                return;
            }
        };

        // Update entity velocity state
        let motion = EntityVec3f::new(
            packet.velocity_x as f32,
            packet.velocity_y as f32,
            packet.velocity_z as f32,
        );
        entity.set_motion(motion);

        // TODO: Handle special cases from Java:
        // - Skip for horses being ridden (teleports back the player)
        // - Skip for ItemEntity (client doesn't care)
        // These require entity type checking which we'll add with LivingEntity types

        // Send Bedrock packet
        let motion_packet = SetEntityMotionPacket::with_tick(
            entity.geyser_id(),
            Vector3f::new(motion.x, motion.y, motion.z),
            session.world_cache().world_ticks() as u64,
        );

        session.send_packet(&motion_packet);
    }
}
