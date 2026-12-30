//! Java set passengers translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetPassengersTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetPassengersTranslator.java
//!
//! This translator handles entity passenger updates - when entities mount or dismount
//! other entities (horses, boats, minecarts, etc.).

use bedrock_protocol_rs::packet::{EntityLinkData, EntityLinkType, SetEntityLinkPacket};
use bedrock_protocol_rs::types::entity_data_id;

use std::collections::HashSet;
use std::sync::Arc;

use crate::entity::class::{stop_riding, Cx};
use crate::entity::vehicle::VehicleKind;
use crate::entity::{riding, Entity, EntityApiView, JavaEntityType as T, Vec3f};
use crate::geyser::Geyser;
use crate::session::{EntityRef, GeyserSession, SessionConnection};
use crate::translator::PacketTranslator;
use geyserite_api::{EventBus, ServerDismountEntityEvent, ServerMountEntityEvent};

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundSetPassengersPacket;

/// No real vehicle has that many
const MAX_PASSENGERS: usize = 1024;

/// Translator for Java set passengers packets
pub struct JavaSetPassengersTranslator;

impl PacketTranslator<ClientboundSetPassengersPacket> for JavaSetPassengersTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetPassengersPacket) {
        let Some(vehicle) = session.get_entity_by_java_id(packet.entity_id) else { return };
        let vehicle_entity = vehicle.as_entity();
        let vehicle_id = vehicle.geyser_id();
        let player = session.player_entity();
        let old_passengers = vehicle.base().passengers();
        let mut new_passengers: Vec<u64> = Vec::new();

        // Nobody sits on a vehicle twice. Each one costs some packets, so a server must not be able to repeat them.
        let mut seen = HashSet::new();
        let passenger_ids: Vec<i32> =
            packet.passenger_ids.into_iter().filter(|id| seen.insert(*id)).take(MAX_PASSENGERS).collect();
        let count = passenger_ids.len();
        for (i, passenger_id) in passenger_ids.into_iter().enumerate() {
            // Can be out of the range of the client. The server sends this again when it comes back.
            let Some(passenger) = session.get_entity_by_java_id(passenger_id) else { continue };
            let cx = passenger.cx(session);
            cx.class().set_vehicle(cx, Some(vehicle_id));
            if passenger.is_session_player() {
                mount(session, vehicle_entity);
            }

            // The first one steers
            let link = if i == 0 { EntityLinkType::Rider } else { EntityLinkType::Passenger };
            send_entity_link(session, vehicle_id, passenger.geyser_id(), link);
            if let Some(origin) = session.origin() {
                origin.sits_as(passenger.geyser_id(), link);
            }
            new_passengers.push(passenger.geyser_id());

            riding::sit_down(session, passenger.as_entity(), vehicle_entity, i, count);
            passenger.base().set_motion(Vec3f::zero());

            if let Some(shared) = session.get_arc() {
                let connection = Box::new(SessionConnection::new(shared));
                let mut event =
                    ServerMountEntityEvent::new(connection, view(session, &vehicle), view(session, &passenger));
                Geyser::instance().event_bus().fire(&mut event);
            }
        }

        let stay: HashSet<u64> = new_passengers.iter().copied().collect();
        for id in old_passengers.into_iter().filter(|id| !stay.contains(id)) {
            let passenger = if id == player.geyser_id() {
                EntityRef::SessionPlayer(player)
            } else {
                let cached = session.entity_cache().read().get_entity_by_geyser_id(id);
                let Some(cached) = cached else {
                    // Java's vehicles still know who is gone, and tell the client
                    send_entity_link(session, vehicle_id, id, EntityLinkType::Remove);
                    continue;
                };
                EntityRef::Cached(cached)
            };
            send_entity_link(session, vehicle_id, id, EntityLinkType::Remove);
            stop_riding(passenger.cx(session), vehicle_entity);
            if passenger.is_session_player() {
                dismount(session, vehicle_entity);
            }
            riding::stand_up(session, passenger.as_entity());

            if let Some(shared) = session.get_arc() {
                let connection = Box::new(SessionConnection::new(shared));
                let mut event =
                    ServerDismountEntityEvent::new(connection, view(session, &vehicle), view(session, &passenger));
                Geyser::instance().event_bus().fire(&mut event);
            }
        }

        vehicle.base().set_passengers(new_passengers);
        let cx = vehicle.cx(session);
        cx.class().passengers_changed(cx);
        if matches!(cx.java_type(), T::Horse | T::SkeletonHorse | T::Donkey | T::Mule | T::Ravager) {
            cx.put_float(entity_data_id::SEAT_ROTATION_OFFSET_DEGREES, 181.0);
            cx.update_bedrock_metadata();
        }
    }
}

fn mount(session: &GeyserSession, vehicle: &dyn Entity) {
    let player = session.player_entity();
    // An open teleport would throw the player out right away
    session.confirm_teleport(player.position());
    let kind = VehicleKind::from_java_type(vehicle.java_entity_type());
    if let Some(kind) = kind.filter(|_| session.mounted_vehicle_id() != Some(vehicle.geyser_id())) {
        session.mount_client_vehicle(kind, vehicle);
    }
}

fn dismount(session: &GeyserSession, vehicle: &dyn Entity) {
    let player = session.player_entity();
    session.dismount_client_vehicle(vehicle);
    player.set_removed_player_vehicle_id(None);
    session.cancel_dismount_check();
    session.set_steering_left(false);
    session.set_steering_right(false);
}

/// The passengers of a vehicle that is about to disappear are not on it anymore
///
/// Ported from: `Entity.despawnEntity`
pub fn remove_passengers(session: &GeyserSession, vehicle: &dyn Entity) {
    let player = session.player_entity();
    for id in vehicle.base().passengers() {
        if id == player.geyser_id() {
            stop_riding(Cx::new(session, player), vehicle);
            session.dismount_client_vehicle(vehicle);
            // The server puts the player somewhere else with this id
            player.set_removed_player_vehicle_id(Some(vehicle.entity_id()));
            riding::fall_off(session, player);
            continue;
        }
        let passenger = session.entity_cache().read().get_entity_by_geyser_id(id);
        if let Some(passenger) = passenger {
            stop_riding(Cx::new(session, passenger.as_ref()), vehicle);
            riding::fall_off(session, passenger.as_ref());
        }
    }
}

fn view(session: &GeyserSession, entity: &EntityRef) -> Arc<EntityApiView> {
    Arc::new(EntityApiView::new(session, entity))
}

/// Send an entity link packet to the Bedrock client
pub fn send_entity_link(
    session: &GeyserSession,
    vehicle_geyser_id: u64,
    passenger_geyser_id: u64,
    link_type: EntityLinkType,
) {
    let entity_link = EntityLinkData::new(vehicle_geyser_id as i64, passenger_geyser_id as i64, link_type);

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
        PlayerState, ServerboundClientTickEndPacket, ServerboundMovePlayerRotPacket, ServerboundMoveVehiclePacket,
        ServerboundPaddleBoatPacket, ServerboundPlayerCommandPacket, ServerboundPlayerInputPacket,
    };

    use bedrock_protocol_rs::types::EntityDataValue;

    use super::*;
    use crate::entity::player::PLAYER_OFFSET;
    use crate::entity::vehicle::VehicleAttribute;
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

    async fn session_with(vehicle: EntityType) -> (Arc<GeyserSession>, Arc<dyn Entity>) {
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
        packet.vehicle_rotation = (15.0, 40.0);
        let sent = tick(&session, packet);
        let ids: Vec<_> = sent.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, [MOVE_VEHICLE, ROTATION, TICK_END]);
        let expected = encoded(|buf| {
            ServerboundMoveVehiclePacket::new(8.8_f32.into(), 64.0, 8.5, 40.0, 15.0, true).encode(buf);
        });
        assert_eq!(sent[0].1, expected);
        assert_eq!(horse.position(), Vec3f::new(8.8, 64.0, 8.5));
        assert!((session.player_entity().position().x - 8.8).abs() < 1e-5);
    }

    #[tokio::test]
    async fn the_server_does_not_hear_about_a_horse_that_rides_something() {
        let (session, horse) = session_with(EntityType::Horse).await;
        set_passengers(&session, &[PLAYER]);
        let minecart = spawn(&session, 8, EntityType::Minecart, (8.5, 64.0, 8.5));
        horse.base().set_vehicle(Some(minecart.geyser_id()));
        let mut packet = riding(&session, horse.as_ref(), &[]);
        packet.position.0 += 0.3;
        let sent = tick(&session, packet);
        assert!(!sent.iter().any(|(id, _)| *id == MOVE_VEHICLE), "{sent:?}");
        assert_eq!(horse.position(), Vec3f::new(8.5, 64.0, 8.5));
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
            ServerboundPlayerCommandPacket::with_data(PLAYER, PlayerState::StartHorseJump, 50).encode(buf);
        });
        assert!(sent.contains(&(ServerboundPlayerCommandPacket::PACKET_ID, jump)), "{sent:?}");
    }

    #[tokio::test]
    async fn boats_are_turned_and_paddled() {
        let (session, boat) = session_with(EntityType::OakBoat).await;
        assert_eq!(boat.base().yaw(), 90.0, "the model is turned on Bedrock");
        set_passengers(&session, &[PLAYER]);

        let mut packet = riding(&session, boat.as_ref(), &[D::PaddleLeft]);
        packet.vehicle_rotation = (5.0, 100.0);
        let moves = tick(&session, packet);
        let expected = encoded(|buf| {
            ServerboundMoveVehiclePacket::new(8.5, 64.0, 8.5, 10.0, 5.0, true).encode(buf);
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
    async fn a_passenger_who_is_gone_gets_off_as_well() {
        let (session, boat) = session_with(EntityType::OakBoat).await;
        let pig = spawn(&session, 100, EntityType::Pig, (8.5, 64.0, 8.5)).geyser_id();
        set_passengers(&session, &[100]);
        session.entity_cache().read().remove_entity_by_java_id(100);
        session.take_sent::<SetEntityLinkPacket>();

        set_passengers(&session, &[]);
        let link = session.take_sent::<SetEntityLinkPacket>().pop().unwrap().entity_link;
        assert_eq!((link.from as u64, link.to as u64, link.link_type), (boat.geyser_id(), pig, EntityLinkType::Remove));
        assert!(boat.base().passengers().is_empty());
        set_passengers(&session, &[]);
        assert!(session.take_sent::<SetEntityLinkPacket>().is_empty());
    }

    #[tokio::test]
    async fn a_passenger_sits_down_once_however_often_the_server_says_it() {
        let (session, boat) = session_with(EntityType::OakBoat).await;
        let pigs: Vec<_> = (0..MAX_PASSENGERS as i32 + 2)
            .map(|i| spawn(&session, 100 + i, EntityType::Pig, (8.5, 64.0, 8.5)))
            .collect();
        let ids = |pigs: &[Arc<dyn Entity>]| pigs.iter().map(|it| it.geyser_id()).collect::<Vec<_>>();
        let links = || {
            let packets = session.take_sent::<SetEntityLinkPacket>();
            packets.iter().map(|it| (it.entity_link.to as u64, it.entity_link.link_type)).collect::<Vec<_>>()
        };
        links();

        set_passengers(&session, &[101, 100, 101, 101, 100]);
        assert_eq!(boat.base().passengers(), [pigs[1].geyser_id(), pigs[0].geyser_id()]);
        assert_eq!(
            links(),
            [(pigs[1].geyser_id(), EntityLinkType::Rider), (pigs[0].geyser_id(), EntityLinkType::Passenger)]
        );
        set_passengers(&session, &[100, 100]);
        assert_eq!(boat.base().passengers(), [pigs[0].geyser_id()]);
        assert_eq!(
            links(),
            [(pigs[0].geyser_id(), EntityLinkType::Rider), (pigs[1].geyser_id(), EntityLinkType::Remove)]
        );

        let all: Vec<i32> = pigs.iter().map(|it| it.entity_id()).collect();
        set_passengers(&session, &all);
        assert_eq!(boat.base().passengers(), ids(&pigs[..MAX_PASSENGERS]));
        assert_eq!(links().len(), MAX_PASSENGERS);
    }

    #[tokio::test]
    async fn passengers_of_a_boat_can_not_look_behind_them() {
        let (session, _) = session_with(EntityType::OakBoat).await;
        let lock = || {
            session.player_entity().base().build_entity_data().entries[&entity_data_id::SEAT_LOCK_RIDER_ROTATION]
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
        session.change_vehicle(pig.as_ref(), |it| it.set_attribute(VehicleAttribute::MovementSpeed, 0.25));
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

    /// Java forgets the vehicle of a player whom any vehicle loses, and so who moves it
    #[tokio::test]
    async fn a_boat_stays_where_the_player_left_it() {
        for next in [&[PLAYER][..], &[]] {
            let (session, _) = session_with(EntityType::OakBoat).await;
            let minecart = spawn(&session, 8, EntityType::Minecart, (8.5, 64.0, 8.5));
            let on_minecart = |passengers: &[i32]| {
                let packet = ClientboundSetPassengersPacket { entity_id: 8, passenger_ids: passengers.to_vec() };
                JavaSetPassengersTranslator.translate(&session, packet);
            };
            on_minecart(&[PLAYER]);
            set_passengers(&session, &[PLAYER]);
            assert_eq!(session.mounted_vehicle_kind(), Some(VehicleKind::Boat));
            on_minecart(next);
            assert_eq!(session.mounted_vehicle_kind(), None);
            let vehicle = next.first().map(|_| minecart.geyser_id());
            assert_eq!(session.player_entity().vehicle(), vehicle);
            sent(&session);
            session.tick();
            assert!(sent(&session).iter().all(|(id, _)| *id != MOVE_VEHICLE));
        }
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
            ServerboundPlayerInputPacket::new(false, false, false, false, false, true, false).encode(buf);
        });
        assert_eq!(sent[0], (ServerboundPlayerInputPacket::PACKET_ID, sneak));
    }
}
