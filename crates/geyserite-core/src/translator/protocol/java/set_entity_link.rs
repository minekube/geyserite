//! Java set entity link translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityLinkTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityLinkTranslator.java
//!
//! Handles leash attachment and detachment for entities.

use bedrock_protocol_rs::packet::{EntityEventPacket, EntityEventType, SetEntityDataPacket};
use bedrock_protocol_rs::types::EntityFlag as BedrockEntityFlag;
use geyserite_protocol_java::packets::ClientboundSetEntityLinkPacket;

use crate::entity::EntityFlag;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java set entity link packets
///
/// Called when a leash is attached, removed, or updated from an entity.
pub struct JavaSetEntityLinkTranslator;

impl PacketTranslator<ClientboundSetEntityLinkPacket> for JavaSetEntityLinkTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetEntityLinkPacket) {
        // Get the entity being leashed (includes session player check)
        let holder = match session.get_entity_by_java_id(packet.entity_id) {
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

        // Java's `JavaSetEntityLinkTranslator` returns unless the holder is a
        // `Leashable`. Cached Rust entities use a type classification for that
        // same boundary, rather than allowing every entity with an EntityBase
        // to receive leash metadata.
        if !holder
            .java_entity_type()
            .is_some_and(|entity_type| entity_type.is_leashable())
        {
            return;
        }

        if packet.attached_to_id == 0 {
            // Detach leash
            holder.base().set_flag(EntityFlag::Leashed, false);
            holder.base().set_leash_holder_bedrock_id(-1);

            // Build and send SetEntityDataPacket with updated metadata
            let mut metadata = holder.base().build_dirty_entity_data();
            metadata.set_flag(BedrockEntityFlag::Leashed, false);
            metadata.set_leash_holder_eid(-1);

            let data_packet = SetEntityDataPacket::new(holder_geyser_id)
                .with_metadata(metadata)
                .with_tick(session.world_cache().game_ticks() as u64);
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
            // Attach leash (includes session player check)
            let attached_to = match session.get_entity_by_java_id(packet.attached_to_id) {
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
            holder
                .base()
                .set_leash_holder_bedrock_id(attached_to_geyser_id as i64);

            // Build and send SetEntityDataPacket with updated metadata
            let mut metadata = holder.base().build_dirty_entity_data();
            metadata.set_flag(BedrockEntityFlag::Leashed, true);
            metadata.set_leash_holder_eid(attached_to_geyser_id as i64);

            let data_packet = SetEntityDataPacket::new(holder_geyser_id)
                .with_metadata(metadata)
                .with_tick(session.world_cache().game_ticks() as u64);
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
