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

    player.set_interact_rotation(packet.interact_rotation);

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
    new.x.is_finite()
        && new.y.is_finite()
        && new.z.is_finite()
        && old.distance_squared(new) <= MAX_MOVEMENT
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
