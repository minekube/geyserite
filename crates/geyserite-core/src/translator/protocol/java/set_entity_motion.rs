//! Java entity motion/velocity translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityMotionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityMotionTranslator.java
//!
//! Handles entity velocity updates from the Java server.

use bedrock_protocol_rs::packet::{SetEntityMotionPacket};
        use bedrock_protocol_rs::types::Vector3f;

use geyserite_protocol_java::packets::clientbound::ClientboundSetEntityMotionPacket;

use crate::entity::Vec3f as EntityVec3f;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java entity motion packets to Bedrock SetEntityMotion packets
pub struct JavaSetEntityMotionTranslator;

impl PacketTranslator<ClientboundSetEntityMotionPacket> for JavaSetEntityMotionTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetEntityMotionPacket) {
        // Use session method to find entity (includes session player check)
        let entity = match session.get_entity_by_java_id(packet.entity_id) {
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

        // Check if this is a horse-like entity that the player is riding
        // Horses for some reason teleport back when a SetEntityMotionPacket is sent while
        // a player is riding on them. Java clients seem to ignore it anyways.
        if let Some(entity_type) = entity.java_entity_type() {
            if entity_type.is_horse_like() {
                if let Some(vehicle_id) = session.player_entity().vehicle() {
                    if vehicle_id == entity.geyser_id() {
                        // Player is riding this horse - skip the motion packet
                        return;
                    }
                }
            }

            // Don't bother sending entity motion packets for items
            // since the client doesn't seem to care
            if entity_type.is_item() {
                return;
            }
        }

        // Send Bedrock packet
        let motion_packet = SetEntityMotionPacket::with_tick(
            entity.geyser_id(),
            Vector3f::new(motion.x, motion.y, motion.z),
            session.world_cache().world_ticks() as u64,
        );

        session.send_packet(&motion_packet);
    }
}
