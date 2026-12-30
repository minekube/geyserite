//! Where the Java server puts the player.
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerPositionTranslator.java

use bedrock_protocol_rs::packet::{ChunkRadiusUpdatedPacket, MoveMode, MovePlayerPacket, RespawnPacket, RespawnState};
use bedrock_protocol_rs::types::Vector3f;
use geyserite_protocol_java::packets::clientbound::{ClientboundPlayerPositionPacket, PositionElement};
use geyserite_protocol_java::packets::serverbound::ServerboundAcceptTeleportationPacket;

use crate::entity::Vec3f;
use crate::origin::Origin;
use crate::session::cache::teleport_cache::{TeleportCache, TeleportType};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::chunk::update_chunk_position;
use crate::util::math::{java_radians, x_y_rot};

pub struct JavaPlayerPositionTranslator;

impl PacketTranslator<ClientboundPlayerPositionPacket> for JavaPlayerPositionTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerPositionPacket) {
        if !session.is_logged_in() {
            return;
        }

        let player = session.player_entity();
        let old = player.position();
        // Java clients ignore it too in a vehicle
        if player.is_in_vehicle() {
            let position = (old.x as f64, old.y as f64, old.z as f64);
            accept_teleport(session, packet.id, position, player.java_yaw(), player.base().pitch());
            player.set_pending_bed_interaction(None);
            return;
        }

        let relatives = &packet.relatives;
        let from = |element, value: f32| if relatives.contains(element) { value } else { 0.0 };
        let position = (
            packet.position.x + from(PositionElement::X, old.x) as f64,
            packet.position.y + from(PositionElement::Y, old.y) as f64,
            packet.position.z + from(PositionElement::Z, old.z) as f64,
        );
        let relative = |is_relative, value: f32| if is_relative { value } else { 0.0 };
        let pitch = (packet.x_rot + relative(relatives.is_x_rot_relative(), player.base().pitch())).clamp(-90.0, 90.0);
        let yaw = packet.y_rot + relative(relatives.is_y_rot_relative(), player.base().yaw());

        let pending_bed = player.pending_bed_interaction();
        player.set_pending_bed_interaction(None);

        // The teleport is only accepted after everything else was sent, see `accept_teleport`
        let destination = Vec3f::new(position.0 as f32, position.1 as f32, position.2 as f32);
        if !session.is_spawned() {
            spawn(session, &packet, destination);
            accept_teleport(session, packet.id, position, yaw, pitch);
            return;
        }

        let (old_yaw, old_pitch) = (player.base().yaw(), player.base().pitch());
        let motion = player.base().motion();
        let mut delta = Vec3f::new(
            packet.delta_movement.x as f32 + relative(relatives.is_delta_x_relative(), motion.x),
            packet.delta_movement.y as f32 + relative(relatives.is_delta_y_relative(), motion.y),
            packet.delta_movement.z as f32 + relative(relatives.is_delta_z_relative(), motion.z),
        );
        if relatives.is_rotate_delta() {
            delta = x_y_rot(delta, java_radians(old_pitch - pitch), java_radians(old_yaw - yaw));
        }
        // The client is in the bed already, and would leave it
        let is_to_bed = pending_bed.is_some_and(|bed| bed.expected_teleport_position() == position);
        if is_to_bed && delta == Vec3f::zero() {
            accept_teleport(session, packet.id, position, yaw, pitch);
            return;
        }

        let keeps_velocity = delta.distance_squared(Vec3f::zero()) > 1.0e-8;
        let teleport_type = if keeps_velocity { TeleportType::KeepVelocity } else { TeleportType::Normal };

        // Has to be there first, the player is moved to the adjusted position of it
        session.set_unconfirmed_teleport(Some(TeleportCache::new(
            session,
            destination,
            delta,
            pitch,
            yaw,
            packet.id,
            teleport_type,
        )));
        // The head stays as it is until the client moves it
        let head_yaw = player.base().head_yaw();
        player.move_absolute(session, destination, yaw, pitch, head_yaw, false, true);

        // Bedrock ignores teleports to almost the same place, so it would never confirm it
        if old.distance_squared(destination) < 0.001 && (pitch - old_pitch).abs() < 5.0 && (yaw - old_yaw).abs() < 5.0 {
            session.set_unconfirmed_teleport(None);
        }

        // The teleport stopped the player
        if keeps_velocity {
            player.base().set_motion(delta);
            player.send_motion(session);
        }
        accept_teleport(session, packet.id, position, yaw, pitch);
    }
}

/// Tells the Java server that the player teleported, as soon as the client did.
///
/// The server compares the position with where the player was at the start of the tick. If it gets
/// the answer in the same tick, it teleports a player in a bed again, and again.
fn accept_teleport(session: &GeyserSession, id: i32, (x, y, z): (f64, f64, f64), yaw: f32, pitch: f32) {
    let mut packet = ServerboundAcceptTeleportationPacket { teleport_id: id, x, y, z, yaw, pitch };
    let offset = session.origin().map(Origin::offset);
    let reconfig_count = session.reconfig_count();
    session.send_network_latency_stack_packet(id.into(), true, move |session| {
        // A client that loads another server answers late. The ids start again there, so that
        // server would think that this is about its own teleport.
        if session.reconfig_count() == reconfig_count {
            // The offset can be another one by then
            if let (Some(before), Some(origin)) = (offset, session.origin()) {
                let by = before.then(origin.to_client());
                by.move_point(&mut packet.x, &mut packet.y, &mut packet.z);
            }
            session.send_java_packet(&packet);
        }
    });
}

/// The first teleport puts the player into the world
fn spawn(session: &GeyserSession, packet: &ClientboundPlayerPositionPacket, position: Vec3f) {
    let player = session.player_entity();
    let (yaw, pitch) = (packet.y_rot, packet.x_rot);
    player.set_position(session, position);
    player.set_rotation(yaw, pitch, yaw);

    let bedrock_position: Vector3f = player.bedrock_position(session).into();
    session.send_packet(&RespawnPacket {
        position: bedrock_position,
        state: RespawnState::ServerReady,
        runtime_entity_id: 0,
    });
    player.update_bedrock_metadata(session);
    session.send_packet(&MovePlayerPacket {
        runtime_entity_id: player.geyser_id(),
        position: bedrock_position,
        rotation: player.base().bedrock_rotation().into(),
        mode: MoveMode::Respawn,
        ..Default::default()
    });
    // The client ignores the rotation above
    player.update_own_rotation(session, yaw, pitch, yaw);
    session.set_spawned(true);
    session.send_pending_floodgate_skin();

    // The player has to leave (0, 32767, 0) before their movement counts
    session.set_unconfirmed_teleport(Some(TeleportCache::new(
        session,
        position,
        Vec3f::zero(),
        pitch,
        yaw,
        packet.id,
        TeleportType::Normal,
    )));

    let render_distance = session.server_render_distance();
    if render_distance > 32 && !session.emulate_post_1_13_logic() {
        // See `util::dimension` for an explanation
        session.send_packet(&ChunkRadiusUpdatedPacket::new(render_distance));
        session.set_last_chunk_position(None);
    }

    let floor = |value: f32| value.floor() as i32;
    update_chunk_position(session, floor(position.x), floor(position.y), floor(position.z));
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{NetworkStackLatencyPacket, VersionedPacket};
    use bedrock_protocol_rs::types::VarIntWrite;
    use bytes::Bytes;
    use geyserite_protocol_java::data::EntityType;
    use geyserite_protocol_java::packets::clientbound::{PositionFlags, Vec3d};
    use geyserite_protocol_java::packets::serverbound::ServerboundClientTickEndPacket;

    use super::*;
    use crate::entity::player::PLAYER_OFFSET;
    use crate::entity::session_player::PendingBedInteraction;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{
        encoded, spawn, standing, standing_player, tick,
    };

    const ACCEPT: i32 = ServerboundAcceptTeleportationPacket::PACKET_ID;
    const TICK_END: i32 = ServerboundClientTickEndPacket::PACKET_ID;

    fn vector(x: f64, y: f64, z: f64) -> Vec3d {
        Vec3d { x, y, z }
    }

    fn relative_to(elements: &[PositionElement]) -> PositionFlags {
        PositionFlags::new(elements.iter().fold(0, |flags, it| flags | it.bit()))
    }

    fn teleport(position: Vec3d, relatives: &[PositionElement]) -> ClientboundPlayerPositionPacket {
        ClientboundPlayerPositionPacket {
            id: 5,
            position,
            delta_movement: vector(0.0, 0.0, 0.0),
            y_rot: 90.0,
            x_rot: 10.0,
            relatives: relative_to(relatives),
        }
    }

    /// What the server gets once the client answered
    async fn answer(session: &GeyserSession) -> Vec<(i32, Bytes)> {
        session.poll_latency_ping().expect("the client was asked if it teleported")(session);
        assert!(session.poll_latency_ping().is_none());
        session.wait_for_event_loop().await;
        std::mem::take(&mut *session.sent_java_packets.lock())
    }

    async fn translate(session: &GeyserSession, packet: ClientboundPlayerPositionPacket) -> Vec<(i32, Bytes)> {
        JavaPlayerPositionTranslator.translate(session, packet);
        assert!(!session.sent_java_packets.lock().iter().any(|(id, _)| *id == ACCEPT));
        answer(session).await
    }

    fn accepted(x: f64, y: f64, z: f64, yaw: f32, pitch: f32) -> Vec<(i32, Bytes)> {
        let packet = ServerboundAcceptTeleportationPacket { teleport_id: 5, x, y, z, yaw, pitch };
        vec![(ACCEPT, encoded(|buf| packet.encode(buf)))]
    }

    #[tokio::test]
    async fn teleports_can_be_relative_to_the_player() {
        use PositionElement::{X, Y};
        let session = standing_player().await;
        session.sent_packets.lock().clear();
        let sent = translate(&session, teleport(vector(2.0, 0.0, 4.5), &[X, Y])).await;
        assert_eq!(sent, accepted(10.5, 64.0, 4.5, 90.0, 10.0));
        assert_eq!(session.player_entity().position(), Vec3f::new(10.5, 64.0, 4.5));

        let moves = session.take_sent::<MovePlayerPacket>();
        assert_eq!(moves.len(), 1);
        assert_eq!(moves[0].mode, MoveMode::Teleport);
        assert_eq!(moves[0].position, Vector3f::new(10.5, 64.0 + PLAYER_OFFSET, 4.5));
    }

    /// `Entity.moveAbsolute` without a yaw of the head keeps the one that the player has
    #[tokio::test]
    async fn a_teleport_does_not_turn_the_head() {
        let session = standing_player().await;
        session.player_entity().set_rotation(20.0, 0.0, 30.0);
        session.sent_packets.lock().clear();
        translate(&session, teleport(vector(2.0, 64.0, 4.5), &[])).await;
        let moves = session.take_sent::<MovePlayerPacket>();
        assert_eq!(moves[0].rotation, Vector3f::new(10.0, 90.0, 30.0));
    }

    #[tokio::test]
    async fn the_client_does_not_move_before_it_did_the_teleport() {
        let session = standing_player().await;
        let mut old = standing(&session, &[]);
        old.position.0 += 0.2;
        translate(&session, teleport(vector(2.5, 64.0, 2.5), &[])).await;
        assert!(session.unconfirmed_teleport().is_some());
        let sent = tick(&session, old);
        assert!(sent.iter().all(|(id, _)| *id == TICK_END), "{sent:?}");
        assert_eq!(session.player_entity().position(), Vec3f::new(2.5, 64.0, 2.5));

        let arrived = standing(&session, &[]);
        tick(&session, arrived);
        assert!(session.unconfirmed_teleport().is_none());
    }

    #[tokio::test]
    async fn a_teleport_to_the_same_place_needs_no_answer_of_the_client() {
        let session = standing_player().await;
        let mut packet = teleport(vector(8.5, 64.0, 8.5), &[]);
        (packet.y_rot, packet.x_rot) = (0.0, 0.0);
        assert_eq!(translate(&session, packet).await, accepted(8.5, 64.0, 8.5, 0.0, 0.0));
        assert!(session.unconfirmed_teleport().is_none());
    }

    #[tokio::test]
    async fn passengers_stay_in_their_vehicle() {
        let session = standing_player().await;
        let horse = spawn(&session, 7, EntityType::Horse, (8.5, 64.0, 8.5));
        session.player_entity().base().set_vehicle(Some(horse.geyser_id()));
        let sent = translate(&session, teleport(vector(2.5, 80.0, 2.5), &[])).await;
        assert_eq!(sent, accepted(8.5, 64.0, 8.5, 0.0, 0.0));
        assert_eq!(session.player_entity().position(), Vec3f::new(8.5, 64.0, 8.5));
    }

    #[tokio::test]
    async fn the_first_teleport_puts_the_player_into_the_world() {
        let session = standing_player().await;
        session.set_spawned(false);
        session.send_floodgate_skin(crate::skin::ConvertedSkin {
            value: "java".to_string(),
            signature: "signed".to_string(),
        });
        assert!(session.sent_java_packets.lock().is_empty());
        session.sent_packets.lock().clear();
        let mut sent = translate(&session, teleport(vector(-0.5, 70.0, 3.5), &[])).await;
        let skin = sent.iter().position(|(_, packet)| packet.ends_with(b"java\0signed"));
        sent.remove(skin.expect("the skin has waited for the player to spawn"));
        assert_eq!(sent, accepted(-0.5, 70.0, 3.5, 90.0, 10.0));
        assert!(session.is_spawned());

        let position = Vector3f::new(-0.5, 70.0 + PLAYER_OFFSET, 3.5);
        let respawns = session.take_sent::<RespawnPacket>();
        assert_eq!(respawns.len(), 1);
        assert_eq!((respawns[0].position, respawns[0].state), (position, RespawnState::ServerReady));
        let moves = session.take_sent::<MovePlayerPacket>();
        let modes: Vec<_> = moves.iter().map(|packet| packet.mode).collect();
        assert_eq!(modes, [MoveMode::Respawn, MoveMode::Teleport]);
        assert!(moves.iter().all(|packet| packet.position == position));
        assert_eq!(session.last_chunk_position(), Some((-1, 0)));
    }

    /// Otherwise the client could answer before it knows about the teleport
    #[tokio::test]
    async fn the_client_is_asked_after_the_teleport_was_sent() {
        let session = standing_player().await;
        session.sent_packets.lock().clear();
        let mut packet = teleport(vector(2.5, 64.0, 2.5), &[]);
        packet.delta_movement = vector(0.0, 1.0, 0.0);
        JavaPlayerPositionTranslator.translate(&session, packet);
        let mut ping_id = bytes::BytesMut::new();
        ping_id.write_unsigned_var_int(NetworkStackLatencyPacket::packet_id());
        assert!(session.sent_packets.lock().last().unwrap().starts_with(&ping_id));
        let pings = session.take_sent::<NetworkStackLatencyPacket>();
        assert_eq!(pings.len(), 1);
        assert_eq!((pings[0].timestamp, pings[0].needs_response), (5, true));
    }

    #[tokio::test]
    async fn another_server_does_not_hear_about_old_teleports() {
        let session = standing_player().await;
        JavaPlayerPositionTranslator.translate(&session, teleport(vector(2.5, 64.0, 2.5), &[]));
        session.increase_reconfig_count();
        assert_eq!(answer(&session).await, []);
        let sent = translate(&session, teleport(vector(2.5, 64.0, 2.5), &[])).await;
        assert_eq!(sent, accepted(2.5, 64.0, 2.5, 90.0, 10.0));
    }

    #[tokio::test]
    async fn the_client_does_not_hear_about_the_teleport_into_a_bed() {
        let bed = PendingBedInteraction { head_position: (3, 64, -2), y_offset: 0.6875 };
        let into_bed = || teleport(vector(3.5, 64.6875, -1.5), &[]);
        let session = standing_player().await;
        let player = session.player_entity();

        player.set_pending_bed_interaction(Some(bed));
        let sent = translate(&session, into_bed()).await;
        assert_eq!(sent, accepted(3.5, 64.6875, -1.5, 90.0, 10.0));
        assert!(session.take_sent::<MovePlayerPacket>().is_empty());
        assert_eq!(player.position(), Vec3f::new(8.5, 64.0, 8.5));
        assert_eq!(player.pending_bed_interaction(), None);

        // A second one is something else, and so is one to another place or with a motion
        let mut moving = into_bed();
        moving.delta_movement = vector(0.0, 0.1, 0.0);
        let elsewhere = teleport(vector(3.5, 64.5, -1.5), &[]);
        for (packet, pending) in [(into_bed(), None), (moving, Some(bed)), (elsewhere, Some(bed))] {
            player.set_pending_bed_interaction(pending);
            translate(&session, packet).await;
            assert_eq!(session.take_sent::<MovePlayerPacket>().len(), 1);
            assert_eq!(player.pending_bed_interaction(), None);
        }
    }
}
