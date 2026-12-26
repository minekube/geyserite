//! Tells the Java server where the player goes and looks
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/input/BedrockMovePlayer.java

use bedrock_protocol_rs::packet::{PlayerAuthInputData, PlayerAuthInputPacket};
use geyserite_protocol_java::packets::serverbound::{
    ServerboundMovePlayerPosPacket, ServerboundMovePlayerPosRotPacket,
    ServerboundMovePlayerRotPacket, ServerboundMovePlayerStatusOnlyPacket,
};

use crate::entity::player::PLAYER_OFFSET;
use crate::entity::{EntityFlag, Vec3f};
use crate::level::physics::BoundingBox;
use crate::session::GeyserSession;
use crate::util::math::wrap_degrees_f32;

/// The square of the shortest movement a Java client sends
const MIN_MOVEMENT: f32 = 4e-8;
/// The square of the longest movement we believe
const MAX_MOVEMENT: f32 = 300.0;
/// How far below the world Java players only fall, while Bedrock has a floor there
const VOID_DEPTH: i32 = 5;

pub(super) fn move_player(session: &GeyserSession, packet: &PlayerAuthInputPacket) {
    if !session.is_spawned() {
        return;
    }
    let player = session.player_entity();
    let base = player.base();
    let has = |input| packet.input_data.contains(&input);
    let new_position = Vec3f::from(packet.position);
    let velocity = Vec3f::from(packet.delta);

    if session.unconfirmed_teleport().is_some() {
        session.confirm_teleport(new_position.down(PLAYER_OFFSET));
        return;
    }

    let moved = player.bedrock_position(session).distance_squared(new_position) > MIN_MOVEMENT;
    if moved {
        // The Java server should still know which book the player holds
        session.check_book_edit_for_send();
    }

    if player.bed_position().is_some() {
        // Clients still move while they get into a bed, which Fabric servers don't like
        return;
    }

    let (pitch, yaw, _) = packet.rotation;
    // Java clients don't wrap the yaw, and some anticheats check for that
    let java_yaw = player.java_yaw() + wrap_degrees_f32(yaw - player.java_yaw());
    let has_vehicle = player.is_in_vehicle();
    // This has to count every tick the player isn't in a vehicle
    let is_reminder_due = !has_vehicle && session.input_cache().should_send_position_reminder();
    let send_position = !has_vehicle && (moved || is_reminder_due);
    let turned = has_vehicle || player.java_yaw() != java_yaw || base.pitch() != pitch;
    if !yaw.is_finite() || !pitch.is_finite() {
        return;
    }

    // Both happen in this tick already, but the client only tells the velocity after it
    let mut last_velocity = player.last_tick_end_velocity();
    if base.is_on_ground() && has(PlayerAuthInputData::StartJumping) {
        last_velocity.y = last_velocity.y.max(player.jump_velocity(session));
    }
    if player.is_on_climbable_block(session) && has(PlayerAuthInputData::Jumping) {
        last_velocity.y = 0.2;
    }
    player.set_last_tick_end_velocity(last_velocity);

    player.set_colliding_vertically(has(PlayerAuthInputData::VerticalCollision));
    // Something stops the client from going down. The collision is not right in a vehicle.
    let on_ground = !has_vehicle
        && !session.no_clip()
        && player.is_colliding_vertically()
        && last_velocity.y < 0.0;

    if new_position.y - PLAYER_OFFSET < (session.bedrock_dimension_type().min_y - VOID_DEPTH) as f32 {
        // Lets the player fall through the floor. They still can land on something like a boat.
        session.set_no_clip(!lands_on_entity(session, velocity));
    }

    session.world_border().spawn_or_move_border_collision(session, new_position.down(PLAYER_OFFSET));

    // Java clients say if something blocks the player, even if they don't move because of it
    let horizontal_collision = has(PlayerAuthInputData::HorizontalCollision);
    let turn = || {
        base.set_rotation(yaw, pitch, yaw);
        player.set_java_yaw(java_yaw);
    };

    if send_position {
        let teleported = has(PlayerAuthInputData::HandleTeleport);
        let position = is_valid_move(player.bedrock_position(session), new_position)
            .then(|| {
                session
                    .collision_manager()
                    .adjust_bedrock_position(session, new_position, on_ground, teleported)
            })
            .flatten();
        if let Some(result) = position {
            let (x, y, z) = (result.corrected_x, result.corrected_y, result.corrected_z);
            if turned {
                turn();
            }
            player.set_position_from_bedrock(session, new_position);
            if turned {
                session.send_java(ServerboundMovePlayerPosRotPacket::PACKET_ID, |buf| {
                    ServerboundMovePlayerPosRotPacket::new(
                        x, y, z, java_yaw, pitch, on_ground, horizontal_collision,
                    )
                    .encode(buf);
                });
            } else {
                session.send_java(ServerboundMovePlayerPosPacket::PACKET_ID, |buf| {
                    ServerboundMovePlayerPosPacket::new(x, y, z, on_ground, horizontal_collision)
                        .encode(buf);
                });
            }
            session.input_cache().mark_position_packet_sent();
            session.skull_cache().write().update_visible_skulls(session);
        } else {
            tracing::debug!(?new_position, "Sending the client back, it can't have moved there");
            session.collision_manager().recalculate_position(session);
        }
    } else if turned {
        turn();
        session.send_java(ServerboundMovePlayerRotPacket::PACKET_ID, |buf| {
            ServerboundMovePlayerRotPacket::new(java_yaw, pitch, on_ground, horizontal_collision)
                .encode(buf);
        });
        if has_vehicle {
            // Chunks load around the player
            player.set_position_from_bedrock(session, new_position);
            session.skull_cache().write().update_visible_skulls(session);
        }
    } else if horizontal_collision != session.input_cache().last_horizontal_collision()
        || on_ground != base.is_on_ground()
    {
        session.send_java(ServerboundMovePlayerStatusOnlyPacket::PACKET_ID, |buf| {
            ServerboundMovePlayerStatusOnlyPacket::new(on_ground, horizontal_collision).encode(buf);
        });
    }

    session.input_cache().set_last_horizontal_collision(horizontal_collision);
    base.set_on_ground(on_ground);
    player.set_last_tick_end_velocity(velocity);
    base.set_motion(velocity);
    player.move_shoulder_parrots(session, false);
}

fn is_valid_move(old: Vec3f, new: Vec3f) -> bool {
    // The old position is NaN if the client said so in a vehicle, where nothing checks it. As in Java, the next
    // real one is fine then.
    let too_far = old.distance_squared(new) > MAX_MOVEMENT;
    new.x.is_finite() && new.y.is_finite() && new.z.is_finite() && !too_far
}

/// Whether there is an entity below the player they collide with. Looks a bit ahead, so that the
/// client knows it in time.
fn lands_on_entity(session: &GeyserSession, velocity: Vec3f) -> bool {
    let mut path = session.collision_manager().player_bounding_box();
    path.extend(0.0, velocity.y as f64 - 2.0, 0.0);
    session.entity_cache().read().all_entities().iter().any(|entity| {
        let base = entity.base();
        let position = base.position();
        let (width, height) = (base.bounding_box_width() as f64, base.bounding_box_height() as f64);
        base.get_flag(EntityFlag::Collidable)
            && BoundingBox::new(
                position.x as f64,
                position.y as f64 + height / 2.0,
                position.z as f64,
                width,
                height,
                width,
            )
            .intersects(&path)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{
        encoded, place, spawn, standing, standing_player, tick,
    };
    use crate::level::block::java_block::JavaBlock;
    use bytes::Bytes;
    use geyserite_protocol_java::data::{EntityType, ResourceKey};
    use std::collections::HashMap;

    /// The packets about where the player is, looks or stands
    fn moves(session: &GeyserSession, packet: PlayerAuthInputPacket) -> Vec<(i32, Bytes)> {
        let mut sent = tick(session, packet);
        sent.retain(|(id, _)| {
            [
                ServerboundMovePlayerPosPacket::PACKET_ID,
                ServerboundMovePlayerPosRotPacket::PACKET_ID,
                ServerboundMovePlayerRotPacket::PACKET_ID,
                ServerboundMovePlayerStatusOnlyPacket::PACKET_ID,
            ]
            .contains(id)
        });
        sent
    }

    #[tokio::test]
    async fn sleepers_do_not_move() {
        let session = standing_player().await;
        let player = session.player_entity();
        player.set_bed_position(&session, Some((8, 64, 8)));
        let before = player.position();
        let mut packet = standing(&session, &[]);
        packet.position.0 += 0.2;
        packet.rotation.1 += 10.0;
        assert!(moves(&session, packet).is_empty());
        assert_eq!(player.position(), before);

        player.set_bed_position(&session, None);
        let mut packet = standing(&session, &[]);
        packet.position.0 += 0.2;
        assert_eq!(moves(&session, packet).len(), 1);
    }

    #[tokio::test]
    async fn a_look_in_no_direction_is_ignored() {
        let session = standing_player().await;
        for rotation in [(f32::NAN, 0.0, 0.0), (0.0, f32::INFINITY, 0.0)] {
            let mut packet = standing(&session, &[]);
            packet.position.0 += 0.2;
            packet.rotation = rotation;
            assert!(moves(&session, packet).is_empty());
            assert_eq!(session.player_entity().position().x, 8.5);
        }
    }

    #[tokio::test]
    async fn who_was_nowhere_in_a_vehicle_can_walk_again() {
        let session = standing_player().await;
        let player = session.player_entity();
        let real = standing(&session, &[]);
        let vehicle = spawn(&session, 7, EntityType::Minecart, (8.5, 64.0, 8.5));
        player.base().set_vehicle(Some(vehicle.geyser_id()));
        let mut nowhere = real.clone();
        nowhere.position.0 = f32::NAN;
        tick(&session, nowhere);
        assert!(player.position().x.is_nan(), "Java stores it, too");

        player.base().set_vehicle(None);
        let sent = (0..20).flat_map(|_| moves(&session, real.clone()));
        let sent = sent.filter(|(id, _)| *id == ServerboundMovePlayerPosPacket::PACKET_ID);
        assert_eq!(sent.count(), 1, "the position is repeated after a second at the latest");
        assert_eq!(player.position().x, 8.5);
    }

    /// Bedrock only tells the velocity of a climb if there is a wall
    #[tokio::test]
    async fn who_climbs_does_not_stand() {
        let session = standing_player().await;
        assert!(moves(&session, standing(&session, &[PlayerAuthInputData::Jumping])).is_empty());
        place(&session, (8, 64, 8), "minecraft:ladder");
        let ladder = JavaBlock::by_identifier("minecraft:ladder").unwrap().registry_id();
        let climbable = HashMap::from([(ResourceKey::minecraft("climbable"), vec![ladder])]);
        let tags = HashMap::from([(ResourceKey::minecraft("block"), climbable)]);
        session.java_registry_cache().load_tags(tags);
        let in_the_air =
            encoded(|buf| ServerboundMovePlayerStatusOnlyPacket::new(false, false).encode(buf));
        assert_eq!(
            moves(&session, standing(&session, &[PlayerAuthInputData::Jumping])),
            [(ServerboundMovePlayerStatusOnlyPacket::PACKET_ID, in_the_air)]
        );
    }

    #[tokio::test]
    async fn below_the_world_only_entities_stop_a_fall() {
        let session = standing_player().await;
        let player = session.player_entity();
        let bottom = (session.bedrock_dimension_type().min_y - 5) as f32;
        let fall_to = |y: f32| {
            player.set_position(&session, Vec3f::new(8.5, bottom + 0.5, 8.5));
            let mut packet = standing(&session, &[]);
            packet.position.1 = y + PLAYER_OFFSET;
            moves(&session, packet);
            session.no_clip()
        };
        assert!(!fall_to(bottom + 0.1));
        assert!(fall_to(bottom - 0.1));
        spawn(&session, 5, EntityType::OakBoat, (8.5, f64::from(bottom) - 1.0, 8.5));
        assert!(!fall_to(bottom - 0.1));
    }
}
