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
    use bedrock_protocol_rs::packet::{InputMode, PlayerAuthInputData as D, PlayerAuthInputPacket};
    use bytes::Bytes;
    use geyserite_protocol_java::data::EntityType;
    use geyserite_protocol_java::packets::clientbound::{
        ClientboundRemoveEntitiesPacket, ClientboundTeleportEntityPacket,
    };
    use geyserite_protocol_java::packets::serverbound::{
        PlayerState, ServerboundClientTickEndPacket, ServerboundMovePlayerRotPacket,
        ServerboundMoveVehiclePacket, ServerboundPaddleBoatPacket, ServerboundPlayerCommandPacket,
        ServerboundPlayerInputPacket,
    };

    use super::*;
    use crate::entity::player::PLAYER_OFFSET;
    use crate::entity::vehicle::{ClientVehicle, VehicleAttribute, VehicleTrait};
    use crate::entity::EntityFlag;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{
        encoded, place, spawn, standing, standing_player, tick,
    };
    use crate::translator::protocol::java::remove_entities::JavaRemoveEntitiesTranslator;
    use crate::translator::protocol::java::teleport_entity::JavaTeleportEntityTranslator;

    const PLAYER: i32 = 1;
    const VEHICLE: i32 = 7;
    const TICK_END: i32 = ServerboundClientTickEndPacket::PACKET_ID;
    const MOVE_VEHICLE: i32 = ServerboundMoveVehiclePacket::PACKET_ID;
    const ROTATION: i32 = ServerboundMovePlayerRotPacket::PACKET_ID;

    async fn session_with(vehicle: EntityType) -> (GeyserSession, Arc<dyn Entity>) {
        let session = standing_player().await;
        session.player_entity().base().set_entity_id(PLAYER);
        let vehicle = spawn(&session, VEHICLE, vehicle, (8.5, 64.0, 8.5));
        (session, vehicle)
    }

    fn set_passengers(session: &GeyserSession, passenger_ids: &[i32]) {
        let passenger_ids = passenger_ids.to_vec();
        let packet = ClientboundSetPassengersPacket { entity_id: VEHICLE, passenger_ids };
        JavaSetPassengersTranslator.translate(session, packet);
    }

    fn sent(session: &GeyserSession) -> Vec<(i32, Bytes)> {
        std::mem::take(&mut *session.sent_java_packets.lock())
    }

    /// What a client sends that moves the vehicle itself
    fn riding(session: &GeyserSession, vehicle: &dyn Entity, inputs: &[D]) -> PlayerAuthInputPacket {
        let mut packet = standing(session, inputs);
        packet.input_data.insert(D::InClientPredictedInVehicle);
        let position = vehicle.bedrock_position();
        packet.position = (position.x, position.y, position.z);
        packet
    }

    fn seat(passenger: &dyn Entity) -> (f32, f32, f32) {
        match passenger.base().build_entity_data().entries[&entity_data_id::SEAT_OFFSET] {
            EntityDataValue::Vector3f(x, y, z) => (x, y, z),
            ref value => panic!("{value:?}"),
        }
    }

    #[tokio::test]
    async fn the_client_steers_a_horse_itself() {
        let (session, horse) = session_with(EntityType::Horse).await;
        set_passengers(&session, &[PLAYER]);

        let mut packet = riding(&session, horse.as_ref(), &[]);
        packet.position.0 += 0.3;
        packet.rotation.1 = 45.0;
        packet.vehicle_rotation = (0.0, 40.0);
        let sent = tick(&session, packet);
        let ids: Vec<_> = sent.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, [MOVE_VEHICLE, ROTATION, TICK_END]);
        let expected = encoded(|buf| {
            ServerboundMoveVehiclePacket::new(8.8_f32.into(), 64.0, 8.5, 40.0, 8.8, true).encode(buf);
        });
        assert_eq!(sent[0].1, expected);
        assert_eq!(horse.position(), Vec3f::new(8.8, 64.0, 8.5));
        assert!((session.player_entity().position().x - 8.8).abs() < 1e-5);
    }

    #[tokio::test]
    async fn a_horse_jumps_with_the_time_the_key_was_held() {
        let (session, horse) = session_with(EntityType::Horse).await;
        set_passengers(&session, &[PLAYER]);
        let holds = [D::Jumping, D::JumpDown];
        for _ in 0..6 {
            tick(&session, riding(&session, horse.as_ref(), &holds));
        }
        let sent = tick(&session, riding(&session, horse.as_ref(), &[]));
        let jump = encoded(|buf| {
            ServerboundPlayerCommandPacket::with_data(PLAYER, PlayerState::StartHorseJump, 50)
                .encode(buf);
        });
        assert!(sent.contains(&(ServerboundPlayerCommandPacket::PACKET_ID, jump)), "{sent:?}");
    }

    #[tokio::test]
    async fn boats_are_turned_and_paddled() {
        let (session, boat) = session_with(EntityType::OakBoat).await;
        assert_eq!(boat.yaw(), 90.0, "the model is turned on Bedrock");
        set_passengers(&session, &[PLAYER]);

        let mut packet = riding(&session, boat.as_ref(), &[D::PaddleLeft]);
        packet.vehicle_rotation = (0.0, 100.0);
        let moves = tick(&session, packet);
        let expected = encoded(|buf| {
            ServerboundMoveVehiclePacket::new(8.5, 64.0, 8.5, 10.0, 8.5, true).encode(buf);
        });
        assert!(moves.contains(&(MOVE_VEHICLE, expected)), "{moves:?}");

        session.tick();
        let paddles = encoded(|buf| ServerboundPaddleBoatPacket::new(false, true).encode(buf));
        assert_eq!(sent(&session), [(ServerboundPaddleBoatPacket::PACKET_ID, paddles)]);
    }

    #[tokio::test]
    async fn touch_players_have_a_button_for_each_paddle() {
        use bedrock_protocol_rs::packet::InputInteractionModel;

        let (session, boat) = session_with(EntityType::OakBoat).await;
        set_passengers(&session, &[PLAYER]);
        let mut packet = riding(&session, boat.as_ref(), &[D::PaddleLeft, D::PaddleRight]);
        packet.input_data.remove(&D::InClientPredictedInVehicle);
        packet.input_mode = InputMode::Touch;
        packet.input_interaction_model = InputInteractionModel::Classic;
        tick(&session, packet);
        let input = session.with_mounted_vehicle(|vehicle| vehicle.input).unwrap();
        assert_eq!(input, (0.0, 1.0));
    }

    #[tokio::test]
    async fn only_the_player_in_front_steers_a_boat() {
        let (session, boat) = session_with(EntityType::OakBoat).await;
        let cow = spawn(&session, 8, EntityType::Cow, (8.5, 64.0, 8.5));
        let player = session.player_entity();

        set_passengers(&session, &[8, PLAYER]);
        assert!(seat(player).0 < 0.0 && seat(cow.as_ref()).0 > 0.0);
        let packet = riding(&session, boat.as_ref(), &[]);
        assert!(tick(&session, packet).iter().all(|(id, _)| *id != MOVE_VEHICLE));

        set_passengers(&session, &[PLAYER, 8]);
        assert!(seat(player).0 > 0.0);
        let packet = riding(&session, boat.as_ref(), &[]);
        assert!(tick(&session, packet).iter().any(|(id, _)| *id == MOVE_VEHICLE));
    }

    #[tokio::test]
    async fn passengers_of_a_boat_can_not_look_behind_them() {
        let (session, _) = session_with(EntityType::OakBoat).await;
        let lock = || {
            session.player_entity().base().build_entity_data().entries
                [&entity_data_id::SEAT_LOCK_RIDER_ROTATION]
                .clone()
        };
        set_passengers(&session, &[PLAYER]);
        assert_eq!(lock(), EntityDataValue::Byte(1));
        assert!(session.player_entity().base().get_flag(EntityFlag::Riding));
        set_passengers(&session, &[]);
        assert_eq!(lock(), EntityDataValue::Byte(0));
        assert!(!session.player_entity().base().get_flag(EntityFlag::Riding));
        assert!(!session.player_entity().is_in_vehicle());
    }

    #[tokio::test]
    async fn a_pig_goes_where_the_player_looks() {
        let (session, pig) = session_with(EntityType::Pig).await;
        pig.base().set_flag(EntityFlag::Saddled, true);
        let id = |name| session.item_mappings().get_by_identifier(name).unwrap().java_id;
        let stick = crate::inventory::GeyserItemStack::new(id("minecraft:carrot_on_a_stick"), 1);
        session.player_inventory().write().set_item(36, stick);
        // Known before the player sits on it
        let speed = VehicleTrait::Attribute(VehicleAttribute::MovementSpeed, 0.25);
        session.change_vehicle_trait(pig.as_ref(), speed);
        set_passengers(&session, &[PLAYER]);
        let known = session.with_mounted_vehicle(|vehicle| vehicle.component().move_speed);
        assert_eq!(known, Some(0.25));

        for _ in 0..10 {
            session.tick();
        }
        let position = pig.position();
        assert!(position.z > 8.6, "{position:?}");
        assert!((position.x - 8.5).abs() < 1e-3 && (position.y - 64.0).abs() < 1e-3, "{position:?}");
        let moves = sent(&session);
        assert_eq!(moves.len(), 10);
        assert!(moves.iter().all(|(id, _)| *id == MOVE_VEHICLE));

        // Until there is a wall
        for (x, y) in [(7, 64), (8, 64), (9, 64), (7, 65), (8, 65), (9, 65)] {
            place(&session, (x, y, 11), "minecraft:stone");
        }
        for _ in 0..60 {
            session.tick();
        }
        assert!((pig.position().z - 10.55).abs() < 0.01, "{:?}", pig.position());
    }

    #[tokio::test]
    async fn a_removed_vehicle_throws_the_player_off() {
        let (session, _) = session_with(EntityType::Horse).await;
        set_passengers(&session, &[PLAYER]);
        let removed = ClientboundRemoveEntitiesPacket { entity_ids: vec![VEHICLE] };
        JavaRemoveEntitiesTranslator.translate(&session, removed);
        assert!(!session.player_entity().is_in_vehicle());
        assert_eq!(session.mounted_vehicle_kind(), None);

        // The server tells the new position of the player with the id of the vehicle
        JavaTeleportEntityTranslator.translate(
            &session,
            ClientboundTeleportEntityPacket {
                id: VEHICLE,
                x: 3.5,
                y: 64.0,
                z: 4.5,
                delta_x: 0.0,
                delta_y: 0.0,
                delta_z: 0.0,
                y_rot: 0.0,
                x_rot: 0.0,
                relatives: 0,
                on_ground: true,
            },
        );
        assert_eq!(session.player_entity().position(), Vec3f::new(3.5, 64.0, 4.5));
    }

    #[tokio::test]
    async fn the_player_sits_as_high_as_on_java() {
        let (session, horse) = session_with(EntityType::Horse).await;
        set_passengers(&session, &[PLAYER]);
        let height = horse.base().bounding_box_height() * 0.75 - 0.35 + PLAYER_OFFSET;
        assert_eq!(seat(session.player_entity()), (0.0, height, 0.0));
    }

    #[tokio::test]
    async fn sneaking_is_the_way_to_get_off() {
        let (session, horse) = session_with(EntityType::Horse).await;
        set_passengers(&session, &[PLAYER]);
        session.set_should_send_sneak(true);
        let sent = tick(&session, riding(&session, horse.as_ref(), &[]));
        let sneak = encoded(|buf| {
            ServerboundPlayerInputPacket::new(false, false, false, false, false, true, false)
                .encode(buf);
        });
        assert_eq!(sent[0], (ServerboundPlayerInputPacket::PACKET_ID, sneak));
    }
}
