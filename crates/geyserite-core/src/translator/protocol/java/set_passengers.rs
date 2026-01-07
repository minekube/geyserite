//! Java set passengers translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetPassengersTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetPassengersTranslator.java
//!
//! This translator handles entity passenger updates - when entities mount or dismount
//! other entities (horses, boats, minecarts, etc.).

use bedrock_protocol_rs::packet::{EntityLinkData, EntityLinkType, SetEntityLinkPacket};

use crate::entity::Entity;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Packet for setting entity passengers
#[derive(Debug, Clone)]
pub struct ClientboundSetPassengersPacket {
    /// The entity ID of the vehicle
    pub entity_id: i32,
    /// The entity IDs of all passengers
    pub passenger_ids: Vec<i32>,
}

/// Translator for Java set passengers packets
pub struct JavaSetPassengersTranslator;

impl PacketTranslator<ClientboundSetPassengersPacket> for JavaSetPassengersTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetPassengersPacket) {
        // Get the vehicle entity from cache
        let entity_cache = session.entity_cache().read();
        let vehicle = match entity_cache.get_entity_by_java_id(packet.entity_id) {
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

        // Process new passengers
        for (i, &passenger_id) in packet.passenger_ids.iter().enumerate() {
            let passenger = match entity_cache.get_entity_by_java_id(passenger_id) {
                Some(p) => p,
                None => {
                    // Passenger not in cache - may be outside tracking range
                    tracing::trace!(
                        "Passenger {} not in cache for vehicle {}",
                        passenger_id,
                        packet.entity_id
                    );
                    continue;
                }
            };

            let passenger_geyser_id = passenger.geyser_id();

            // Check if this is the player
            let is_player = passenger_geyser_id == session.player_entity().geyser_id();

            // First passenger is the rider (controls the vehicle)
            let link_type = if i == 0 {
                EntityLinkType::Rider
            } else {
                EntityLinkType::Passenger
            };

            // Send entity link packet to Bedrock
            send_entity_link(session, vehicle_geyser_id, passenger_geyser_id, link_type);

            if is_player {
                tracing::debug!(
                    "Player mounted vehicle {} (entity {})",
                    vehicle_geyser_id,
                    packet.entity_id
                );
                // Set player vehicle reference
                session.player_entity().set_vehicle(Some(vehicle_geyser_id));
            }
        }

        // Handle empty passenger list (all passengers dismounted)
        if packet.passenger_ids.is_empty() {
            // Check if player was on this vehicle
            if session.player_entity().vehicle() == Some(vehicle_geyser_id) {
                session.player_entity().set_vehicle(None);
                tracing::debug!(
                    "Player dismounted from vehicle {} (entity {})",
                    vehicle_geyser_id,
                    packet.entity_id
                );
            }
            // Send Remove link for the vehicle to clear any remaining passengers client-side
            // In a full implementation, we'd track previous passengers per entity
        }

        tracing::trace!(
            "SetPassengers: vehicle={} (geyser {}), {} passengers",
            packet.entity_id,
            vehicle_geyser_id,
            packet.passenger_ids.len()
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
