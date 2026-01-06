//! Java set entity link translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityLinkTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityLinkTranslator.java
//!
//! Handles leash attachment and detachment for entities.

use bedrockrs_proto::v786::enums::ActorEvent;
use bedrockrs_proto::v786::packets::{ActorEventPacket, SetActorDataPacket};
use bedrockrs_proto::v786::types::{ActorRuntimeID, PropertySyncData};
use bedrockrs_proto::v786::GamePackets;
use geyserite_protocol_java::packets::ClientboundSetEntityLinkPacket;

use crate::entity::base::{Entity, EntityFlag};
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

            // Send SetActorDataPacket with updated metadata
            let actor_data = holder.base().build_dirty_actor_data();
            if !actor_data.is_empty() {
                let data_packet = SetActorDataPacket {
                    target_runtime_id: ActorRuntimeID(holder_geyser_id),
                    actor_data,
                    synced_properties: PropertySyncData {
                        int_entries_list: vec![],
                        float_entries_list: vec![],
                    },
                    tick: 0,
                };
                session.queue_upstream_packet(GamePackets::SetActorData(data_packet));
            }

            // Send ActorEventPacket with LeashDestroyed
            let event_packet = ActorEventPacket {
                target_runtime_id: ActorRuntimeID(holder_geyser_id),
                event_id: ActorEvent::LeashDestroyed,
                data: 0,
            };
            session.queue_upstream_packet(GamePackets::ActorEvent(event_packet));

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

            // Send SetActorDataPacket with updated metadata
            let actor_data = holder.base().build_dirty_actor_data();
            if !actor_data.is_empty() {
                let data_packet = SetActorDataPacket {
                    target_runtime_id: ActorRuntimeID(holder_geyser_id),
                    actor_data,
                    synced_properties: PropertySyncData {
                        int_entries_list: vec![],
                        float_entries_list: vec![],
                    },
                    tick: 0,
                };
                session.queue_upstream_packet(GamePackets::SetActorData(data_packet));
            }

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
