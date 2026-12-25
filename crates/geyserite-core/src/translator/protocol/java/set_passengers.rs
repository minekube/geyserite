//! Java set passengers translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetPassengersTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetPassengersTranslator.java
//!
//! This translator handles entity passenger updates - when entities mount or dismount
//! other entities (horses, boats, minecarts, etc.).

use bedrock_protocol_rs::packet::{EntityLinkData, EntityLinkType, SetEntityLinkPacket};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};

use std::sync::Arc;

use crate::entity::{riding, Entity, EntityApiView, JavaEntityType as T, Vec3f};
use crate::entity::vehicle::VehicleKind;
use crate::session::{EntityRef, GeyserSession};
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
        let vehicle_entity = vehicle.as_entity();
        let vehicle_id = vehicle.geyser_id();
        let player = session.player_entity();
        let old_passengers = vehicle.base().passengers();
        let mut new_passengers: Vec<u64> = Vec::new();

        for (i, &passenger_id) in packet.passenger_ids.iter().enumerate() {
            // Can be out of the range of the client. The server sends this again when it comes back.
            let Some(passenger) = session.get_entity_by_java_id(passenger_id) else { continue };
            if passenger.is_session_player() {
                mount(session, vehicle_entity);
            }

            // The first one steers
            let link = if i == 0 { EntityLinkType::Rider } else { EntityLinkType::Passenger };
            send_entity_link(session, vehicle_id, passenger.geyser_id(), link);
            new_passengers.push(passenger.geyser_id());

            passenger.base().set_vehicle(Some(vehicle_id));
            let count = packet.passenger_ids.len();
            riding::sit_down(session, passenger.as_entity(), vehicle_entity, i, count);
            passenger.base().set_motion(Vec3f::zero());

            if let (Some(vehicle), Some(passenger)) = views(&vehicle, &passenger) {
                let mut event = ServerMountEntityEvent::new(vehicle, passenger);
                crate::geyser::Geyser::instance().event_bus().fire(&mut event);
            }
        }

        for id in old_passengers.into_iter().filter(|id| !new_passengers.contains(id)) {
            let passenger = if id == player.geyser_id() {
                EntityRef::SessionPlayer(player)
            } else {
                let cached = session.entity_cache().read().get_entity_by_geyser_id(id);
                let Some(cached) = cached else { continue };
                EntityRef::Cached(cached)
            };
            send_entity_link(session, vehicle_id, id, EntityLinkType::Remove);
            passenger.base().set_vehicle(None);
            if passenger.is_session_player() {
                dismount(session, vehicle_entity);
            }
            riding::stand_up(session, passenger.as_entity());

            if let (Some(vehicle), Some(passenger)) = views(&vehicle, &passenger) {
                let mut event = ServerDismountEntityEvent::new(vehicle, passenger);
                crate::geyser::Geyser::instance().event_bus().fire(&mut event);
            }
        }

        vehicle.base().set_passengers(new_passengers);
        if let EntityRef::Cached(entity) = &vehicle {
            // Entities hide their name while someone rides them
            crate::entity::refresh_nametag_after_passengers_change(session, entity.as_ref());
            if matches!(
                vehicle.java_entity_type(),
                Some(T::Horse | T::SkeletonHorse | T::Donkey | T::Mule | T::Ravager)
            ) {
                entity.base().set_entity_data(
                    entity_data_id::SEAT_ROTATION_OFFSET_DEGREES,
                    EntityDataValue::Float(181.0),
                );
            }
            crate::entity::send_dirty_entity_data(session, entity.as_ref());
        }
    }
}

fn mount(session: &GeyserSession, vehicle: &dyn Entity) {
    let player = session.player_entity();
    player.change_vehicle(session, Some(vehicle));
    session.entity_cache().read().set_player_vehicle(Some(vehicle.geyser_id()));
    // An open teleport would throw the player out right away
    session.confirm_teleport(player.position());
    let kind = vehicle.java_entity_type().and_then(VehicleKind::from_java_type);
    if let Some(kind) = kind.filter(|_| session.mounted_vehicle_id() != Some(vehicle.geyser_id())) {
        session.mount_client_vehicle(kind, vehicle);
    }
}

fn dismount(session: &GeyserSession, vehicle: &dyn Entity) {
    let player = session.player_entity();
    leave_vehicle(session, vehicle);
    player.set_removed_player_vehicle_id(None);
    session.cancel_dismount_check();
    session.set_steering_left(false);
    session.set_steering_right(false);
}

fn leave_vehicle(session: &GeyserSession, vehicle: &dyn Entity) {
    session.player_entity().change_vehicle(session, None);
    session.entity_cache().read().set_player_vehicle(None);
    session.dismount_client_vehicle(vehicle);
}

/// The passengers of a vehicle that is about to disappear are not on it anymore
///
/// Ported from: `Entity.despawnEntity`
pub fn remove_passengers(session: &GeyserSession, vehicle: &dyn Entity) {
    let player = session.player_entity();
    for id in vehicle.base().passengers() {
        if id == player.geyser_id() {
            player.base().set_vehicle(None);
            leave_vehicle(session, vehicle);
            // The server puts the player somewhere else with this id
            player.set_removed_player_vehicle_id(Some(vehicle.entity_id()));
            riding::stand_up(session, player);
            continue;
        }
        let passenger = session.entity_cache().read().get_entity_by_geyser_id(id);
        if let Some(passenger) = passenger {
            passenger.base().set_vehicle(None);
            riding::stand_up(session, passenger.as_ref());
        }
    }
}

type View = Option<Arc<EntityApiView>>;

fn views(vehicle: &EntityRef, passenger: &EntityRef) -> (View, View) {
    let view = |entity| EntityApiView::from_entity_ref(entity).map(Arc::new);
    (view(vehicle), view(passenger))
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
