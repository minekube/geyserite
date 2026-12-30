//! What the client is told when extensions, spectating and the server change the camera
//!
//! Ported from: org/geysermc/geyser/impl/camera/GeyserCameraDataTest.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/test/java/org/geysermc/geyser/impl/camera/GeyserCameraDataTest.java

use std::time::Duration;

use bedrock_protocol_rs::packet::{
    CameraEaseData, CameraInstructionPacket, CameraPresetsPacket, CameraSetInstruction, CameraSplineType,
    ClientboundControlSchemeSetPacket, ControlScheme, UpdateClientInputLocksPacket,
};
use geyserite_api::{
    BoomPreset, CameraAnimationBuilder, CameraRotationKeyFrame, EntityData, EventRegistrar, FollowCameraSet,
    FollowPreset, FreeCameraSet, FreePreset, OrbitPreset, PerspectivePreset, SessionDefineCameraPresetsEvent,
    Vector2f as ApiVector2f, Vector3f as ApiVector3f,
};
use geyserite_protocol_java::data::DataComponents;
use geyserite_protocol_java::packets::clientbound::PaintingVariantHolder;
use geyserite_protocol_java::packets::common::GameMode;
use geyserite_protocol_java::packets::ItemStackJava;

use super::presets::PresetRegistry;
use super::*;
use crate::entity::class::projectile::{FishingHookEntity, ItemEntity, WitherSkullEntity};
use crate::entity::class::{Cx, PaintingEntity, Rotation};
use crate::entity::spectate::EntitySpectateHelper;
use crate::entity::{Entity, JavaEntityType, NetworkEntity, SpawnContext, Vec3f, ENTITY_DEFINITIONS};
use crate::geyser::Geyser;
use crate::registry::java::JavaRegistries;

const POSITION: ApiVector3f = ApiVector3f::new(1.0, 70.0, 2.0);
const UP: ApiVector3f = ApiVector3f::new(0.0, 1.0, 0.0);

async fn session() -> Arc<GeyserSession> {
    crate::registry::Registries::load();
    Geyser::init(Default::default(), None);
    let session = GeyserSession::shared_for_test().await;
    session.set_sent_spawn_packet(true);
    session
}

async fn session_with(presets: impl IntoIterator<Item = CameraPreset>) -> Arc<GeyserSession> {
    let session = session().await;
    session.camera_view().set_presets(PresetRegistry::new(presets).0, []);
    session
}

fn id(path: &str) -> Identifier {
    Identifier::new("test", path).unwrap()
}

fn spawn_as(session: &GeyserSession, java_type: JavaEntityType, geyser_id: u64) -> Arc<dyn Entity> {
    spawn_with_uuid(session, java_type, geyser_id, Uuid::nil())
}

fn spawn_with_uuid(session: &GeyserSession, java_type: JavaEntityType, geyser_id: u64, uuid: Uuid) -> Arc<dyn Entity> {
    let mut context = SpawnContext::new(ENTITY_DEFINITIONS.get(java_type).unwrap(), Vec3f::zero());
    context.java_id = geyser_id as i32 + 1000;
    context.uuid = uuid;
    let entity: Arc<dyn Entity> = NetworkEntity::new(session, context);
    entity.base().set_geyser_id(geyser_id);
    entity.base().set_valid(true);
    assert!(session.entity_cache().read().cache_entity(entity.clone()));
    entity
}

fn spawn(session: &GeyserSession, geyser_id: u64) -> Arc<dyn Entity> {
    spawn_as(session, JavaEntityType::Pig, geyser_id)
}

/// Spawns an entity and finds it like an extension
fn entity(session: &GeyserSession, geyser_id: u64) -> Arc<dyn GeyserEntity> {
    spawn(session, geyser_id);
    session.by_geyser_id(geyser_id).unwrap()
}

fn free() -> FreeCameraSet {
    FreeCameraSet::new(FreePreset::free()).with_position(POSITION).unwrap().with_rotation(10.0, 90.0).unwrap()
}

fn free_looking_at(entity: &Arc<dyn GeyserEntity>) -> CameraSet {
    free().with_look_at(entity.clone()).into()
}

fn orbit() -> CameraSet {
    OrbitPreset::follow_orbit().into()
}

fn boom() -> CameraSet {
    BoomPreset::fixed_boom().into()
}

fn following(preset: impl Into<FollowPreset>, entity: &Arc<dyn GeyserEntity>) -> CameraSet {
    FollowCameraSet::new(preset).with_attached_to(entity.clone()).into()
}

fn fade(hold: f32) -> CameraFade {
    CameraFade::new([0; 3], 0.0, hold, 0.0).unwrap()
}

fn relative() -> FreePreset {
    FreePreset::new(id("relative")).unwrap().with_control_scheme(CameraControlScheme::CameraRelative)
}

fn path(points: usize, seconds: f32) -> CameraAnimationBuilder {
    let builder =
        CameraAnimation::builder(FreePreset::free(), geyserite_api::CameraSplineType::Linear, seconds).unwrap();
    (0..points).fold(builder, |builder, x| builder.point(ApiVector3f::new(x as f32, 64.0, 0.0)).unwrap())
}

fn animation(seconds: f32) -> CameraAnimation {
    path(3, seconds).rotation(CameraRotationKeyFrame::default()).unwrap().build().unwrap()
}

fn sent(session: &GeyserSession) -> Vec<CameraInstructionPacket> {
    session.take_sent()
}

fn only_sent(session: &GeyserSession) -> CameraInstructionPacket {
    let mut sent = sent(session);
    assert_eq!(sent.len(), 1, "{sent:?}");
    sent.remove(0)
}

fn sent_schemes(session: &GeyserSession) -> Vec<ControlScheme> {
    session.take_sent::<ClientboundControlSchemeSetPacket>().into_iter().map(|packet| packet.scheme).collect()
}

/// The name of the preset that a set switches to
fn preset(session: &GeyserSession, set: &CameraSetInstruction) -> String {
    let presets = &session.camera_view().presets;
    presets.by_id(set.preset_id).unwrap().identifier().to_string()
}

fn sent_preset(session: &GeyserSession) -> String {
    preset(session, &only_sent(session).set_instruction.unwrap())
}

fn target(packet: &CameraInstructionPacket) -> Option<i64> {
    packet.target_instruction.as_ref().map(|target| target.unique_entity_id)
}

fn attached(packet: &CameraInstructionPacket) -> Option<i64> {
    packet.attach_instruction.as_ref().map(|attached| attached.unique_entity_id)
}

fn sent_fov(packet: &CameraInstructionPacket) -> Option<f32> {
    packet.fov_instruction.as_ref().filter(|fov| !fov.clear).map(|fov| fov.fov)
}

/// A remove target is sent twice: in a batch of its own, since the client ignores it next to a
/// teleport, and with the change it belongs to. Returns the second one.
fn removed_target(session: &GeyserSession) -> CameraInstructionPacket {
    let mut sent = sent(session);
    assert_eq!(sent.len(), 2, "{sent:?}");
    let alone = CameraInstructionPacket { remove_target: Some(true), ..Default::default() };
    assert_eq!(sent[0], alone);
    assert_eq!(sent[1].remove_target, Some(true));
    sent.remove(1)
}

fn preset_name(session: &GeyserSession) -> Option<String> {
    session.current_preset().map(|preset| preset.identifier().to_string())
}

/// The client answers all latency packets. Returns how many there were.
fn reply_to_latency(session: &GeyserSession) -> usize {
    std::iter::from_fn(|| session.poll_latency_ping()).map(|reply| reply(session)).count()
}

fn on_input(session: &GeyserSession) {
    session.camera_view().on_player_auth_input();
}

/// Lets the time pass until a hand back clears the camera
async fn wait_for_clear() {
    tokio::time::sleep(Duration::from_millis(151)).await;
}

#[tokio::test]
async fn stopping_to_look_at_an_entity_sets_the_camera_again() {
    let session = session().await;
    session.set_camera(free_looking_at(&entity(&session, 5))).unwrap();
    sent(&session);

    session.set_camera(free().into()).unwrap();
    // The rotation of the set comes with the remove target
    assert_eq!(removed_target(&session).set_instruction.unwrap().rot, Some(Vector2f::new(10.0, 90.0)));
    assert!(session.looking_at().is_none());
    assert_eq!(session.current_set(), Some(free().into()));
}

#[tokio::test]
async fn another_entity_to_look_at_is_only_targeted() {
    let session = session().await;
    session.set_camera(free_looking_at(&entity(&session, 5))).unwrap();
    sent(&session);

    let other = entity(&session, 6);
    session.set_camera(free().with_look_at_offset(other.clone(), UP).unwrap().into()).unwrap();
    let target = only_sent(&session).target_instruction.unwrap();
    assert_eq!(target.target_center_offset, Some(Vector3f::new(0.0, 1.0, 0.0)));

    session.set_camera(free_looking_at(&other)).unwrap();
    let packet = only_sent(&session);
    assert_eq!((packet.set_instruction, packet.fov_instruction), (None, None));
    let target = packet.target_instruction.unwrap();
    assert_eq!((target.unique_entity_id, target.target_center_offset), (6, None));
    assert_eq!(session.looking_at(), Some(other));
}

#[tokio::test]
async fn another_entity_to_follow_is_only_attached() {
    let session = session().await;
    session.set_camera(following(OrbitPreset::follow_orbit(), &entity(&session, 5))).unwrap();
    assert_eq!(attached(&only_sent(&session)), Some(5));

    session.set_camera(following(OrbitPreset::follow_orbit(), &entity(&session, 6))).unwrap();
    let packet = only_sent(&session);
    assert_eq!((attached(&packet), packet.set_instruction), (Some(6), None));

    session.set_camera(orbit()).unwrap();
    let packet = only_sent(&session);
    assert!(packet.set_instruction.is_some(), "following the player again sets the camera again");
    assert_eq!(packet.detach_from_entity, Some(true));
    assert!(session.attached_entity().is_none());
}

#[tokio::test]
async fn look_at_and_attach_to_change_the_current_set() {
    let session = session().await;
    let [first, second] = [5, 6].map(|id| entity(&session, id));
    assert_eq!(session.look_at(Some(first.clone())), Err(CameraError::NotFree), "no set yet");

    session.set_camera(free().into()).unwrap();
    sent(&session);
    session.look_at(Some(first.clone())).unwrap();
    let packet = only_sent(&session);
    assert_eq!((target(&packet), packet.set_instruction), (Some(5), None));
    let not_finite = session.look_at_offset(first.clone(), ApiVector3f::new(f32::NAN, 0.0, 0.0));
    assert!(matches!(not_finite, Err(CameraError::NotFinite(_))));

    session.look_at(None).unwrap();
    assert!(removed_target(&session).set_instruction.is_some(), "not looking at it any more sets the camera again");
    assert!(session.looking_at().is_none());

    session.look_at(None).unwrap();
    assert!(sent(&session).is_empty(), "nothing changed");
    assert_eq!(session.attach_to(Some(first)), Err(CameraError::NotFollowing));

    session.set_camera(orbit()).unwrap();
    sent(&session);
    session.attach_to(Some(second.clone())).unwrap();
    let packet = only_sent(&session);
    assert_eq!((attached(&packet), packet.set_instruction), (Some(6), None));
    assert_eq!(session.attached_entity(), Some(second));
}

#[tokio::test]
async fn look_at_leaves_the_ease_out() {
    let session = session().await;
    session.set_camera(free().with_ease(CameraEaseType::Linear, 2.0).unwrap().into()).unwrap();
    sent(&session);
    session.look_at(Some(entity(&session, 5))).unwrap();
    let packet = only_sent(&session);
    assert_eq!(target(&packet), Some(5));
    assert_eq!(packet.set_instruction.unwrap().ease, None);
}

#[tokio::test]
async fn the_fade_of_the_current_set_does_not_force_a_full_set() {
    let session = session().await;
    session.set_camera(free().with_look_at(entity(&session, 5)).with_fade(fade(1.0)).into()).unwrap();
    sent(&session);

    session.set_camera(free_looking_at(&entity(&session, 6))).unwrap();
    let packet = only_sent(&session);
    assert_eq!(target(&packet), Some(6));
    assert_eq!((packet.set_instruction, packet.fade_instruction), (None, None));
}

#[tokio::test]
async fn a_set_differing_in_more_than_the_entity_is_sent_in_full() {
    let session = session().await;
    let first = entity(&session, 5);
    session.set_camera(free().into()).unwrap();
    sent(&session);

    let elsewhere = free().with_position(ApiVector3f::new(5.0, 70.0, 5.0)).unwrap();
    session.set_camera(elsewhere.with_look_at(first.clone()).into()).unwrap();
    let packet = only_sent(&session);
    assert_eq!(target(&packet), Some(5));
    assert_eq!(packet.set_instruction.unwrap().pos, Some(Vector3f::new(5.0, 70.0, 5.0)));

    session.set_camera(free().with_look_at(entity(&session, 6)).with_fade(fade(1.0)).into()).unwrap();
    let packet = only_sent(&session);
    assert!(packet.set_instruction.is_some() && packet.fade_instruction.is_some(), "a fade comes with a set");

    let same = free_looking_at(&first);
    session.set_camera(same.clone()).unwrap();
    sent(&session);
    session.set_camera(same).unwrap();
    let packet = only_sent(&session);
    assert!(packet.set_instruction.is_some(), "the same set again is sent in full");
    assert_eq!(target(&packet), Some(5));
}

#[tokio::test]
async fn an_animation_or_a_clear_ends_the_set_compared() {
    let session = session().await;
    let [first, second, third] = [5, 6, 7].map(|id| entity(&session, id));
    session.set_camera(free_looking_at(&first)).unwrap();
    let _finished = session.play_animation(&animation(5.0)).unwrap();
    assert_eq!(session.current_set(), None);
    sent(&session);

    session.set_camera(free_looking_at(&second)).unwrap();
    assert!(only_sent(&session).set_instruction.is_some(), "the animation moved the camera");

    session.clear_camera_instructions();
    assert_eq!(session.current_set(), None);
    sent(&session);
    session.set_camera(free_looking_at(&third)).unwrap();
    assert!(only_sent(&session).set_instruction.is_some(), "the clear dropped the camera");
}

#[tokio::test]
async fn an_eased_set_looks_at_its_entity_once_the_client_switched() {
    let session = session().await;
    let set = free().with_look_at(entity(&session, 5)).with_ease(CameraEaseType::Linear, 2.0).unwrap();
    session.set_camera(set.into()).unwrap();
    let packet = only_sent(&session);
    assert_eq!(target(&packet), None, "not with the eased set");
    assert_eq!(packet.set_instruction.unwrap().ease.unwrap().time, 2.0);
    reply_to_latency(&session);
    on_input(&session);
    assert_eq!(target(&only_sent(&session)), Some(5));
}

/// An earlier camera gave the target to every free preset, so it has to go first
#[tokio::test]
async fn an_eased_set_of_another_preset_first_drops_the_target_left_on_it() {
    let session = session_with([relative().into()]).await;
    let looked_at = entity(&session, 5);
    session.set_camera(free_looking_at(&looked_at)).unwrap();
    let eased = FreeCameraSet::new(relative()).with_look_at(looked_at).with_ease(CameraEaseType::Linear, 2.0);
    session.set_camera(eased.unwrap().into()).unwrap();
    sent(&session);

    reply_to_latency(&session);
    on_input(&session);
    removed_target(&session);
    reply_to_latency(&session);
    on_input(&session);
    assert_eq!(target(&only_sent(&session)), Some(5));

    // Another set comes before the client switched to this one
    session.set_camera(free_looking_at(&entity(&session, 6))).unwrap();
    let eased = free().with_look_at(entity(&session, 7)).with_ease(CameraEaseType::Linear, 2.0);
    session.set_camera(eased.unwrap().into()).unwrap();
    session.set_camera(free().into()).unwrap();
    sent(&session);
    reply_to_latency(&session);
    on_input(&session);
    assert!(sent(&session).is_empty());
}

#[tokio::test]
async fn an_eased_set_drops_the_target() {
    let session = session().await;
    session.set_camera(free_looking_at(&entity(&session, 5))).unwrap();
    sent(&session);
    session.set_camera(free().with_ease(CameraEaseType::Linear, 2.0).unwrap().into()).unwrap();
    // The target is dropped with the set
    assert_eq!(removed_target(&session).set_instruction.unwrap().ease.unwrap().time, 2.0);
}

#[tokio::test]
async fn a_camera_while_spectating_replaces_the_spectator_view_with_its_ease() {
    let session = session().await;
    session.camera_view().on_spectating_started();
    assert!(session.camera_view().is_spectator_view_active());
    let set = free()
        .with_ease(CameraEaseType::EaseInOutSine, 2.0)
        .and_then(|set| set.with_eased_fov(80.0, CameraEaseType::Spring, 1.0))
        .unwrap();
    session.set_camera(set.into()).unwrap();
    let packet = only_sent(&session);
    let fov = packet.fov_instruction.unwrap();
    assert_eq!((fov.fov, fov.ease_time, fov.ease_type), (80.0, 1.0, CameraEase::Spring));
    let set = packet.set_instruction.unwrap();
    assert_eq!(preset(&session, &set), "minecraft:free");
    assert_eq!(set.pos, Some(Vector3f::new(1.0, 70.0, 2.0)));
    assert_eq!(set.ease, Some(CameraEaseData { ease_type: CameraEase::EaseInOutSine, time: 2.0 }));
    assert!(!session.camera_view().is_spectator_view_active());

    session.set_fov(Some(70.0)).unwrap();
    assert_eq!(sent_fov(&only_sent(&session)), Some(70.0));
}

#[tokio::test(start_paused = true)]
async fn spectating_ending_after_a_camera_was_switched_to_sends_nothing() {
    let session = session().await;
    session.set_camera(orbit()).unwrap();
    session.camera_view().on_spectating_started();
    session.set_camera(free().into()).unwrap();
    sent(&session);

    session.camera_view().on_spectating_stopped();
    wait_for_clear().await;
    assert!(sent(&session).is_empty(), "the client already shows that camera");
    assert_eq!(preset_name(&session).unwrap(), "minecraft:free");
}

#[tokio::test]
async fn every_switch_while_spectating_is_sent_in_full() {
    let session = session().await;
    let [first, second] = [5, 6].map(|id| entity(&session, id));
    session.set_camera(free_looking_at(&first)).unwrap();
    session.camera_view().on_spectating_started();
    sent(&session);
    session.set_camera(free_looking_at(&second)).unwrap();
    let packet = only_sent(&session);
    assert!(packet.set_instruction.is_some(), "the client shows the spectator view, not the current set");
    assert_eq!(target(&packet), Some(6));

    let session = self::session().await;
    session.force_camera_perspective(CameraPerspective::ThirdPerson).unwrap();
    session.camera_view().on_spectating_started();
    sent(&session);
    session.force_camera_perspective(CameraPerspective::ThirdPerson).unwrap();
    assert_eq!(sent_preset(&session), "minecraft:third_person");
}

#[tokio::test]
async fn a_clear_after_a_camera_while_spectating_gives_the_spectator_view_back() {
    let session = session().await;
    session.camera_view().on_spectating_started();
    session.set_camera(free().into()).unwrap();
    sent(&session);

    session.clear_camera_instructions();
    assert!(sent(&session).is_empty(), "the spectator view takes over with its next tick");
    assert!(session.camera_view().is_spectator_view_active());

    session.camera_view().on_spectating_stopped();
    assert_eq!(sent_preset(&session), "minecraft:first_person");
}

#[tokio::test]
async fn the_camera_from_before_spectating_comes_back() {
    let session = session().await;
    session.set_camera(free().into()).unwrap();
    sent(&session);

    session.camera_view().on_spectating_started();
    assert!(sent(&session).is_empty());
    session.camera_view().on_spectating_stopped();

    let packet = only_sent(&session);
    assert_eq!(packet.fov_instruction, None, "the field of view did not change");
    let set = packet.set_instruction.unwrap();
    assert_eq!(preset(&session, &set), "minecraft:free");
    // The spectator view has a preset of its own, so the client kept the position
    assert_eq!(set.pos, None);
}

#[tokio::test]
async fn the_target_comes_back_after_spectating() {
    let session = session().await;
    session.set_camera(free_looking_at(&entity(&session, 5))).unwrap();
    sent(&session);
    session.camera_view().on_spectating_started();
    assert!(sent(&session).is_empty());
    session.camera_view().on_spectating_stopped();
    assert_eq!(target(&only_sent(&session)), Some(5));
}

#[tokio::test(start_paused = true)]
async fn without_a_camera_the_players_own_comes_back() {
    let session = session().await;
    session.camera_view().on_spectating_started();
    session.camera_view().on_spectating_stopped();
    let set = only_sent(&session).set_instruction.unwrap();
    assert_eq!(preset(&session, &set), "minecraft:first_person");
    assert_eq!(set.default_preset, Some(true));

    wait_for_clear().await;
    assert_eq!(only_sent(&session).clear, Some(true));
}

#[tokio::test(start_paused = true)]
async fn a_camera_right_after_spectating_is_not_cleared() {
    let session = session().await;
    session.camera_view().on_spectating_started();
    session.camera_view().on_spectating_stopped();
    session.set_camera(orbit()).unwrap();
    sent(&session);
    wait_for_clear().await;
    assert!(sent(&session).is_empty());
}

#[tokio::test]
async fn a_clear_while_spectating_gives_the_player_camera_back() {
    let session = session().await;
    session.set_camera(free().into()).unwrap();
    sent(&session);
    session.camera_view().on_spectating_started();
    session.clear_camera_instructions();
    assert!(sent(&session).is_empty());

    session.camera_view().on_spectating_stopped();
    assert_eq!(sent_preset(&session), "minecraft:first_person");
    assert_eq!(session.current_preset(), None);
}

#[tokio::test(start_paused = true)]
async fn a_clear_hands_the_camera_back_before_it_clears() {
    let session = session().await;
    session.set_camera(free().with_look_at(entity(&session, 5)).with_fov(80.0).unwrap().into()).unwrap();
    sent(&session);

    // A clear right after a set would leave the client on that set
    session.clear_camera_instructions();
    let packet = removed_target(&session);
    assert_eq!(packet.clear, None);
    // The clear that resets this is not sent if another camera is asked for first
    assert!(packet.fov_instruction.unwrap().clear);
    let set = packet.set_instruction.unwrap();
    assert_eq!(preset(&session, &set), "minecraft:first_person");
    assert_eq!(set.default_preset, Some(true));
    assert!(session.current_preset().is_none() && session.looking_at().is_none() && session.fov().is_none());

    wait_for_clear().await;
    assert_eq!(only_sent(&session).clear, Some(true));
}

#[tokio::test(start_paused = true)]
async fn a_camera_right_after_a_clear_is_not_cleared() {
    let session = session().await;
    session.set_camera(free().into()).unwrap();
    session.clear_camera_instructions();
    session.set_camera(orbit()).unwrap();
    sent(&session);
    wait_for_clear().await;
    assert!(sent(&session).is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_field_of_view_asked_for_after_a_clear_outlives_it() {
    let session = session().await;
    session.set_camera(free().into()).unwrap();
    session.clear_camera_instructions();
    session.set_fov(Some(70.0)).unwrap();
    sent(&session);
    wait_for_clear().await;
    let sent = sent(&session);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].clear, Some(true));
    assert_eq!(sent_fov(&sent[1]), Some(70.0));
}

#[tokio::test(start_paused = true)]
async fn a_clear_without_a_camera_is_sent_at_once() {
    let session = session().await;
    session.set_fov(Some(80.0)).unwrap();
    sent(&session);
    session.clear_camera_instructions();
    assert_eq!(only_sent(&session).clear, Some(true));
    wait_for_clear().await;
    assert!(sent(&session).is_empty());
}

#[tokio::test(start_paused = true)]
async fn an_animation_pauses_the_spectator_view() {
    let session = session().await;
    session.camera_view().on_spectating_started();
    let _finished = session.play_animation(&animation(2.0)).unwrap();
    assert!(only_sent(&session).spline_instruction.is_some());
    assert!(!session.camera_view().is_spectator_view_active());
    tokio::time::sleep(Duration::from_millis(2200)).await;
    assert!(session.camera_view().is_spectator_view_active(), "the view comes back once the animation ran out");
}

#[tokio::test]
async fn a_dimension_change_sends_a_free_camera_back_to_the_player() {
    let session = session().await;
    session.set_camera(free().into()).unwrap();
    session.set_fov(Some(80.0)).unwrap();
    sent(&session);

    session.camera_view().on_dimension_change();
    let sent = sent(&session);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].clear, Some(true));
    assert_eq!(sent_fov(&sent[1]), Some(80.0));
    assert_eq!(session.current_preset(), None);
    assert_eq!(session.fov(), Some(80.0));
}

#[tokio::test]
async fn a_dimension_change_gives_the_player_their_own_control_scheme() {
    let session = session_with([relative().into()]).await;
    session.set_camera(relative().into()).unwrap();
    assert_eq!(sent_schemes(&session), [ControlScheme::CameraRelative]);
    sent(&session);

    session.camera_view().on_dimension_change();
    assert_eq!(only_sent(&session).clear, Some(true));
    assert_eq!(sent_schemes(&session), [ControlScheme::LockedPlayerRelativeStrafe]);
}

#[tokio::test]
async fn a_dimension_change_drops_the_target() {
    let session = session().await;
    // The player is not removed with the other entities
    let player = session.by_uuid(session.player_entity().base().uuid()).unwrap();
    session.set_camera(free_looking_at(&player)).unwrap();
    assert_eq!(target(&only_sent(&session)), Some(session.player_entity().geyser_id() as i64));
    assert_eq!(session.looking_at(), Some(player));
    session.camera_view().on_dimension_change();
    assert!(session.looking_at().is_none());
    sent(&session);

    session.set_camera(free().into()).unwrap();
    let packet = only_sent(&session);
    assert_eq!((packet.target_instruction, packet.remove_target), (None, None), "the clear removed the target");
}

#[tokio::test]
async fn an_entity_removed_while_spectated_is_not_looked_at_afterwards() {
    let session = session().await;
    let entity = spawn(&session, 5);
    session.set_camera(free_looking_at(&session.by_geyser_id(5).unwrap())).unwrap();
    EntitySpectateHelper::start(&session, entity.clone());
    sent(&session);

    session.remove_entity(&entity);
    let packet = only_sent(&session);
    assert_eq!(packet.target_instruction, None);
    assert_eq!(preset(&session, &packet.set_instruction.unwrap()), "minecraft:free");
    assert!(session.looking_at().is_none());
}

#[tokio::test]
async fn a_removed_entity_is_no_longer_followed_or_looked_at() {
    let session = session().await;
    let [followed, other, looked_at] = [5, 6, 7].map(|id| spawn(&session, id));
    let find = |id| session.by_geyser_id(id).unwrap();
    session.set_camera(following(OrbitPreset::follow_orbit(), &find(5))).unwrap();
    sent(&session);

    session.remove_entity(&other);
    assert!(sent(&session).is_empty(), "the camera does not use that entity");
    session.remove_entity(&followed);
    assert_eq!(only_sent(&session).detach_from_entity, Some(true));
    assert!(session.attached_entity().is_none());

    session.set_camera(free_looking_at(&find(7))).unwrap();
    sent(&session);
    session.remove_entity(&looked_at);
    removed_target(&session);
    assert!(session.looking_at().is_none());
}

#[tokio::test]
async fn a_field_of_view_while_spectating_is_sent_at_once() {
    let session = session().await;
    session.camera_view().on_spectating_started();
    session.set_fov(Some(80.0)).unwrap();
    assert_eq!(sent_fov(&only_sent(&session)), Some(80.0));
    assert!(session.camera_view().is_spectator_view_active());

    session.camera_view().on_spectating_stopped();
    let packet = only_sent(&session);
    assert_eq!(packet.fov_instruction, None);
    assert_eq!(preset(&session, &packet.set_instruction.unwrap()), "minecraft:first_person");
}

#[tokio::test]
async fn a_dimension_change_keeps_other_cameras() {
    let session = session().await;
    session.set_camera(orbit()).unwrap();
    sent(&session);
    session.camera_view().on_dimension_change();
    assert!(sent(&session).is_empty());
    assert_eq!(preset_name(&session).unwrap(), "minecraft:follow_orbit");
}

#[tokio::test(start_paused = true)]
async fn a_server_switch_gives_the_player_their_camera_back() {
    let session = session().await;
    session.camera_view().on_server_switch();
    assert!(sent(&session).is_empty(), "nothing was changed");

    session.set_camera(free().into()).unwrap();
    session.set_fov(Some(80.0)).unwrap();
    sent(&session);
    session.camera_view().on_server_switch();
    assert_eq!(sent_preset(&session), "minecraft:first_person");
    assert!(session.current_preset().is_none() && session.fov().is_none());
    wait_for_clear().await;
    assert_eq!(only_sent(&session).clear, Some(true));
}

#[tokio::test]
async fn a_detach_waits_until_the_client_switched() {
    let session = session().await;
    session.set_camera(following(OrbitPreset::follow_orbit(), &entity(&session, 5))).unwrap();
    session.set_camera(orbit()).unwrap();
    assert!(session.latency_ping_cache_is_empty(), "the same preset again has nothing left on it");

    // An attach binds to every orbit and boom preset, so this one is freed once it is active
    session.set_camera(boom()).unwrap();
    session.set_camera(boom()).unwrap();
    sent(&session);

    on_input(&session);
    assert!(sent(&session).is_empty(), "not before the client answered");
    assert_eq!(reply_to_latency(&session), 1, "sets of the preset shown do not wait again");
    assert!(sent(&session).is_empty(), "not before the next input");
    on_input(&session);
    assert_eq!(only_sent(&session).detach_from_entity, Some(true));
    on_input(&session);
    assert!(sent(&session).is_empty());
}

#[tokio::test]
async fn a_target_left_on_another_free_preset_is_removed_once_it_is_active() {
    let session = session().await;
    session.set_camera(free_looking_at(&entity(&session, 5))).unwrap();
    session.send_camera_position(&CameraPosition::new(POSITION).with_player_position_for_audio()).unwrap();
    sent(&session);
    assert_eq!(reply_to_latency(&session), 1);
    on_input(&session);
    removed_target(&session);
}

#[tokio::test]
async fn a_delayed_detach_only_reaches_the_preset_it_was_meant_for() {
    let session = session().await;
    session.set_camera(following(OrbitPreset::follow_orbit(), &entity(&session, 5))).unwrap();
    session.set_camera(orbit()).unwrap();

    session.set_camera(boom()).unwrap();
    session.set_camera(free().into()).unwrap();
    sent(&session);
    reply_to_latency(&session);
    on_input(&session);
    assert!(sent(&session).is_empty(), "the boom preset is no longer active");

    session.set_camera(boom()).unwrap();
    session.set_camera(following(BoomPreset::fixed_boom(), &entity(&session, 6))).unwrap();
    sent(&session);
    reply_to_latency(&session);
    on_input(&session);
    assert!(sent(&session).is_empty(), "the camera follows an entity again");
}

#[tokio::test]
async fn a_preset_has_to_be_the_one_registered_under_its_identifier() {
    let session = session_with([relative().into()]).await;
    let other = FreePreset::new(id("relative")).unwrap();
    assert_eq!(session.set_camera(other.into()), Err(CameraError::DifferentPreset(id("relative"))));
    let missing = FreePreset::new(id("missing")).unwrap();
    assert_eq!(session.set_camera(missing.into()), Err(CameraError::UnknownPreset(id("missing"))));
    assert!(sent(&session).is_empty());
    assert_eq!(session.current_preset(), None);

    session.set_camera(relative().into()).unwrap();
    assert_eq!(session.current_preset(), Some(relative().into()));
}

#[tokio::test]
async fn entities_of_another_session_or_no_longer_spawned_are_rejected() {
    let session = session().await;
    let other_session = self::session().await;
    session.set_camera(free().into()).unwrap();
    // The other session has an entity with the same id
    spawn(&session, 5);
    let foreign = entity(&other_session, 5);
    assert_eq!(session.set_camera(free_looking_at(&foreign)), Err(CameraError::OtherConnection));

    let gone_entity = spawn(&session, 7);
    let gone = session.by_geyser_id(7).unwrap();
    session.remove_entity(&gone_entity);
    assert_eq!(session.set_camera(free_looking_at(&gone)), Err(CameraError::NotSpawned));
    assert!(session.looking_at().is_none());
}

#[tokio::test(start_paused = true)]
async fn a_second_animation_cannot_start_while_one_is_playing() {
    let session = session().await;
    let mut first = session.play_animation(&animation(5.0)).unwrap();
    assert!(session.is_animation_playing());
    sent(&session);
    assert!(!session.play_animation(&animation(5.0)).unwrap().await);
    assert!(sent(&session).is_empty());

    assert!(tokio::time::timeout(Duration::from_secs(5), &mut first).await.is_err());
    assert!(first.await, "it finishes once its time has run out");
    assert!(!session.is_animation_playing());
}

#[tokio::test(start_paused = true)]
async fn an_animation_ends_when_the_player_leaves() {
    let session = session().await;
    let finished = session.play_animation(&animation(5.0)).unwrap();
    session.disconnect("bye");
    let left = tokio::time::timeout(Duration::from_millis(1), finished).await;
    assert_eq!(left, Ok(false));
}

#[tokio::test]
async fn a_control_scheme_asked_for_replaces_the_presets_own_until_it_is_dropped() {
    let session = session_with([relative().into()]).await;
    session.set_control_scheme(Some(CameraControlScheme::PlayerRelative));
    assert_eq!(sent_schemes(&session), [ControlScheme::PlayerRelative]);

    session.set_camera(relative().into()).unwrap();
    assert!(sent_schemes(&session).is_empty());
    assert_eq!(session.control_scheme(), Some(CameraControlScheme::PlayerRelative));

    session.set_control_scheme(None);
    assert_eq!(sent_schemes(&session), [ControlScheme::CameraRelative], "the preset's own scheme comes back");
    session.set_control_scheme(None);
    assert!(sent_schemes(&session).is_empty(), "the client already uses that scheme");
}

#[tokio::test]
async fn a_forced_perspective_is_compared_with_the_switches_before_it() {
    let session = session().await;
    session.force_camera_perspective(CameraPerspective::FirstPerson).unwrap();
    session.set_camera(free().into()).unwrap();
    session.force_camera_perspective(CameraPerspective::FirstPerson).unwrap();
    assert_eq!(preset_name(&session).unwrap(), "minecraft:first_person");
}

#[tokio::test]
async fn an_entity_respawned_on_the_client_is_bound_again() {
    let session = session().await;
    let [hook, other] = [5, 6].map(|id| spawn(&session, id));
    session.set_camera(free_looking_at(&session.by_geyser_id(5).unwrap())).unwrap();
    sent(&session);

    session.camera_view().on_entity_respawned(other.as_ref());
    assert!(sent(&session).is_empty(), "the camera does not look at that entity");

    // A respawn can come with a new Bedrock id
    let new_id = session.entity_cache().read().reassign_geyser_id(&hook);
    session.camera_view().on_entity_respawned(hook.as_ref());
    assert_ne!(new_id, 5);
    assert_eq!(target(&only_sent(&session)), Some(new_id as i64));
}

#[tokio::test]
async fn entities_that_respawn_themselves_are_bound_again() {
    let session = session().await;
    session.java_registry_cache().set_for_test(&[(JavaRegistries::PAINTING_VARIANT.name, &[("pond", None)])]);
    let item = |identifier| ItemStackJava {
        item_id: session.item_mappings().get_by_identifier(identifier).unwrap().java_id,
        count: 1,
        data_components: DataComponents::new(),
    };
    let rotation = Rotation::default();
    let types =
        [JavaEntityType::FishingBobber, JavaEntityType::WitherSkull, JavaEntityType::Painting, JavaEntityType::Item];
    // Far from the ids that the session gives itself
    for (id, java_type) in (50..).zip(types) {
        let entity = spawn_as(&session, java_type, id);
        let cx = Cx::new(&session, entity.as_ref());
        if let Some(hook) = cx.class().find::<FishingHookEntity>() {
            hook.set_owner(cx, session.player_entity().geyser_id());
        }
        if let Some(dropped) = cx.class().find::<ItemEntity>() {
            dropped.set_item(cx, item("minecraft:stone"));
        }
        session.set_camera(free_looking_at(&session.by_geyser_id(id).unwrap())).unwrap();
        sent(&session);

        if let Some(hook) = cx.class().find::<FishingHookEntity>() {
            hook.mark_retrieved_by_client();
            cx.class().move_absolute(cx, Vec3f::zero(), rotation, true, false);
            assert_ne!(entity.geyser_id(), id);
        } else if let Some(skull) = cx.class().find::<WitherSkullEntity>() {
            skull.set_dangerous(cx, true);
        } else if let Some(painting) = cx.class().find::<PaintingEntity>() {
            painting.set_painting_type(cx, PaintingVariantHolder::Id(0));
        } else if let Some(dropped) = cx.class().find::<ItemEntity>() {
            dropped.set_item(cx, item("minecraft:dirt"));
        }
        assert_eq!(target(&only_sent(&session)), Some(entity.geyser_id() as i64), "{java_type:?}");
    }
}

#[tokio::test]
async fn a_registered_animation_is_played_by_its_identifier() {
    let session = session().await;
    let flight = path(3, 5.0)
        .rotation(CameraRotationKeyFrame::new(10.0, 30.0, 45.0, 0.0).unwrap().with_ease(CameraEaseType::EaseOutBack))
        .and_then(CameraAnimationBuilder::build)
        .unwrap();
    session.camera_view().set_presets(PresetRegistry::default(), [(id("flight"), flight)]);

    let _finished = session.play_registered_animation(&id("flight")).unwrap();
    let packet = only_sent(&session);
    let spline = packet.spline_instruction.unwrap();
    assert_eq!((spline.total_time, spline.spline_type), (5.0, CameraSplineType::Linear));
    assert_eq!(spline.curve, [0.0, 1.0, 2.0].map(|x| Vector3f::new(x, 64.0, 0.0)));
    // Bedrock turns the other way
    assert_eq!(spline.rotation_options[0].key_frame_values, Vector3f::new(-10.0, 150.0, 45.0));
    assert_eq!(spline.rotation_options[0].ease, CameraEase::EaseOutBack.into());
    assert_eq!((spline.spline_identifier.as_str(), spline.load_from_json), ("", false));
    // The camera stays where the animation ended
    let set = packet.set_instruction.unwrap();
    assert_eq!((set.pos, set.rot), (Some(Vector3f::new(2.0, 64.0, 0.0)), Some(Vector2f::new(10.0, 30.0))));

    let missing = session.play_registered_animation(&id("missing"));
    assert_eq!(missing.err(), Some(CameraError::UnknownAnimation(id("missing"))));
}

#[tokio::test(start_paused = true)]
async fn a_fade_counts_as_showing_through_a_clear() {
    let session = session().await;
    assert!(!session.is_fading());
    session.send_camera_fade(&fade(10.0));
    assert!(session.is_fading());
    session.clear_camera_instructions();
    session.send_camera_fade(&fade(1.0));
    // Not a sleep, as the ticks of the connection follow the real time and keep the paused clock from going on
    tokio::time::advance(Duration::from_secs(9)).await;
    assert!(session.is_fading(), "a shorter fade doesn't end the longer one");
    tokio::time::advance(Duration::from_millis(1200)).await;
    assert!(!session.is_fading());
}

#[tokio::test]
async fn a_sets_fade_while_spectating_is_sent_at_once() {
    let session = session().await;
    session.camera_view().on_spectating_started();
    session.set_camera(free().with_fade(fade(10.0)).into()).unwrap();
    assert!(only_sent(&session).fade_instruction.is_some());
    assert!(session.is_fading());
}

#[tokio::test]
async fn a_preset_gets_its_own_offsets_back_after_a_set_replaced_them() {
    let session = session().await;
    let set = FollowCameraSet::new(OrbitPreset::follow_orbit()).with_view_offset(ApiVector2f::new(2.0, 0.0));
    session.set_camera(set.unwrap().into()).unwrap();
    assert_eq!(only_sent(&session).set_instruction.unwrap().view_offset, Some(Vector2f::new(2.0, 0.0)));

    // The client keeps the offset for the preset, so the preset's own has to be sent
    session.set_camera(orbit()).unwrap();
    let set = only_sent(&session).set_instruction.unwrap();
    assert_eq!((set.view_offset, set.entity_offset), (Some(Vector2f::zero()), Some(Vector3f::zero())));

    session.set_camera(orbit()).unwrap();
    assert_eq!(only_sent(&session).set_instruction.unwrap().view_offset, None, "nothing is left to put back");
}

#[tokio::test]
async fn forcing_a_perspective_switches_to_its_preset() {
    let session = session().await;
    session.force_camera_perspective(CameraPerspective::ThirdPerson).unwrap();
    let set = only_sent(&session).set_instruction.unwrap();
    assert_eq!(preset(&session, &set), "minecraft:third_person");
    assert_eq!((set.pos, set.rot), (None, None));
    assert_eq!(session.forced_camera_perspective(), Some(CameraPerspective::ThirdPerson));
    assert_eq!(session.current_preset(), Some(PerspectivePreset::third_person().into()));

    session.force_camera_perspective(CameraPerspective::ThirdPerson).unwrap();
    assert!(sent(&session).is_empty(), "the perspective is already forced");
    assert_eq!(session.force_camera_perspective(CameraPerspective::Free), Err(CameraError::StationaryCamera));

    session.clear_camera_instructions();
    assert_eq!(session.forced_camera_perspective(), None);
}

#[tokio::test]
async fn the_forced_perspective_follows_the_preset_switched_to() {
    let front = PerspectivePreset::new(id("front"), PerspectivePreset::third_person_front()).unwrap();
    let session = session_with([front.clone().into()]).await;
    session.set_camera(front.into()).unwrap();
    assert_eq!(session.forced_camera_perspective(), Some(CameraPerspective::ThirdPersonFront));

    session.set_camera(orbit()).unwrap();
    assert_eq!(session.forced_camera_perspective(), None, "no perspective stands for an orbit camera");
}

#[tokio::test]
async fn a_camera_position_is_sent_as_a_set() {
    let session = session().await;
    let fade = CameraFade::new([255, 0, 51], 1.0, 2.0, 3.0).unwrap();
    let position = CameraPosition::new(POSITION)
        .with_rotation(10, 90)
        .and_then(|position| position.with_ease(Some(CameraEaseType::EaseInOutSine), 2.0))
        .unwrap()
        .with_player_position_for_audio()
        .with_camera_fade(fade);
    session.send_camera_position(&position).unwrap();

    let packet = only_sent(&session);
    let set = packet.set_instruction.unwrap();
    assert_eq!(preset(&session, &set), "geyser:free_audio");
    assert_eq!((set.pos, set.facing), (Some(Vector3f::new(1.0, 70.0, 2.0)), None));
    assert_eq!(set.rot, Some(Vector2f::new(10.0, 90.0)));
    assert_eq!(set.ease, Some(CameraEaseData { ease_type: CameraEase::EaseInOutSine, time: 2.0 }));
    let fade = packet.fade_instruction.unwrap();
    assert_eq!(fade.color, Some(CameraFadeColor { r: 1.0, g: 0.0, b: 0.2 }));
    let times = CameraFadeTimeData { fade_in_time: 1.0, wait_time: 2.0, fade_out_time: 3.0 };
    assert_eq!(fade.time_data, Some(times));
    assert_eq!(session.forced_camera_perspective(), Some(CameraPerspective::Free));
    assert_eq!(preset_name(&session).unwrap(), "geyser:free_audio");

    // Geyser's own presets can be set again
    session.set_camera(session.current_set().unwrap()).unwrap();
    assert_eq!(sent_preset(&session), "geyser:free_audio");

    session.force_camera_perspective(CameraPerspective::Free).unwrap();
    assert!(sent(&session).is_empty(), "the camera is already a free one");
}

#[tokio::test]
async fn a_camera_position_can_face_a_position() {
    let session = session().await;
    let facing = ApiVector3f::new(4.0, 64.0, 4.0);
    session
        .send_camera_position(&CameraPosition::new(POSITION).with_facing_position(facing).with_player_effects())
        .unwrap();
    let set = only_sent(&session).set_instruction.unwrap();
    assert_eq!(preset(&session, &set), "geyser:free_effects");
    assert_eq!((set.pos, set.facing), (Some(Vector3f::new(1.0, 70.0, 2.0)), Some(Vector3f::new(4.0, 64.0, 4.0))));
    assert_eq!((set.rot, set.ease), (None, None), "the client turns to the position on its own");
}

/// Extensions know the places of the server, and the client those of its own 0/0.
#[tokio::test]
async fn a_camera_goes_to_the_place_that_the_client_has() {
    let session = session().await;
    session.keep_near_origin_for_test(crate::origin::Shift::of_chunks(1000, -1000));
    let place = |x: f32| ApiVector3f::new(16_000.0 + x, 70.0, -16_000.0 + x);
    session.send_camera_position(&CameraPosition::new(place(1.0)).with_facing_position(place(4.0))).unwrap();
    let set = only_sent(&session).set_instruction.unwrap();
    assert_eq!((set.pos, set.facing), (Some(Vector3f::new(1.0, 70.0, 1.0)), Some(Vector3f::new(4.0, 70.0, 4.0))));

    let path = CameraAnimation::builder(FreePreset::free(), geyserite_api::CameraSplineType::Linear, 1.0).unwrap();
    let path = [1.0, 2.0, 3.0].into_iter().fold(path, |path, x| path.point(place(x)).unwrap());
    let path = path.rotation(CameraRotationKeyFrame::default()).unwrap().build().unwrap();
    let _finished = session.play_animation(&path).unwrap();
    let packet = only_sent(&session);
    assert_eq!(packet.set_instruction.unwrap().pos, Some(Vector3f::new(3.0, 70.0, 3.0)));
    let curve = packet.spline_instruction.unwrap().curve;
    assert_eq!(curve, [1.0, 2.0, 3.0].map(|x| Vector3f::new(x, 70.0, x)));
}

#[tokio::test]
async fn a_camera_position_drops_the_entity_looked_at() {
    let session = session().await;
    session.set_camera(free_looking_at(&entity(&session, 5))).unwrap();
    sent(&session);
    session.send_camera_position(&CameraPosition::new(POSITION).with_player_position_for_audio()).unwrap();
    // The target is taken off the camera being left
    assert_eq!(removed_target(&session).target_instruction, None);
    assert!(session.looking_at().is_none());
}

#[tokio::test]
async fn item_frames_cannot_be_followed_or_looked_at() {
    let session = session().await;
    spawn_as(&session, JavaEntityType::ItemFrame, 5);
    let frame = session.by_geyser_id(5).unwrap();
    assert_eq!(session.set_camera(free_looking_at(&frame)), Err(CameraError::ItemFrame));
    assert_eq!(session.set_camera(following(OrbitPreset::follow_orbit(), &frame)), Err(CameraError::ItemFrame));
    assert!(session.looking_at().is_none() && session.attached_entity().is_none());
    assert!(sent(&session).is_empty(), "nothing is sent for an entity the client does not have");
}

#[tokio::test]
async fn a_rejected_look_at_offset_leaves_the_set_as_it_was() {
    let session = session().await;
    let [first, second] = [5, 6].map(|id| entity(&session, id));
    let set = free().with_look_at_offset(first.clone(), UP).unwrap();
    assert!(set.clone().with_look_at_offset(second, ApiVector3f::new(f32::NAN, 0.0, 0.0)).is_err());
    let set = CameraSet::from(set);
    assert_eq!((set.look_at(), set.look_at_offset()), (Some(&first), Some(UP)));
}

#[tokio::test]
async fn the_field_of_view_is_checked() {
    let session = session().await;
    for fov in [29.0, 111.0, f32::NAN] {
        assert!(session.set_fov(Some(fov)).is_err());
    }
    assert!(session.ease_fov(80.0, CameraEaseType::Linear, -1.0).is_err());
    assert!(sent(&session).is_empty() && session.fov().is_none());
    session.set_fov(None).unwrap();
    assert!(only_sent(&session).fov_instruction.unwrap().clear);
}

/// The hooks of the session, with a real entity, the event and the spectator view
#[tokio::test]
async fn extensions_define_presets_before_the_client_gets_them() {
    let session = session().await;
    let player = Uuid::new_v4();
    session.player_entity().base().set_uuid(player);
    let bus = Geyser::instance().event_bus();
    bus.subscribe(move |event: &mut SessionDefineCameraPresetsEvent| {
        // Other tests use the same event bus
        if event.connection().uuid() == player {
            event.register(relative()).unwrap();
            event.register_animation(id("flight"), animation(1.0)).unwrap();
        }
    });
    session.define_camera_presets();
    let presets = session.take_sent::<CameraPresetsPacket>().remove(0).presets;
    assert_eq!(presets.len(), 11);
    assert_eq!(presets[10].identifier, "test:relative");
    session.set_camera(relative().into()).unwrap();
    assert_eq!(only_sent(&session).set_instruction.unwrap().preset_id, 10);
    assert!(session.play_registered_animation(&id("flight")).is_ok());
}

#[tokio::test]
async fn the_spectator_view_waits_while_a_camera_replaces_it() {
    let session = session().await;
    EntitySpectateHelper::start(&session, spawn(&session, 5));
    let packet = only_sent(&session);
    assert_eq!(packet.remove_target, Some(true), "a target of an extension reaches this preset, too");
    assert_eq!(preset(&session, &packet.set_instruction.unwrap()), "geysermc:spectator");

    session.set_camera(free().into()).unwrap();
    sent(&session);
    EntitySpectateHelper::tick(&session);
    assert!(sent(&session).is_empty());

    session.clear_camera_instructions();
    EntitySpectateHelper::tick(&session);
    let view = sent(&session).pop().unwrap().set_instruction.unwrap();
    assert_eq!(preset(&session, &view), "geysermc:spectator");
}

#[tokio::test]
async fn extensions_find_entities_and_lock_the_movement() {
    let session = session().await;
    let entity = spawn(&session, 5);
    let uuid = Uuid::new_v4();
    spawn_with_uuid(&session, JavaEntityType::Pig, 6, uuid);
    assert_eq!(session.by_java_id(entity.entity_id()).unwrap().geyser_id(), 5);
    assert_eq!(session.by_uuid(uuid).unwrap().java_id(), 1006);
    assert!(session.by_java_id(-1).is_none() && session.by_geyser_id(99).is_none());

    let [a, b] = [Uuid::from_u128(1), Uuid::from_u128(2)];
    assert!(session.lock_movement(true, a) && session.lock_movement(true, b));
    assert!(session.lock_movement(false, a) && session.is_movement_locked());
    assert!(!session.lock_movement(false, b) && !session.is_movement_locked());
    let sent = session.take_sent::<UpdateClientInputLocksPacket>();
    let locks: Vec<_> = sent.iter().map(|packet| packet.lock_component_data).collect();
    assert_eq!(locks, [InputLocksFlag::Movement.offset(), 0]);
}

#[tokio::test]
async fn spectators_have_less_on_their_hud() {
    let session = GeyserSession::for_test().await;
    let set = |mode: GameMode| {
        session.set_game_mode(mode.id() as u32);
        session.take_sent::<SetHudPacket>()
    };
    // It waits for the start of the game
    assert!(set(GameMode::Spectator).is_empty());
    assert!(session.is_hud_element_hidden(GuiElement::HEALTH));
    session.set_sent_spawn_packet(true);

    let reset = set(GameMode::Survival);
    assert_eq!(reset[0].visibility, HudVisibility::Reset);
    assert_eq!(reset[0].elements.len(), 8);
    assert!(session.hidden_elements().is_empty());
    assert!(set(GameMode::Creative).is_empty());

    let hidden = set(GameMode::Spectator);
    assert_eq!(hidden[0].visibility, HudVisibility::Hide);
    assert!(hidden[0].elements.contains(&HudElement::FoodBar));
    assert!(!hidden[0].elements.contains(&HudElement::Hotbar));
    assert!(set(GameMode::Spectator).is_empty());

    session.reset_elements(&[]);
    assert_eq!(session.take_sent::<SetHudPacket>()[0].elements.len(), HUD_ELEMENTS.len());
    assert!(session.hidden_elements().is_empty());
}

#[tokio::test]
async fn fog_adds_up() {
    let session = session().await;
    session.send_fog(&["a", "b"]);
    session.send_fog(&["b", "c"]);
    session.remove_fog(&["a"]);
    session.remove_fog(&[]);
    let sent: Vec<_> = session.take_sent::<PlayerFogPacket>().into_iter().map(|packet| packet.fog_stack).collect();
    assert_eq!(sent, [vec!["a", "b"], vec!["a", "b", "c"], vec!["b", "c"], vec![]]);
    assert!(session.fog_effects().is_empty());
}

#[tokio::test]
async fn the_camera_is_locked_until_nobody_locks_it() {
    let session = session().await;
    let [a, b] = [Uuid::from_u128(1), Uuid::from_u128(2)];
    assert!(session.lock_camera(true, a));
    assert!(session.lock_camera(true, b));
    assert!(session.lock_camera(false, a));
    assert!(!session.lock_camera(false, b));
    assert!(!session.is_camera_locked());
    let sent = session.take_sent::<UpdateClientInputLocksPacket>();
    let locks: Vec<_> = sent.iter().map(|packet| packet.lock_component_data).collect();
    assert_eq!(locks, [InputLocksFlag::Camera.offset(), 0]);
}

#[tokio::test]
async fn the_camera_shakes() {
    let session = session().await;
    session.shake_camera(2.0, 1.5, CameraShake::Rotational);
    session.stop_camera_shake();
    let sent = session.take_sent::<CameraShakePacket>();
    assert_eq!((sent[0].intensity, sent[0].duration), (2.0, 1.5));
    assert_eq!((sent[0].shake_type, sent[0].shake_action), (CameraShakeType::Rotational, CameraShakeAction::Add));
    assert_eq!(sent[1].shake_action, CameraShakeAction::Stop);
}
