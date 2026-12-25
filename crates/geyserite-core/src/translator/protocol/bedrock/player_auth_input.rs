//! What a player does in a tick. The client sends it even if they do nothing.
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/input/BedrockPlayerAuthInputTranslator.java

use bedrock_protocol_rs::packet::{
    AnimatePacket, InputMode, ItemUseTransaction, PlayerAuthInputData, PlayerAuthInputPacket,
};
use geyserite_protocol_java::packets::serverbound::PlayerState;

use super::move_player::move_player;
use crate::entity::spectate::EntitySpectateHelper;
use crate::entity::vehicle::VehicleKind;
use crate::entity::{Entity, EntityFlag, Vec3f};
use crate::inventory::InventoryHolderRef;
use crate::level::physics::{BoundingBox, CollisionManager};
use crate::session::cache::input_cache::has_classic_touch_controls;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::cooldown_utils;

const PROTOCOL_26_10: i32 = 944;

pub struct BedrockPlayerAuthInputTranslator;

impl PacketTranslator<PlayerAuthInputPacket> for BedrockPlayerAuthInputTranslator {
    fn translate(&self, session: &GeyserSession, packet: PlayerAuthInputPacket) {
        let has = |input| packet.input_data.contains(&input);
        session.set_client_ticks(packet.tick);
        session.set_in_client_predicted_vehicle(
            has(PlayerAuthInputData::InClientPredictedInVehicle)
                && session.player_entity().is_in_vehicle()
                && session.protocol_version() >= PROTOCOL_26_10,
        );

        let was_jumping = session.input_cache().was_jumping();
        session.input_cache().process_inputs(session, &packet);

        // Only sneaking counts while the player watches an entity, it ends that
        if EntitySpectateHelper::is_spectating(session) {
            end_tick(session);
            return;
        }
        session.block_break_handler().handle_player_auth_input_packet(session, &packet);

        let sprint = apply_actions(session, &packet);
        update_pose(session);

        // Java clients send it in this order
        steer_vehicle(session, &packet, was_jumping);
        if let Some(sprint) = sprint {
            session.send_player_command(sprint);
        }
        move_player(session, &packet);
        end_tick(session);

        if session.mounted_vehicle_kind() == Some(VehicleKind::Boat)
            && session.in_client_predicted_vehicle()
        {
            let forward = has(PlayerAuthInputData::Up);
            // Bedrock has them the other way around
            session.set_steering_left(forward || has(PlayerAuthInputData::PaddleRight));
            session.set_steering_right(forward || has(PlayerAuthInputData::PaddleLeft));
        }
    }
}

/// Anticheats expect it right after the movement
fn end_tick(session: &GeyserSession) {
    if session.is_spawned() {
        session.send_client_tick_end();
    }
}

/// Goes through what the player did, in the order of the inputs. Start and stop of the same action
/// can come together, then only the last one counts.
///
/// Returns whether they started or stopped to sprint, which has to be sent later.
fn apply_actions(session: &GeyserSession, packet: &PlayerAuthInputPacket) -> Option<PlayerState> {
    use PlayerAuthInputData as D;
    let player = session.player_entity();
    let base = player.base();
    let has = |input| packet.input_data.contains(&input);
    let mut sprint = None;

    for input in D::all_variants().iter().filter(|input| has(**input)) {
        match input {
            D::PerformItemInteraction => {
                if let Some(transaction) = &packet.item_use_transaction {
                    use_item(session, transaction);
                }
            }
            D::PerformItemStackRequest => {
                if let Some(request) = &packet.item_stack_request {
                    session.translate_requests(
                        &InventoryHolderRef::Player,
                        std::slice::from_ref(request),
                    );
                }
            }
            D::StartSwimming => base.set_flag(EntityFlag::Swimming, true),
            D::StopSwimming => base.set_flag(EntityFlag::Swimming, false),
            D::StartCrawling => base.set_flag(EntityFlag::Crawling, true),
            D::StopCrawling => base.set_flag(EntityFlag::Crawling, false),
            D::StartSprinting if !has(D::StopSprinting) && !session.sprinting() => {
                session.set_sprinting(true);
                sprint = Some(PlayerState::StartSprinting);
            }
            D::StopSprinting if session.sprinting() => {
                session.set_sprinting(false);
                sprint = Some(PlayerState::StopSprinting);
            }
            D::StartFlying => start_flying(session),
            D::StopFlying => session.change_flying(false),
            D::StartGliding if !has(D::StopGliding) => start_gliding(session),
            D::StopGliding => {
                // Java players can't stop in the air. Always sent, Bedrock gets confused if it
                // believes something else.
                let glides = base.get_flag(EntityFlag::Gliding) && player.can_start_gliding(session);
                base.force_flag_update();
                base.set_flag(EntityFlag::Gliding, glides);
            }
            D::StartSpinAttack => base.set_flag(EntityFlag::DamageNearbyMobs, true),
            D::StopSpinAttack => base.set_flag(EntityFlag::DamageNearbyMobs, false),
            D::MissedSwing => swing_into_air(session, packet.input_mode),
            _ => {}
        }
    }
    sprint
}

fn use_item(session: &GeyserSession, transaction: &ItemUseTransaction) {
    const DESTROY: u32 = 2;
    if transaction.action_type == DESTROY {
        session.set_last_block_placed_item_id(None);
        session.set_last_block_place_position(None);
    } else {
        tracing::error!(action = transaction.action_type, "Unhandled item use transaction type");
    }
}

fn start_flying(session: &GeyserSession) {
    if !session.can_fly() {
        session.set_flying(false);
        session.send_adventure_settings();
        return;
    }
    // Java players can't fly in water, but Bedrock players can while they swim
    let swims = session.player_entity().base().get_flag(EntityFlag::Swimming)
        && CollisionManager::is_player_in_water(session);
    if session.is_spectator() || swims {
        session.send_adventure_settings();
    } else {
        session.change_flying(true);
    }
}

fn start_gliding(session: &GeyserSession) {
    let player = session.player_entity();
    let base = player.base();
    if player.can_start_gliding(session) {
        // Java players can't do both
        if session.flying() {
            session.change_flying(false);
        }
        base.set_flag(EntityFlag::Gliding, true);
        session.send_player_command(PlayerState::StartElytraFlying);
    } else {
        base.force_flag_update();
        base.set_flag(EntityFlag::Gliding, false);
        if session.flying() {
            session.send_adventure_settings();
        }
    }
}

fn swing_into_air(session: &GeyserSession, input_mode: InputMode) {
    session.set_last_air_hit_tick();
    if session.is_spectator() {
        session.send_spectator_entity_action(None);
    } else if !matches!(session.arm_animation_ticks(), 0 | 1) {
        // Otherwise the animate packet already sent it
        session.send_arm_swing();
        session.activate_arm_animation_ticking();
    }
    // Touch clients wait for it to swing their arm
    if input_mode == InputMode::Touch {
        session.send_packet(&AnimatePacket::swing_arm(session.player_entity().geyser_id()));
    }
    // Java players see the cooldown even if they hit nothing
    cooldown_utils::set_cooldown_hit_time(session);
}

/// Java calculates the pose at the end of the tick. It's not [`SessionPlayerEntity::set_pose`], as
/// that would change the flags the pose comes from.
///
/// [`SessionPlayerEntity::set_pose`]: crate::entity::SessionPlayerEntity::set_pose
fn update_pose(session: &GeyserSession) {
    let player = session.player_entity();
    let pose = player.desired_pose(session);
    if pose != session.pose() {
        session.set_pose(pose);
        player.set_dimensions_from_pose(session, pose);
        player.update_bedrock_metadata(session);
    }
}

/// Ported from: `BedrockPlayerAuthInputTranslator.processVehicleInput`
fn steer_vehicle(session: &GeyserSession, packet: &PlayerAuthInputPacket, was_jumping: bool) {
    let has = |input| packet.input_data.contains(&input);
    let player = session.player_entity();
    let Some(vehicle) = player.vehicle_entity(session) else { return };
    let Some(java_type) = vehicle.java_entity_type() else { return };
    let kind = VehicleKind::from_java_type(java_type);

    if let Some(kind) = kind {
        // The classic touch controls have a button for each paddle, both together go forward
        let input = if kind == VehicleKind::Boat && has_classic_touch_controls(packet) {
            match (has(PlayerAuthInputData::PaddleLeft), has(PlayerAuthInputData::PaddleRight)) {
                (true, true) => (0.0, 1.0),
                (true, false) => (-1.0, 0.0),
                (false, true) => (1.0, 0.0),
                (false, false) => (0.0, 0.0),
            }
        } else {
            packet.motion
        };
        session.set_vehicle_input(input);
    }

    let can_jump = java_type.is_horse_like() || java_type.is_nautilus();
    if can_jump && !vehicle.base().get_flag(EntityFlag::HasDashCooldown) {
        let holds_jump = has(PlayerAuthInputData::Jumping);
        if let Some(strength) = session.input_cache().charge_vehicle_jump(was_jumping, holds_jump) {
            session.jump_with_vehicle(strength);
        }
    } else {
        session.input_cache().reset_vehicle_jump();
    }

    let client_moves_vehicle = session.in_client_predicted_vehicle()
        && match kind {
            Some(VehicleKind::Horse | VehicleKind::Camel) => true,
            // Only the one in front steers
            Some(VehicleKind::Boat) => {
                vehicle.base().passengers().len() == 1 || player.is_riding_in_front()
            }
            _ => false,
        };
    if client_moves_vehicle {
        move_vehicle(session, vehicle.as_ref(), packet);
    }
}

fn move_vehicle(session: &GeyserSession, vehicle: &dyn Entity, packet: &PlayerAuthInputPacket) {
    let base = vehicle.base();
    let position = base.position();
    let width = base.bounding_box_width() as f64;
    let height = base.bounding_box_height() as f64;
    let bounding_box = BoundingBox::new(
        position.x as f64,
        position.y as f64 + height / 2.0,
        position.z as f64,
        width,
        height,
        width,
    );

    // The collision the client sends is not right in vehicles
    let player = session.player_entity();
    let velocity = player.last_tick_end_velocity();
    let movement = (velocity.x as f64, velocity.y as f64, velocity.z as f64);
    let corrected = CollisionManager::correct_movement_for_collisions(
        session, movement, &bounding_box, true, false,
    );
    base.set_on_ground(corrected.1 != movement.1 && velocity.y < 0.0);

    // The model of a boat is turned on Bedrock
    let is_boat = vehicle.java_entity_type().and_then(VehicleKind::from_java_type)
        == Some(VehicleKind::Boat);
    let java_yaw = |yaw: f32| if is_boat { yaw - 90.0 } else { yaw };

    let new_position = Vec3f::from(packet.position).down(vehicle.bedrock_offset());
    if session.world_border().is_passing_into_boundaries(player.position(), new_position) {
        vehicle.move_absolute(
            position,
            java_yaw(base.yaw()),
            base.pitch(),
            base.head_yaw(),
            base.is_on_ground(),
            true,
            session,
        );
        player.move_absolute(
            session,
            player.position(),
            player.base().yaw(),
            player.base().pitch(),
            player.base().head_yaw(),
            player.base().is_on_ground(),
            false,
        );
        return;
    }

    base.set_position(new_position);
    session.sync_client_vehicle_position(vehicle.geyser_id(), new_position);
    let (_, vehicle_yaw) = packet.vehicle_rotation;
    session.send_vehicle_move(
        new_position.x as f64,
        new_position.y as f64,
        new_position.z as f64,
        java_yaw(vehicle_yaw),
        // Java Geyser really sends the position here, and servers ignore the pitch
        new_position.x,
        base.is_on_ground(),
    );
}
