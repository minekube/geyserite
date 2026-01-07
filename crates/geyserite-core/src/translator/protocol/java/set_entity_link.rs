//! Java set entity link translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityLinkTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityLinkTranslator.java
//!
//! Handles leash attachment and detachment for entities.

use bedrock_protocol_rs::packet::{EntityEventPacket, EntityEventType, SetEntityDataPacket};
use bedrock_protocol_rs::types::EntityFlag as BedrockEntityFlag;
use geyserite_protocol_java::packets::ClientboundSetEntityLinkPacket;

use crate::entity::{Entity, EntityFlag};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java set entity link packets
///
/// Called when a leash is attached, removed, or updated from an entity.
pub struct JavaSetEntityLinkTranslator;

impl PacketTranslator<ClientboundSetEntityLinkPacket> for JavaSetEntityLinkTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetEntityLinkPacket) {
        // Get the entity being leashed
        let holder = match session.entity_cache().read().get_entity_by_java_id(packet.entity_id) {
            Some(entity) => entity,
            None => {
                tracing::debug!(
                    "[SetEntityLink] Entity {} not found in cache",
                    packet.entity_id
                );
                return;
            }
        };

        let holder_geyser_id = holder.geyser_id();

        if packet.attached_to_id == 0 {
            // Detach leash
            holder.base().set_flag(EntityFlag::Leashed, false);

            // Build and send SetEntityDataPacket with updated metadata
            let mut metadata = holder.base().build_dirty_entity_data();
            metadata.set_flag(BedrockEntityFlag::Leashed, false);
            // TODO: Set LEASH_HOLDER_EID to -1 when EntityDataMap supports it

            let data_packet = SetEntityDataPacket::new(holder_geyser_id)
                .with_metadata(metadata)
                .with_tick(session.world_cache().world_ticks() as u64);
            session.send_packet(&data_packet);

            // Send EntityEventPacket with RemoveLeash
            let event_packet = EntityEventPacket::new(
                holder_geyser_id,
                EntityEventType::RemoveLeash,
                0,
            );
            session.send_packet(&event_packet);

            tracing::debug!(
                "[SetEntityLink] Removed leash from entity {} (geyser_id={})",
                packet.entity_id,
                holder_geyser_id
            );
        } else {
            // Attach leash
            let attached_to = match session.entity_cache().read().get_entity_by_java_id(packet.attached_to_id) {
                Some(entity) => entity,
                None => {
                    tracing::debug!(
                        "[SetEntityLink] Attached entity {} not found in cache",
                        packet.attached_to_id
                    );
                    return;
                }
            };

            let attached_to_geyser_id = attached_to.geyser_id();

            // Set LEASHED flag to true
            holder.base().set_flag(EntityFlag::Leashed, true);

            // Build and send SetEntityDataPacket with updated metadata
            let mut metadata = holder.base().build_dirty_entity_data();
            metadata.set_flag(BedrockEntityFlag::Leashed, true);
            // TODO: Set LEASH_HOLDER_EID to attached_to_geyser_id when EntityDataMap supports it

            let data_packet = SetEntityDataPacket::new(holder_geyser_id)
                .with_metadata(metadata)
                .with_tick(session.world_cache().world_ticks() as u64);
            session.send_packet(&data_packet);

            tracing::debug!(
                "[SetEntityLink] Entity {} (geyser_id={}) leashed to {} (geyser_id={})",
                packet.entity_id,
                holder_geyser_id,
                packet.attached_to_id,
                attached_to_geyser_id
            );
        }
    }
}
