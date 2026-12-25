//! What a player does in a tick. The client sends it even if they do nothing.
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/input/BedrockPlayerAuthInputTranslator.java

use bedrock_protocol_rs::packet::{
    AnimatePacket, InputMode, ItemUseTransaction, PlayerAuthInputData, PlayerAuthInputPacket,
};
use geyserite_protocol_java::packets::serverbound::PlayerState;

use super::move_player::move_player;
use crate::entity::class::living::{AbstractHorseEntity, AbstractNautilusEntity};
use crate::entity::class::vehicle::BoatEntity;
use crate::entity::class::{Cx, Rotation};
use crate::entity::spectate::EntitySpectateHelper;
use crate::entity::vehicle::VehicleKind;
use crate::entity::{Entity, EntityFlag, Vec3f};
use crate::inventory::InventoryHolderRef;
use crate::level::physics::{BoundingBox, CollisionManager};
use crate::session::cache::input_cache::has_classic_touch_controls;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::cooldown_utils;

pub struct BedrockPlayerAuthInputTranslator;

impl PacketTranslator<PlayerAuthInputPacket> for BedrockPlayerAuthInputTranslator {
    fn translate(&self, session: &GeyserSession, packet: PlayerAuthInputPacket) {
        let has = |input| packet.input_data.contains(&input);
        session.set_client_ticks(packet.tick);
        session.camera_view().on_player_auth_input();
        session.set_in_client_predicted_vehicle(
            has(PlayerAuthInputData::InClientPredictedInVehicle)
                && session.player_entity().is_in_vehicle(),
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

    for input in &packet.input_data {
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
    if transaction.item_use.action_type == DESTROY {
        session.set_last_block_placed_item_id(None);
        session.set_last_block_place_position(None);
    } else {
        tracing::error!(action = transaction.item_use.action_type, "Unhandled item use transaction type");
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
    let kind = VehicleKind::from_java_type(vehicle.java_entity_type());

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

    let class = vehicle.class();
    let can_jump = class.is::<AbstractHorseEntity>() || class.is::<AbstractNautilusEntity>();
    if can_jump && !vehicle.base().get_flag(EntityFlag::HasDashCooldown) {
        let holds_jump = has(PlayerAuthInputData::Jumping);
        if let Some(strength) = session.input_cache().charge_vehicle_jump(was_jumping, holds_jump) {
            session.jump_with_vehicle(strength);
        }
    } else {
        session.input_cache().reset_vehicle_jump();
    }

    // The Java server doesn't accept moves of a vehicle that rides something itself
    let client_moves_vehicle = session.in_client_predicted_vehicle()
        && vehicle.base().vehicle().is_none()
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
    let is_boat = vehicle.class().is::<BoatEntity>();
    let java_yaw = |yaw: f32| if is_boat { yaw - 90.0 } else { yaw };

    let new_position = Vec3f::from(packet.position).down(vehicle.bedrock_offset());
    if session.world_border().is_passing_into_boundaries(player.position(), new_position) {
        let cx = Cx::new(session, vehicle);
        let rotation = Rotation { yaw: java_yaw(base.yaw()), pitch: base.pitch(), head_yaw: base.head_yaw() };
        cx.class().move_absolute(cx, position, rotation, base.is_on_ground(), true);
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
    session.sync_client_vehicle_position(vehicle.geyser_id(), new_position.to_f64());
    let (vehicle_pitch, vehicle_yaw) = packet.vehicle_rotation;
    session.send_vehicle_move(
        new_position.x as f64,
        new_position.y as f64,
        new_position.z as f64,
        java_yaw(vehicle_yaw),
        vehicle_pitch,
        base.is_on_ground(),
    );
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;

    use bytes::{Bytes, BytesMut};
    use geyserite_protocol_java::data::{DataComponentType, DataComponentValue, Effect, EntityType};
    use geyserite_protocol_java::packets::clientbound::{ClientboundAddEntityPacket, ObjectData};
    use geyserite_protocol_java::packets::serverbound::{
        ServerboundClientTickEndPacket,
        ServerboundMovePlayerPosPacket, ServerboundMovePlayerPosRotPacket,
        ServerboundMovePlayerRotPacket, ServerboundMovePlayerStatusOnlyPacket,
        ServerboundPlayerAbilitiesPacket, ServerboundPlayerCommandPacket,
        ServerboundPlayerInputPacket, ServerboundPunchPacket,
    };

    use super::PlayerAuthInputData as D;
    use super::*;
    use crate::entity::player::PLAYER_OFFSET;
    use crate::entity::Pose;
    use crate::level::block::java_block::JavaBlock;
    use crate::registry::populator::DataComponentRegistryPopulator;
    use crate::session::cache::teleport_cache::{TeleportCache, TeleportType};
    use crate::translator::protocol::java::add_entity::JavaAddEntityTranslator;

    const INPUT: i32 = ServerboundPlayerInputPacket::PACKET_ID;
    const ABILITIES: i32 = ServerboundPlayerAbilitiesPacket::PACKET_ID;
    const COMMAND: i32 = ServerboundPlayerCommandPacket::PACKET_ID;
    const POSITION: i32 = ServerboundMovePlayerPosPacket::PACKET_ID;
    const POSITION_ROTATION: i32 = ServerboundMovePlayerPosRotPacket::PACKET_ID;
    const ROTATION: i32 = ServerboundMovePlayerRotPacket::PACKET_ID;
    const STATUS: i32 = ServerboundMovePlayerStatusOnlyPacket::PACKET_ID;
    const SWING: i32 = ServerboundPunchPacket::PACKET_ID;
    const TICK_END: i32 = ServerboundClientTickEndPacket::PACKET_ID;

    /// A player who stands on a floor of stone, at 8.5 64 8.5
    pub(crate) async fn standing_player() -> Arc<GeyserSession> {
        crate::registry::Registries::load();
        let session = GeyserSession::shared_for_test().await;
        session.set_logged_in(true);
        session.set_spawned(true);
        session.chunk_cache().write().add_empty_chunk(0, 0);
        for (x, z) in (0..16).flat_map(|x| (0..16).map(move |z| (x, z))) {
            place(&session, (x, 63, z), "minecraft:stone");
        }
        session.player_entity().set_position(&session, Vec3f::new(8.5, 64.0, 8.5));
        session.player_entity().base().set_on_ground(true);
        session.player_entity().set_last_tick_end_velocity(Vec3f::new(0.0, -0.0784, 0.0));
        session
    }

    pub(crate) fn place(session: &GeyserSession, (x, y, z): (i32, i32, i32), block: &str) {
        let block = JavaBlock::by_identifier(block).unwrap();
        let state = block.states().next().unwrap().java_id();
        session.chunk_cache().write().update_block(x, y, z, state);
    }

    pub(crate) fn spawn(
        session: &GeyserSession,
        id: i32,
        entity_type: EntityType,
        (x, y, z): (f64, f64, f64),
    ) -> Arc<dyn Entity> {
        JavaAddEntityTranslator.translate(
            session,
            ClientboundAddEntityPacket {
                entity_id: id,
                uuid: uuid::Uuid::from_u128(id as u128),
                entity_type: entity_type as i32,
                x,
                y,
                z,
                velocity_x: 0.0,
                velocity_y: 0.0,
                velocity_z: 0.0,
                pitch: 0.0,
                yaw: 0.0,
                head_yaw: 0.0,
                data: ObjectData::None,
            },
        );
        session.entity_cache().read().get_entity_by_java_id(id).unwrap()
    }

    /// Most entities move over some ticks to where the server says.
    pub(crate) fn finish_movement(session: &GeyserSession, entity: &dyn Entity) {
        let cx = Cx::new(session, entity);
        for _ in 0..10 {
            cx.class().tick(cx);
        }
    }

    /// What the client sends while the player stands still, with some more inputs
    pub(crate) fn standing(session: &GeyserSession, inputs: &[D]) -> PlayerAuthInputPacket {
        let player = session.player_entity();
        let position = player.bedrock_position(session);
        PlayerAuthInputPacket {
            position: (position.x, position.y, position.z),
            rotation: (player.base().pitch(), player.base().yaw(), player.base().head_yaw()),
            delta: (0.0, -0.0784, 0.0),
            input_mode: InputMode::Mouse,
            input_data: inputs.iter().copied().chain([D::VerticalCollision]).collect(),
            ..Default::default()
        }
    }

    /// Plays a tick and returns the packets the Java server got
    pub(crate) fn tick(session: &GeyserSession, packet: PlayerAuthInputPacket) -> Vec<(i32, Bytes)> {
        BedrockPlayerAuthInputTranslator.translate(session, packet);
        std::mem::take(&mut *session.sent_java_packets.lock())
    }

    fn ids(session: &GeyserSession, packet: PlayerAuthInputPacket) -> Vec<i32> {
        tick(session, packet).into_iter().map(|(id, _)| id).collect()
    }

    fn press(session: &GeyserSession, inputs: &[D]) -> Vec<i32> {
        ids(session, standing(session, inputs))
    }

    pub(crate) fn encoded(encode: impl FnOnce(&mut BytesMut)) -> Bytes {
        let mut buf = BytesMut::new();
        encode(&mut buf);
        buf.freeze()
    }

    fn command(session: &GeyserSession, state: PlayerState) -> (i32, Bytes) {
        let id = session.player_entity().base().entity_id();
        (COMMAND, encoded(|buf| ServerboundPlayerCommandPacket::new(id, state).encode(buf)))
    }

    #[tokio::test]
    async fn every_tick_ends_exactly_once() {
        let session = standing_player().await;
        assert_eq!(press(&session, &[]), [TICK_END]);
        assert_eq!(press(&session, &[]), [TICK_END]);

        session.set_spawned(false);
        assert_eq!(press(&session, &[]), [0; 0], "the game did not start yet");
    }

    #[tokio::test]
    async fn the_position_is_repeated_once_a_second() {
        let session = standing_player().await;
        for _ in 0..2 {
            for _ in 0..19 {
                assert_eq!(press(&session, &[]), [TICK_END]);
            }
            assert_eq!(press(&session, &[]), [POSITION, TICK_END]);
        }
    }

    #[tokio::test]
    async fn java_gets_the_packets_of_a_tick_in_its_order() {
        let session = standing_player().await;
        session.set_can_fly(true);
        let mut packet = standing(&session, &[D::Up, D::SprintDown, D::StartSprinting, D::StartFlying]);
        packet.position.0 += 0.2;
        packet.rotation.1 = 30.0;
        assert_eq!(ids(&session, packet), [INPUT, ABILITIES, COMMAND, POSITION_ROTATION, TICK_END]);
    }

    #[tokio::test]
    async fn walking_sends_the_feet_of_the_player() {
        let session = standing_player().await;
        let mut packet = standing(&session, &[]);
        packet.position.0 = 8.7;
        let sent = tick(&session, packet);
        let expected = encoded(|buf| {
            ServerboundMovePlayerPosPacket::new(8.7, 64.0, 8.5, true, false).encode(buf);
        });
        assert_eq!(sent[0], (POSITION, expected));
        assert_eq!(session.player_entity().position(), Vec3f::new(8.7, 64.0, 8.5));
    }

    #[tokio::test]
    async fn turning_does_not_wrap_the_yaw() {
        let session = standing_player().await;
        for (bedrock, java) in [(170.0, 170.0), (-170.0, 190.0), (0.0, 360.0)] {
            let mut packet = standing(&session, &[]);
            packet.rotation = (5.0, bedrock, bedrock);
            let expected = encoded(|buf| {
                ServerboundMovePlayerRotPacket::new(java, 5.0, true, false).encode(buf);
            });
            assert_eq!(tick(&session, packet)[0], (ROTATION, expected), "{bedrock}");
        }
    }

    #[tokio::test]
    async fn a_wall_or_the_end_of_the_ground_is_a_packet_of_its_own() {
        let session = standing_player().await;
        assert_eq!(press(&session, &[D::HorizontalCollision]), [STATUS, TICK_END]);
        assert_eq!(press(&session, &[D::HorizontalCollision]), [TICK_END]);
        let mut packet = standing(&session, &[D::HorizontalCollision]);
        packet.input_data.remove(&D::VerticalCollision);
        assert_eq!(ids(&session, packet), [STATUS, TICK_END]);
        assert!(!session.player_entity().base().is_on_ground());
    }

    #[tokio::test]
    async fn a_jump_leaves_the_ground_at_once() {
        let session = standing_player().await;
        assert!(session.player_entity().base().is_on_ground());
        let mut packet = standing(&session, &[D::StartJumping, D::Jumping]);
        packet.position.1 += 0.42;
        packet.delta.1 = 0.33;
        let expected = encoded(|buf| {
            ServerboundMovePlayerPosPacket::new(8.5, 64.42, 8.5, false, false).encode(buf);
        });
        assert_eq!(tick(&session, packet)[0], (POSITION, expected));
    }

    #[tokio::test]
    async fn impossible_movements_are_taken_back() {
        let session = standing_player().await;
        for x in [f32::NAN, f32::INFINITY, 100.0] {
            let mut packet = standing(&session, &[]);
            packet.position.0 = x;
            assert_eq!(ids(&session, packet), [TICK_END], "{x}");
            assert_eq!(session.player_entity().position().x, 8.5);
        }
    }

    #[tokio::test]
    async fn sprinting_starts_and_stops() {
        let session = standing_player().await;
        let sent = tick(&session, standing(&session, &[D::StartSprinting]));
        assert_eq!(sent[0], command(&session, PlayerState::StartSprinting));
        assert_eq!(press(&session, &[D::StartSprinting]), [TICK_END], "already sprinting");
        // The client can send both in the same tick
        let sent = tick(&session, standing(&session, &[D::StartSprinting, D::StopSprinting]));
        assert_eq!(sent[0], command(&session, PlayerState::StopSprinting));
        assert_eq!(press(&session, &[D::StopSprinting]), [TICK_END], "already stopped");
    }

    #[tokio::test]
    async fn sneaking_is_a_key_and_makes_the_player_smaller() {
        let session = standing_player().await;
        assert_eq!(press(&session, &[D::StartSneaking]), [INPUT, TICK_END]);
        assert!(session.sneaking());
        assert_eq!(session.pose(), Pose::Sneaking);
        assert_eq!(session.collision_manager().player_bounding_box().size_y(), 1.5);
        assert_eq!(press(&session, &[]), [TICK_END]);
        assert_eq!(press(&session, &[D::StopSneaking]), [INPUT, TICK_END]);
        assert_eq!(session.pose(), Pose::Standing);
    }

    #[tokio::test]
    async fn swimmers_and_crawlers_are_flat() {
        let session = standing_player().await;
        for (start, stop) in [
            (D::StartSwimming, D::StopSwimming),
            (D::StartCrawling, D::StopCrawling),
        ] {
            press(&session, &[start]);
            assert_eq!(session.pose(), Pose::Swimming);
            let height = session.collision_manager().player_bounding_box().size_y();
            assert!((height - 0.6).abs() < 1e-6, "{height}");
            press(&session, &[stop]);
            assert_eq!(session.pose(), Pose::Standing);
        }
    }

    #[tokio::test]
    async fn only_players_who_may_fly_do() {
        let session = standing_player().await;
        assert_eq!(press(&session, &[D::StartFlying]), [TICK_END]);
        assert!(!session.flying());

        session.set_can_fly(true);
        assert_eq!(press(&session, &[D::StartFlying]), [ABILITIES, TICK_END]);
        assert!(session.flying());
        assert_eq!(press(&session, &[D::StopFlying]), [ABILITIES, TICK_END]);
        assert!(!session.flying());
    }

    fn wear_elytra(session: &GeyserSession) {
        DataComponentRegistryPopulator::populate();
        let elytra = session.item_mappings().get_by_identifier("minecraft:elytra").unwrap().java_id;
        let item = crate::inventory::GeyserItemStack::new(elytra, 1);
        session.player_inventory().write().set_item(6, item);
    }

    #[tokio::test]
    async fn an_elytra_only_opens_in_the_air() {
        let session = standing_player().await;
        let glides = || session.player_entity().base().get_flag(EntityFlag::Gliding);
        press(&session, &[D::StartGliding]);
        assert!(!glides(), "no elytra");

        wear_elytra(&session);
        press(&session, &[D::StartGliding]);
        assert!(!glides(), "on the ground");

        session.player_entity().base().set_on_ground(false);
        let sent = tick(&session, standing(&session, &[D::StartGliding]));
        assert_eq!(sent[0], command(&session, PlayerState::StartElytraFlying));
        assert!(glides());
        assert_eq!(session.pose(), Pose::FallFlying);

        // The client can't end it in the air, only the server can
        session.player_entity().base().set_on_ground(false);
        assert!(!press(&session, &[D::StopGliding]).contains(&COMMAND));
        assert!(glides());

        session.player_entity().base().set_on_ground(true);
        press(&session, &[D::StopGliding]);
        assert!(!glides(), "landed");
    }

    /// Bedrock sees an elytra in every glider for the chest. Elsewhere they only help an elytra that
    /// can't glide itself.
    #[tokio::test]
    async fn every_glider_on_the_chest_glides() {
        use geyserite_protocol_java::data::{DataComponentType, DataComponentValue, DataComponents};
        const HELMET: usize = 5;
        const CHEST: usize = 6;
        let session = standing_player().await;
        let item = |name: &str, glides: bool, damage: i32| {
            let id = session.item_mappings().get_by_identifier(name).unwrap().java_id;
            let mut item = crate::inventory::GeyserItemStack::new(id, 1);
            let mut components = DataComponents::new();
            components.put(DataComponentType::Damage, DataComponentValue::Int(damage));
            if glides {
                components.put(DataComponentType::Glider, DataComponentValue::Unit);
            } else {
                components.mark_removed(DataComponentType::Glider);
            }
            *item.components_mut() = components;
            item
        };
        let glides = |helmet, chest| {
            session.player_inventory().write().set_item(HELMET, helmet);
            session.player_inventory().write().set_item(CHEST, chest);
            session.player_entity().base().set_on_ground(false);
            session.player_entity().can_start_gliding(&session)
        };
        let (helmet, chestplate, elytra) =
            ("minecraft:diamond_helmet", "minecraft:diamond_chestplate", "minecraft:elytra");
        for (helmet_glides, chest, chest_glides, damage, expected) in [
            (false, elytra, true, 0, true),
            (false, elytra, true, 431, false),
            (false, elytra, false, 0, false),
            (true, elytra, false, 0, true),
            (false, chestplate, true, 0, true),
            (false, chestplate, false, 0, false),
            (true, chestplate, false, 0, false),
        ] {
            assert_eq!(
                glides(item(helmet, helmet_glides, 0), item(chest, chest_glides, damage)),
                expected,
                "{chest} {chest_glides} {damage} {helmet_glides}"
            );
        }

        let mut unbreakable = item(elytra, true, 431);
        unbreakable.components_mut().put(DataComponentType::Unbreakable, DataComponentValue::Unit);
        assert!(glides(item(helmet, false, 0), unbreakable));

        // Commands can put a helmet there
        assert!(!glides(item(helmet, false, 0), item(helmet, true, 0)));
    }

    #[tokio::test]
    async fn a_chestplate_only_glides_with_the_component() {
        let session = standing_player().await;
        DataComponentRegistryPopulator::populate();
        let chestplate = session.item_mappings().get_by_identifier("minecraft:diamond_chestplate").unwrap().java_id;
        let mut item = crate::inventory::GeyserItemStack::new(chestplate, 1);
        for (has_glider, glides) in [(false, false), (true, true)] {
            if has_glider {
                item.components_mut().put(DataComponentType::Glider, DataComponentValue::Unit);
            }
            session.player_inventory().write().set_item(6, item.clone());
            session.player_entity().base().set_on_ground(false);
            let sent = tick(&session, standing(&session, &[D::StartGliding]));
            assert_eq!(sent.contains(&command(&session, PlayerState::StartElytraFlying)), glides);
            assert_eq!(session.player_entity().base().get_flag(EntityFlag::Gliding), glides);
        }
    }

    #[tokio::test]
    async fn levitating_players_do_not_glide() {
        let session = standing_player().await;
        wear_elytra(&session);
        session.player_entity().base().set_on_ground(false);
        session.effect_cache().write().set_effect(Effect::Levitation, 0);
        press(&session, &[D::StartGliding]);
        assert!(!session.player_entity().base().get_flag(EntityFlag::Gliding));
    }

    #[tokio::test]
    async fn a_missed_swing_reaches_java_once() {
        let session = standing_player().await;
        assert_eq!(press(&session, &[D::MissedSwing]), [SWING, TICK_END]);
        // The animate packet of the same swing already sent it
        assert_eq!(session.arm_animation_ticks(), 0);
        assert_eq!(press(&session, &[D::MissedSwing]), [TICK_END]);
    }

    #[tokio::test]
    async fn spectators_only_end_the_tick_while_they_watch() {
        let session = standing_player().await;
        session.set_game_mode(3);
        let cow = spawn(&session, 7, EntityType::Cow, (8.0, 64.0, 8.0));
        EntitySpectateHelper::start(&session, cow);
        let mut packet = standing(&session, &[D::StartSprinting]);
        packet.position.0 += 0.2;
        assert_eq!(ids(&session, packet), [TICK_END]);
        assert_eq!(session.player_entity().position().x, 8.5);
    }

    #[tokio::test]
    async fn movement_does_not_count_until_the_client_teleported() {
        let session = standing_player().await;
        let target = Vec3f::new(3.5, 64.0, 3.5);
        let old = standing(&session, &[]);
        session.set_unconfirmed_teleport(Some(TeleportCache::new(
            &session, target, Vec3f::zero(), 0.0, 0.0, 1, TeleportType::KeepVelocity,
        )));
        session.player_entity().set_position(&session, target);

        // The client is still where it was
        assert_eq!(ids(&session, old), [TICK_END]);
        assert!(session.unconfirmed_teleport().is_some());

        let arrived = standing(&session, &[D::HandleTeleport]);
        assert_eq!(arrived.position, (3.5, 64.0 + PLAYER_OFFSET, 3.5));
        assert_eq!(ids(&session, arrived), [TICK_END]);
        assert!(session.unconfirmed_teleport().is_none());

        let mut packet = standing(&session, &[]);
        packet.position.0 += 0.2;
        assert_eq!(ids(&session, packet), [POSITION, TICK_END]);
    }
}
