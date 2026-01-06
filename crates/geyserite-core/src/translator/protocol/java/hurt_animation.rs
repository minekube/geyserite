//! Java hurt animation translator
//!
//! Ported from: No direct equivalent in Geyser (uses DamageEvent instead)
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/ClientboundHurtAnimationPacket.java
//!
//! Handles hurt animation packets - plays damage/hurt animation on entities.
//! This packet was added in newer protocol versions and triggers the red flash + knockback animation.

use bedrockrs_proto::v786::enums::ActorEvent;
use bedrockrs_proto::v786::packets::ActorEventPacket;
use bedrockrs_proto::v786::types::ActorRuntimeID;
use bedrockrs_proto::v786::GamePackets;

use geyserite_protocol_java::packets::clientbound::ClientboundHurtAnimationPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java hurt animation packets
///
/// Sends an entity event to trigger the hurt animation (red flash) on Bedrock.
pub struct JavaHurtAnimationTranslator;

impl PacketTranslator<ClientboundHurtAnimationPacket> for JavaHurtAnimationTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundHurtAnimationPacket) {
        let entity_cache = session.entity_cache().read();
        let entity = match entity_cache.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!("Received hurt animation for unknown entity {}", packet.entity_id);
                return;
            }
        };

        let geyser_id = entity.geyser_id();
        drop(entity_cache);

        // Send hurt animation as HURT event
        let event_packet = ActorEventPacket {
            target_runtime_id: ActorRuntimeID(geyser_id),
            event_id: ActorEvent::Hurt,
            data: 0,
        };

        tracing::debug!(
            "Sending hurt animation for entity {} (geyser_id={}), yaw={}",
            packet.entity_id,
            geyser_id,
            packet.yaw
        );

        if session.is_spawned() {
            session.queue_upstream_packet(GamePackets::ActorEvent(event_packet));
        } else {
            session.queue_post_start_game_packet(GamePackets::ActorEvent(event_packet));
        }
    }
}
