//! Java set passengers translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetPassengersTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetPassengersTranslator.java
//!
//! This translator handles entity passenger updates - when entities mount or dismount
//! other entities (horses, boats, minecarts, etc.).

use bedrock_protocol_rs::packet::{EntityLinkData, EntityLinkType, SetEntityLinkPacket};

use std::sync::Arc;

use crate::entity::{base::Vec3f, EntityApiView};
use crate::entity::vehicle::VehicleKind;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use geyserite_api::{EventBus, ServerDismountEntityEvent, ServerMountEntityEvent};

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundSetPassengersPacket;

/// Translator for Java set passengers packets
pub struct JavaSetPassengersTranslator;

impl PacketTranslator<ClientboundSetPassengersPacket> for JavaSetPassengersTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetPassengersPacket) {
        // Get vehicle info (includes session player check)
        let vehicle = match session.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::debug!(
                    "SetPassengers for unknown vehicle entity {}",
                    packet.entity_id
                );
                return;
            }
        };
        let vehicle_geyser_id = vehicle.geyser_id();
        let previous_passengers = vehicle.base().passengers();
        // Java dispatches through `instanceof ClientVehicle`, not Bedrock
        // identifier text. The generic Rust spawn path retains the canonical
        // Java type, which covers every boat wood variant and custom Bedrock
        // definition without a brittle string snapshot.
        let vehicle_kind = vehicle.java_entity_type().and_then(VehicleKind::from_java_type);

        let player_geyser_id = session.player_entity().geyser_id();

        // Build list of new passengers (Geyser IDs)
        let mut new_passengers: Vec<u64> = Vec::new();

        // Process new passengers (includes session player check)
        for (i, &passenger_id) in packet.passenger_ids.iter().enumerate() {
            let passenger = match session.get_entity_by_java_id(passenger_id) {
                Some(p) => p,
                None => {
                    // Passenger not in cache - may be outside tracking range
                    // Another SetPassengers will be sent when they're spawned
                    tracing::trace!(
                        "Passenger {} not in cache for vehicle {}",
                        passenger_id,
                        packet.entity_id
                    );
                    continue;
                }
            };

            let passenger_geyser_id = passenger.geyser_id();
            new_passengers.push(passenger_geyser_id);

            // Check if this is the player
            let is_player = passenger_geyser_id == player_geyser_id;

            // First passenger is the rider (controls the vehicle)
            let link_type = if i == 0 {
                EntityLinkType::Rider
            } else {
                EntityLinkType::Passenger
            };

            // Send entity link packet to Bedrock
            send_entity_link(session, vehicle_geyser_id, passenger_geyser_id, link_type);

            // Update passenger's vehicle reference
            passenger.base().set_vehicle(Some(vehicle_geyser_id));
            // Stop simulating entity movement when it becomes a passenger
            passenger.base().set_motion(Vec3f::zero());

            // The Java event fires after the relationship and motion are
            // established, so listeners see the same live passenger state.
            if let (Some(vehicle_view), Some(passenger_view)) = (
                EntityApiView::from_entity_ref(&vehicle),
                EntityApiView::from_entity_ref(&passenger),
            ) {
                let mut event = ServerMountEntityEvent::new(
                    Arc::new(vehicle_view),
                    Arc::new(passenger_view),
                );
                crate::geyser::Geyser::instance().event_bus().fire(&mut event);
            }

            if is_player {
                tracing::debug!(
                    "Player mounted vehicle {} (entity {})",
                    vehicle_geyser_id,
                    packet.entity_id
                );
                // Set player vehicle reference
                session.player_entity().set_vehicle(Some(vehicle_geyser_id));
                session.set_in_client_predicted_vehicle(false);
                if let Some(kind) = vehicle_kind {
                    let base = vehicle.base();
                    session.mount_client_vehicle(
                        kind,
                        vehicle_geyser_id,
                        base.position(),
                        base.bounding_box_width(),
                        base.bounding_box_height(),
                    );
                }
                session
                    .entity_cache()
                    .read()
                    .set_player_vehicle(Some(vehicle_geyser_id));
            }
        }

        // Handle passengers that were removed - send EntityLinkType::Remove
        let mut dismount_events = Vec::new();
        {
            let entity_cache = session.entity_cache().read();
            for old_passenger_geyser_id in &previous_passengers {
                if !new_passengers.contains(old_passenger_geyser_id) {
                    // This passenger was removed - send Remove link
                    send_entity_link(
                        session,
                        vehicle_geyser_id,
                        *old_passenger_geyser_id,
                        EntityLinkType::Remove,
                    );

                    // Clear the passenger's vehicle reference
                    if let Some(passenger) =
                        entity_cache.get_entity_by_geyser_id(*old_passenger_geyser_id)
                    {
                        passenger.base().set_vehicle(None);
                        if let (Some(vehicle_view), Some(passenger_view)) = (
                            EntityApiView::from_entity_ref(&vehicle),
                            EntityApiView::from_entity_ref(&crate::session::EntityRef::Cached(
                                passenger.clone(),
                            )),
                        ) {
                            dismount_events.push((vehicle_view, passenger_view));
                        }
                    }

                    // Check if this was the player
                    if *old_passenger_geyser_id == player_geyser_id {
                        session.player_entity().set_vehicle(None);
                        session.entity_cache().read().set_player_vehicle(None);
                        session.set_in_client_predicted_vehicle(false);
                        session.dismount_client_vehicle(vehicle_geyser_id);
                        session.set_steering_left(false);
                        session.set_steering_right(false);
                        session.cancel_dismount_check();
                        tracing::debug!(
                            "Player dismounted from vehicle {} (entity {})",
                            vehicle_geyser_id,
                            packet.entity_id
                        );
                        if let (Some(vehicle_view), Some(passenger_view)) = (
                            EntityApiView::from_entity_ref(&vehicle),
                            EntityApiView::from_entity_ref(&crate::session::EntityRef::SessionPlayer(
                                session.player_entity(),
                            )),
                        ) {
                            dismount_events.push((vehicle_view, passenger_view));
                        }
                    }
                }
            }
        }

        // Extensions may consult the entity cache, so never fire while its
        // read lock is held.
        for (vehicle, passenger) in dismount_events {
            let mut event = ServerDismountEntityEvent::new(Arc::new(vehicle), Arc::new(passenger));
            crate::geyser::Geyser::instance().event_bus().fire(&mut event);
        }

        // Update vehicle's passenger list. Mirrors Java's `LivingEntity.setPassengers`
        // override: whether the vehicle currently has passengers now factors into its own
        // nametag visibility (a living entity acting as a vehicle hides its own name), so we
        // must recompute and re-send the nametag here - see commit 3e9112967 ("Fix: hide living
        // entity name when it is a vehicle (#6290)").
        {
            let entity_cache = session.entity_cache().read();
            if let Some(vehicle) = entity_cache.get_entity_by_java_id(packet.entity_id) {
                vehicle.base().set_passengers(new_passengers.clone());
                crate::entity::refresh_nametag_after_passengers_change(session, vehicle.as_ref());
                crate::entity::send_dirty_entity_data(session, vehicle.as_ref());
            }
        }

        tracing::trace!(
            "SetPassengers: vehicle={} (geyser {}), {} passengers (was {})",
            packet.entity_id,
            vehicle_geyser_id,
            new_passengers.len(),
            previous_passengers.len()
        );
    }
}

/// Send an entity link packet to the Bedrock client
fn send_entity_link(
    session: &GeyserSession,
    vehicle_geyser_id: u64,
    passenger_geyser_id: u64,
    link_type: EntityLinkType,
) {
    let entity_link = EntityLinkData::new(
        vehicle_geyser_id as i64,
        passenger_geyser_id as i64,
        link_type,
    );

    let link_packet = SetEntityLinkPacket::new(entity_link);

    session.send_packet(&link_packet);
}

impl JavaSetPassengersTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSetPassengersTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_link_type_values() {
        assert_eq!(EntityLinkType::Remove as u8, 0);
        assert_eq!(EntityLinkType::Rider as u8, 1);
        assert_eq!(EntityLinkType::Passenger as u8, 2);
    }

    #[test]
    fn test_empty_passengers() {
        let packet = ClientboundSetPassengersPacket {
            entity_id: 100,
            passenger_ids: vec![],
        };
        assert!(packet.passenger_ids.is_empty());
    }

    #[test]
    fn test_multiple_passengers() {
        let packet = ClientboundSetPassengersPacket {
            entity_id: 100,
            passenger_ids: vec![101, 102, 103],
        };
        assert_eq!(packet.passenger_ids.len(), 3);
        assert_eq!(packet.passenger_ids[0], 101); // Rider
    }
}
