//! Java set passengers translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetPassengersTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetPassengersTranslator.java
//!
//! This translator handles entity passenger updates - when entities mount or dismount
//! other entities (horses, boats, minecarts, etc.).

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

/// Link type for entity relationships
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityLinkType {
    /// Remove the link
    Remove = 0,
    /// Main rider (controls the vehicle)
    Rider = 1,
    /// Passenger (doesn't control)
    Passenger = 2,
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
                // TODO: Set player vehicle
                // TODO: Confirm teleport before mounting
            }

            // TODO: Update passenger's vehicle reference
            // TODO: Update rider rotation lock
            // TODO: Update mount offset
        }

        // TODO: Handle passengers that were removed
        // This requires tracking previous passengers which needs entity state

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
    use bedrockrs_proto::v786::enums::ActorLinkType;
    use bedrockrs_proto::v786::packets::SetActorLinkPacket;
    use bedrockrs_proto::v786::types::{ActorLink, ActorUniqueID};
    use bedrockrs_proto::v786::GamePackets;

    // Convert our link type to Bedrock's
    let bedrock_link_type = match link_type {
        EntityLinkType::Remove => ActorLinkType::None,
        EntityLinkType::Rider => ActorLinkType::Riding,
        EntityLinkType::Passenger => ActorLinkType::Passenger,
    };

    let link_packet = SetActorLinkPacket {
        link: ActorLink {
            actor_unique_id_a: ActorUniqueID(vehicle_geyser_id),
            actor_unique_id_b: ActorUniqueID(passenger_geyser_id),
            link_type: bedrock_link_type,
            immediate: false,
            passenger_initiated: false,
            vehicle_angular_velocity: 0.0,
        },
    };

    session.queue_upstream_packet(GamePackets::SetActorLink(link_packet));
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
