//! Java remove entities translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaRemoveEntitiesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaRemoveEntitiesTranslator.java
//!
//! Handles entity removal (despawning) from the Java server.

use bedrock_protocol_rs::packet::RemoveEntityPacket;

use geyserite_protocol_java::packets::clientbound::ClientboundRemoveEntitiesPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java remove entities packets to Bedrock RemoveActor packets
pub struct JavaRemoveEntitiesTranslator;

impl PacketTranslator<ClientboundRemoveEntitiesPacket> for JavaRemoveEntitiesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRemoveEntitiesPacket) {
        for entity_id in packet.entity_ids {
            // Look up entity in cache and get Geyser ID before removal
            let geyser_id = {
                let cache = session.entity_cache().read();
                cache.get_geyser_id(entity_id)
            };

            if let Some(geyser_id) = geyser_id {
                // `Entity.despawnEntity` remembers a vehicle removed while carrying the
                // local player. A later teleport for that Java entity must be interpreted as
                // the player's recovery teleport rather than dropped as an unknown entity.
                if let Some(vehicle) = session.get_entity_by_java_id(entity_id) {
                    if vehicle.java_entity_type() == Some(crate::entity::JavaEntityType::FishingBobber) {
                        session.remove_local_fishing_hook(entity_id);
                    }
                    if vehicle
                        .base()
                        .passengers()
                        .contains(&session.player_entity().geyser_id())
                    {
                        session
                            .player_entity()
                            .set_removed_player_vehicle_id(Some(entity_id));
                    }
                }
                // If the entity being removed is the one currently being spectated, stop
                // spectating immediately (restores the spectator's own visibility and hands the
                // camera back) rather than waiting for the next tick's `EntitySpectateHelper::tick`
                // self-heal (which also handles this, via the target's `is_valid()` going false
                // below, but only up to one tick / ~50ms later).
                //
                // Ported from: Java's `EntityCache.removeEntity(Entity)`:
                // `if (entity == session.getSpectatedEntity()) { EntitySpectateHelper.stop(session); }`.
                // This port's entity removal isn't centralized through one `EntityCache` method
                // like Java's (each removal call site duplicates the cache-remove + despawn +
                // RemoveEntityPacket send), so this check is duplicated at this call site - the
                // one that handles the server's normal `ClientboundRemoveEntitiesPacket` despawn
                // path, which is what a `ClientboundSetCameraPacket` target is realistically
                // ever removed through.
                if let Some(spectated) = session.spectated_entity() {
                    if spectated.entity_id() == entity_id {
                        crate::entity::spectate::EntitySpectateHelper::stop(session);
                    }
                }

                // Remove from cache (this also calls despawn on the entity).
                let removed_entity = session
                    .entity_cache()
                    .write()
                    .remove_entity_by_java_id(entity_id);

                // Send removal packet to Bedrock client
                let remove_packet = RemoveEntityPacket::new(geyser_id as i64);

                session.send_packet(&remove_packet);
                if let Some(entity) = removed_entity {
                    session.waypoint_remove_entity(entity.as_ref());
                    // Ported from: `FireworkEntity.despawnEntity()` override - stop the local
                    // player's elytra boost if this was the (last) rocket boosting them.
                    if entity.java_entity_type() == Some(crate::entity::JavaEntityType::FireworkRocket) {
                        session.despawn_firework_rocket(entity.geyser_id());
                    }
                }

                tracing::trace!("Removed entity {} (geyser: {})", entity_id, geyser_id);
            } else {
                tracing::trace!("RemoveEntities for unknown entity {}", entity_id);
            }
        }
    }
}
