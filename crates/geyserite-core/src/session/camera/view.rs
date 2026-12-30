//! Which camera the client shows, and how it gets back to it
//!
//! The client keeps most of what it was told until Geyser undoes it, so this remembers all of it.
//!
//! Ported from: org/geysermc/geyser/impl/camera/GeyserCameraData.java
//! Ported from: org/geysermc/geyser/impl/camera/GeyserCameraAnimation.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/impl/camera/GeyserCameraData.java

use std::collections::{HashMap, HashSet};
use std::ops::{Deref, DerefMut};
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::packet::{
    CameraAttachToEntityInstruction, CameraEaseData, CameraFovInstruction, CameraInstructionPacket,
    CameraPresetsPacket, CameraSetInstruction, CameraSplineInstruction, CameraTargetInstruction,
    ClientboundControlSchemeSetPacket, SplineProgressOption, SplineRotationOption,
};
use bedrock_protocol_rs::types::{Vector2f, Vector3f};
use geyserite_api::{
    check_fov, AnimationFinished, CameraAnimation, CameraControlScheme, CameraEaseType, CameraError, CameraFade,
    CameraPerspective, CameraPreset, CameraSet, CameraSplineType, EventBus, FreeCameraSet, GeyserEntity, Identifier,
    PerspectivePreset, SessionDefineCameraPresetsEvent,
};
use parking_lot::{MappedMutexGuard, MutexGuard};
use tokio::sync::oneshot;
use tokio::time::Instant;

use super::presets::{free_preset, to_scheme, PresetEntry, PresetRegistry, FIRST_PERSON};
use super::{fade_instruction, to_ease, to_vector, to_vector2};
use crate::entity::class::ItemFrameEntity;
use crate::entity::{Entity, EntityApiView, Vec3f};
use crate::geyser::Geyser;
use crate::session::lifecycle::SessionConnection;
use crate::session::{EntityRef, GeyserSession};

/// Added to the length of an animation or fade, so that the next animation can't reach the client
/// before the last one ran out
const NETWORK_MARGIN: Duration = Duration::from_millis(200);

/// Nobody waits longer than a day, and clocks can't count every number of seconds
const LONGEST_ANIMATION: Duration = Duration::from_secs(24 * 60 * 60);

/// The timestamp of the latency packet behind a camera switch. Any value works, as answers are
/// matched by their order.
const CAMERA_SWITCH_TIMESTAMP: i64 = -1_357_924_680;

/// How long the client has to apply a camera before a clear can follow
const CLEAR_DELAY: Duration = Duration::from_millis(150);

/// An entity that the camera follows or looks at
#[derive(Clone)]
enum BoundEntity {
    Player,
    Other(Arc<dyn Entity>),
}

impl BoundEntity {
    /// Finds the entity of an extension. It has to be there for the client of this session.
    fn find(session: &GeyserSession, entity: &Arc<dyn GeyserEntity>) -> Result<Self, CameraError> {
        let entity: &dyn std::any::Any = entity.as_ref();
        let view = entity.downcast_ref::<EntityApiView>().ok_or(CameraError::OtherConnection)?;
        let Some(entity) = view.as_cached() else {
            let is_player = view.is_player_of(session);
            return is_player.then_some(Self::Player).ok_or(CameraError::OtherConnection);
        };
        if !entity.is_valid() {
            return Err(CameraError::NotSpawned);
        }
        let bound = Self::Other(entity.clone());
        let known = session.entity_cache().read().get_entity_by_geyser_id(entity.geyser_id());
        if !known.is_some_and(|known| bound.is(known.as_ref())) {
            return Err(CameraError::OtherConnection);
        }
        // The client has no entity with their id
        if entity.class().is::<ItemFrameEntity>() {
            return Err(CameraError::ItemFrame);
        }
        Ok(bound)
    }

    fn is_spawned(&self) -> bool {
        match self {
            Self::Player => true,
            Self::Other(entity) => entity.is_valid(),
        }
    }

    /// The id the client knows it by. It can change when the entity spawns again.
    fn id(&self, session: &GeyserSession) -> i64 {
        match self {
            Self::Player => session.player_entity().geyser_id() as i64,
            Self::Other(entity) => entity.geyser_id() as i64,
        }
    }

    fn is(&self, other: &dyn Entity) -> bool {
        matches!(self, Self::Other(entity) if std::ptr::addr_eq(Arc::as_ptr(entity), other))
    }

    fn api_view(&self, session: &GeyserSession) -> Arc<dyn GeyserEntity> {
        let entity = match self {
            Self::Player => EntityRef::SessionPlayer(session.player_entity()),
            Self::Other(entity) => EntityRef::Cached(entity.clone()),
        };
        Arc::new(EntityApiView::new(session, &entity))
    }
}

impl PartialEq for BoundEntity {
    fn eq(&self, other: &Self) -> bool {
        match other {
            Self::Player => matches!(self, Self::Player),
            Self::Other(entity) => self.is(entity.as_ref()),
        }
    }
}

/// The entities of a set. They are looked up before the camera is locked, as others may use it while
/// they hold on to the entities.
#[derive(Default)]
pub(super) struct Bindings {
    look_at: Option<BoundEntity>,
    attached: Option<BoundEntity>,
}

impl Bindings {
    pub fn find(
        session: &GeyserSession,
        look_at: Option<&Arc<dyn GeyserEntity>>,
        attached: Option<&Arc<dyn GeyserEntity>>,
    ) -> Result<Self, CameraError> {
        let find = |entity: Option<&Arc<dyn GeyserEntity>>| {
            entity.map(|entity| BoundEntity::find(session, entity)).transpose()
        };
        Ok(Self { look_at: find(look_at)?, attached: find(attached)? })
    }

    /// Without an entity that was removed since it was found
    fn spawned(self) -> Self {
        let is_spawned = |entity: &BoundEntity| entity.is_spawned();
        Self { look_at: self.look_at.filter(is_spawned), attached: self.attached.filter(is_spawned) }
    }
}

/// What to send once the client switched to a camera
enum AfterSwitch {
    /// The target of an eased set. The set must not have changed since.
    Target { set_number: u32, remove_first: bool },
    /// Frees a preset from the entity an earlier camera left on it
    DropStaleBinding(Arc<PresetEntry>),
}

#[derive(Default)]
pub(crate) struct ViewState {
    pub(super) presets: PresetRegistry,
    animations: HashMap<Identifier, CameraAnimation>,
    /// The client only drops the key frames of an animation once it runs out, so this is kept
    /// through clears and server switches
    animation_ends_at: Option<Instant>,
    fade_ends_at: Option<Instant>,

    // What extensions last asked for
    preset: Option<Identifier>,
    current_set: Option<Box<CameraSet>>,
    /// Changes with every change of `current_set`
    set_number: u32,
    attached: Option<BoundEntity>,
    look_at: Option<BoundEntity>,
    look_at_offset: Option<Vector3f>,
    fov: Option<f32>,
    control_scheme: Option<CameraControlScheme>,

    /// The client keeps it through sets and clears
    sent_control_scheme: CameraControlScheme,
    /// Presets last sent with the offsets of a set instead of their own. The client keeps those,
    /// even through a clear.
    offset_overrides: HashSet<Identifier>,
    /// The client gives a target to every free preset set before, but only removes it from the
    /// active one
    target_sent: bool,
    /// The client attaches every orbit and boom preset, but only detaches the active one
    attach_sent: bool,
    after_next_input: Vec<AfterSwitch>,
    activations: u32,
    running_animation: Option<oneshot::Sender<bool>>,
    /// While the player spectates an entity, Geyser moves the camera every tick
    spectating: bool,
    /// Whether a camera of an extension replaced that view
    spectating_overridden: bool,
}

/// The camera of a player. Nobody else can change it while this exists.
pub(crate) struct CameraView<'a> {
    session: &'a GeyserSession,
    state: MappedMutexGuard<'a, ViewState>,
}

impl Deref for CameraView<'_> {
    type Target = ViewState;

    fn deref(&self) -> &ViewState {
        &self.state
    }
}

impl DerefMut for CameraView<'_> {
    fn deref_mut(&mut self) -> &mut ViewState {
        &mut self.state
    }
}

impl GeyserSession {
    pub(crate) fn camera_view(&self) -> CameraView<'_> {
        CameraView { session: self, state: MutexGuard::map(self.camera.lock(), |camera| &mut camera.view) }
    }

    /// Lets extensions define their cameras and sends all of them to the client
    pub(crate) fn define_camera_presets(&self) {
        let mut presets = Default::default();
        let mut animations = Default::default();
        if let (Some(geyser), Some(session)) = (Geyser::try_instance(), self.get_arc()) {
            let mut event = SessionDefineCameraPresetsEvent::new(Box::new(SessionConnection::new(session)));
            geyser.event_bus().fire(&mut event);
            (presets, animations) = event.into_registered();
        }
        let (registry, sent) = PresetRegistry::new(presets.into_values());
        self.send_packet(&CameraPresetsPacket::with_presets(sent));
        self.camera_view().set_presets(registry, animations);
    }
}

impl CameraView<'_> {
    pub(super) fn set_presets(
        &mut self,
        presets: PresetRegistry,
        animations: impl IntoIterator<Item = (Identifier, CameraAnimation)>,
    ) {
        self.presets = presets;
        self.animations = animations.into_iter().collect();
    }

    pub(super) fn clear(&mut self) {
        // The spectator view takes over with its next tick
        self.spectating_overridden = false;
        let mut packet = CameraInstructionPacket {
            detach_from_entity: self.attached.is_some().then_some(true),
            ..Default::default()
        };
        if self.preset.is_none() || self.spectating {
            packet.clear = Some(true);
            self.send(packet);
        } else {
            // The clear comes later, and not at all if another camera is asked for first, so what
            // it would reset is sent here
            packet.remove_target = self.look_at.is_some().then_some(true);
            packet.fov_instruction = self.fov.is_some().then(own_fov);
            self.hand_back(packet);
        }

        self.preset = None;
        self.set_current(None);
        self.attached = None;
        self.look_at = None;
        self.look_at_offset = None;
        self.fov = None;
        // The client keeps this one through a clear
        self.control_scheme = None;
        self.update_control_scheme();
    }

    pub(super) fn force_perspective(&mut self, perspective: CameraPerspective) -> Result<(), CameraError> {
        let preset = match perspective {
            CameraPerspective::Free if self.forced_perspective() == Some(CameraPerspective::Free) => return Ok(()),
            CameraPerspective::Free => return Err(CameraError::StationaryCamera),
            CameraPerspective::FirstPerson => PerspectivePreset::first_person(),
            CameraPerspective::ThirdPerson => PerspectivePreset::third_person(),
            CameraPerspective::ThirdPersonFront => PerspectivePreset::third_person_front(),
        };
        if self.preset.as_ref() == Some(preset.identifier()) && !self.is_spectator_view_active() {
            return Ok(());
        }
        self.set_camera(preset.into(), Bindings::default())
    }

    /// A custom preset counts as the perspective it comes from
    pub(super) fn forced_perspective(&self) -> Option<CameraPerspective> {
        let root = self.current_entry()?.root.to_string();
        [
            CameraPerspective::FirstPerson,
            CameraPerspective::Free,
            CameraPerspective::ThirdPerson,
            CameraPerspective::ThirdPersonFront,
        ]
        .into_iter()
        .find(|perspective| perspective.id() == root)
    }

    pub(super) fn send_fade(&mut self, fade: &CameraFade) {
        self.session.send_packet(&CameraInstructionPacket {
            fade_instruction: Some(fade_instruction(fade)),
            ..Default::default()
        });
        self.fade_sent(fade);
    }

    /// Nothing ends a fade early, not even a clear or a shorter fade after it (1.26.70)
    fn fade_sent(&mut self, fade: &CameraFade) {
        let seconds = fade.fade_in_seconds() + fade.fade_hold_seconds() + fade.fade_out_seconds();
        let ends_at = Instant::now() + Duration::try_from_secs_f32(seconds).unwrap_or_default() + NETWORK_MARGIN;
        self.fade_ends_at = self.fade_ends_at.max(Some(ends_at));
    }

    pub(super) fn is_fading(&self) -> bool {
        self.fade_ends_at.is_some_and(|ends_at| Instant::now() < ends_at)
    }

    /// A set of the free camera with what the player should hear and see
    pub(super) fn free_set(&self, audio: bool, effects: bool) -> FreeCameraSet {
        let entry = self.presets.get(&free_preset(audio, effects)).expect("a preset of Geyser");
        let CameraPreset::Free(preset) = &entry.preset else { unreachable!("it is a free preset") };
        FreeCameraSet::new(preset.clone())
    }

    pub(super) fn set_camera(&mut self, set: CameraSet, bindings: Bindings) -> Result<(), CameraError> {
        let entry = self.presets.require(set.preset())?;
        self.switch_to(&entry, set, bindings.spawned());
        Ok(())
    }

    /// Makes the current camera look at another entity, or at none
    pub(super) fn look_at(
        &mut self,
        entity: Option<Arc<dyn GeyserEntity>>,
        offset: Option<geyserite_api::Vector3f>,
        bindings: Bindings,
    ) -> Result<(), CameraError> {
        let set = self.current_set.as_ref().ok_or(CameraError::NotFree)?.looking_at(entity, offset)?;
        self.rebound(set, bindings)
    }

    /// Makes the current camera follow another entity, or the player
    pub(super) fn attach_to(
        &mut self,
        entity: Option<Arc<dyn GeyserEntity>>,
        bindings: Bindings,
    ) -> Result<(), CameraError> {
        let set = self.current_set.as_ref().ok_or(CameraError::NotFollowing)?.following(entity)?;
        self.rebound(set, bindings)
    }

    fn rebound(&mut self, set: CameraSet, bindings: Bindings) -> Result<(), CameraError> {
        if self.current_set.as_deref() == Some(&set) {
            return Ok(());
        }
        self.set_camera(set, bindings)
    }

    fn switch_to(&mut self, entry: &Arc<PresetEntry>, set: CameraSet, bindings: Bindings) {
        let Bindings { look_at, attached } = bindings;
        let shown = self.shown_preset();
        // The client shows the spectator view, not the current set
        let current = self.current_set.as_deref().filter(|_| !self.is_spectator_view_active());
        // Only a change to another entity: whether the client restores the rotation of the set
        // after only a remove target is not known
        let only_rebinds = (look_at.is_some() || attached.is_some())
            && set.fade().is_none()
            && current.is_some_and(|current| set != *current && set.without_bindings() == current.without_bindings());
        self.spectating_overridden = self.spectating;
        if only_rebinds {
            self.rebind(set, look_at, attached);
            return;
        }

        let mut instruction =
            CameraSetInstruction { preset_id: entry.id, ease: set.ease().map(ease_data), ..Default::default() };
        if entry.is_free() {
            // The client keeps the last position of a free camera, so that of the preset is sent
            // when the set has none
            instruction.pos = set.position().or(entry.data.position).map(|at| seen_position(self.session, at));
            instruction.facing = set.facing().map(|at| seen_position(self.session, at));
            if set.facing().is_none() {
                instruction.rot = set.rotation().or(entry.data.rotation).map(to_vector2);
            }
        }
        self.apply_offsets(&mut instruction, entry, &set);
        let mut packet = CameraInstructionPacket {
            set_instruction: Some(instruction),
            fade_instruction: set.fade().map(fade_instruction),
            ..Default::default()
        };

        // The client doesn't move a camera with a target to the position of an eased set, so the
        // target follows once the camera is there (1.26.70)
        let target_after_ease = look_at.is_some() && set.ease().is_some();
        let other_preset_may_have_target = self.target_sent && shown.as_ref() != Some(entry.identifier());
        // The client keeps a target on the camera being left. In one packet the removal applies to
        // that camera, and the new target to the new one.
        let removes_target = target_after_ease || look_at.is_none() || self.preset.as_ref() != Some(entry.identifier());
        if self.look_at.is_some() && removes_target {
            packet.remove_target = Some(true);
        }
        if self.attached.is_some() && attached.is_none() {
            packet.detach_from_entity = Some(true);
        }
        self.look_at_offset = set.look_at_offset().filter(|_| look_at.is_some()).map(to_vector);
        self.look_at = look_at;
        self.attached = attached;
        self.resend_bindings(&mut packet);
        if target_after_ease {
            packet.target_instruction = None;
        }

        if let Some(fov) = set.fov() {
            packet.fov_instruction = Some(fov_instruction(fov, set.fov_ease()));
            self.fov = Some(fov);
        }
        if let Some(fade) = set.fade() {
            self.fade_sent(fade);
        }
        self.send(packet);
        self.activated(entry, Some(set), shown);
        if target_after_ease {
            let set_number = self.set_number;
            self.after_client_switched(AfterSwitch::Target { set_number, remove_first: other_preset_may_have_target });
        }
    }

    /// Changes only the entity. The client keeps the camera as it is, so no set is sent.
    fn rebind(&mut self, set: CameraSet, look_at: Option<BoundEntity>, attached: Option<BoundEntity>) {
        let offset = set.look_at_offset().map(to_vector);
        self.set_current(Some(set));
        let mut packet = CameraInstructionPacket::default();
        if look_at.is_some() && (look_at != self.look_at || offset != self.look_at_offset) {
            self.look_at = look_at;
            self.look_at_offset = offset;
            packet.target_instruction = self.target_instruction();
            self.target_sent = true;
        } else if attached.is_some() && attached != self.attached {
            self.attached = attached;
            packet.attach_instruction = self.attach_instruction();
            self.attach_sent = true;
        } else {
            // Only the fade of the current set was different, and a fade happens once
            return;
        }
        self.send(packet);
    }

    pub(super) fn set_fov(&mut self, fov: Option<f32>, ease: Option<(CameraEaseType, f32)>) -> Result<(), CameraError> {
        if let Some(fov) = fov {
            check_fov(fov, ease)?;
        }
        self.fov = fov;
        let fov_instruction = Some(fov.map_or_else(own_fov, |fov| fov_instruction(fov, ease)));
        self.send(CameraInstructionPacket { fov_instruction, ..Default::default() });
        Ok(())
    }

    pub(super) fn set_control_scheme(&mut self, scheme: Option<CameraControlScheme>) {
        self.control_scheme = scheme;
        self.update_control_scheme();
    }

    pub(super) fn play_registered(&mut self, animation: &Identifier) -> Result<AnimationFinished, CameraError> {
        let registered = self.animations.get(animation).cloned();
        self.play(&registered.ok_or_else(|| CameraError::UnknownAnimation(animation.clone()))?)
    }

    pub(super) fn play(&mut self, animation: &CameraAnimation) -> Result<AnimationFinished, CameraError> {
        let entry = self.presets.require(&animation.preset().clone().into())?;
        if self.is_animation_playing() {
            return Ok(Box::pin(std::future::ready(false)));
        }
        let shown = self.shown_preset();
        // Set first, so that the spectator view pauses and the animation is sent
        let length = Duration::try_from_secs_f32(animation.duration_seconds()).unwrap_or(LONGEST_ANIMATION);
        let length = length.min(LONGEST_ANIMATION) + NETWORK_MARGIN;
        self.animation_ends_at = Some(Instant::now() + length);

        // When the animation ends, the client puts the camera where the last set was
        let end = animation.last_rotation();
        let mut packet = CameraInstructionPacket {
            set_instruction: Some(CameraSetInstruction {
                preset_id: entry.id,
                pos: Some(seen_position(self.session, animation.resting_point())),
                rot: Some(upright(end.pitch(), end.yaw())),
                ..Default::default()
            }),
            spline_instruction: Some(spline_instruction(self.session, animation)),
            ..Default::default()
        };
        if self.look_at.take().is_some() {
            packet.remove_target = Some(true);
            self.look_at_offset = None;
        }
        // A free camera can't follow an entity
        if self.attached.take().is_some() {
            packet.detach_from_entity = Some(true);
        }
        self.send(packet);
        self.activated(&entry, None, shown);

        let (finish, finished) = oneshot::channel();
        // The last one ran out, even if its task didn't run yet
        self.finish_animation();
        self.running_animation = Some(finish);
        self.session.schedule_in_event_loop(length, |session| {
            let mut camera = session.camera_view();
            if !camera.is_animation_playing() {
                camera.finish_animation();
            }
        });
        if self.session.is_closed() {
            // Nothing finishes it any more
            self.running_animation = None;
        }
        Ok(Box::pin(async { finished.await.unwrap_or(false) }))
    }

    fn finish_animation(&mut self) {
        if let Some(finish) = self.running_animation.take() {
            // Nobody has to wait for it
            let _ = finish.send(true);
        }
    }

    pub(super) fn is_animation_playing(&self) -> bool {
        self.animation_ends_at.is_some_and(|ends_at| Instant::now() < ends_at)
    }

    pub(super) fn current_preset(&self) -> Option<CameraPreset> {
        Some(self.current_entry()?.preset.clone())
    }

    pub(super) fn current_set(&self) -> Option<CameraSet> {
        self.current_set.as_deref().cloned()
    }

    pub(super) fn attached_entity(&self) -> Option<Arc<dyn GeyserEntity>> {
        self.attached.as_ref().map(|entity| entity.api_view(self.session))
    }

    pub(super) fn looking_at(&self) -> Option<Arc<dyn GeyserEntity>> {
        self.look_at.as_ref().map(|entity| entity.api_view(self.session))
    }

    pub(super) fn fov(&self) -> Option<f32> {
        self.fov
    }

    pub(super) fn control_scheme(&self) -> Option<CameraControlScheme> {
        self.control_scheme
    }

    /// The session is closed, after which scheduled tasks no longer run
    pub(crate) fn on_disconnect(&mut self) {
        self.running_animation = None;
    }

    /// A camera that still follows a removed entity shows nothing but sky (1.26.70)
    pub(crate) fn on_entity_removed(&mut self, entity: &dyn Entity) {
        let mut packet = CameraInstructionPacket::default();
        if self.attached.take_if(|attached| attached.is(entity)).is_some() {
            packet.detach_from_entity = Some(true);
        }
        if self.look_at.take_if(|look_at| look_at.is(entity)).is_some() {
            packet.remove_target = Some(true);
            self.look_at_offset = None;
        }
        if packet != CameraInstructionPacket::default() {
            self.send(packet);
        }
    }

    /// The entity was spawned again on the client. Its camera keeps the entity it found first and
    /// not its id, so it lost the entity (1.26.70).
    pub(crate) fn on_entity_respawned(&mut self, entity: &dyn Entity) {
        let is_bound = |bound: &Option<BoundEntity>| bound.as_ref().is_some_and(|bound| bound.is(entity));
        if is_bound(&self.attached) || is_bound(&self.look_at) {
            let mut packet = CameraInstructionPacket::default();
            self.resend_bindings(&mut packet);
            self.send(packet);
        }
    }

    /// The Java server logged the player in again, such as when a proxy switches servers. The
    /// client would keep the camera of the last server.
    pub(crate) fn on_server_switch(&mut self) {
        let changed = self.preset.is_some()
            || self.fov.is_some()
            || self.attached.is_some()
            || self.look_at.is_some()
            || self.control_scheme.is_some()
            || self.sent_control_scheme != CameraControlScheme::default();
        if changed {
            self.clear();
        }
    }

    /// The player is in another dimension or world, and its entities are gone. A free camera would
    /// stay where it was, which is somewhere unrelated there.
    pub(crate) fn on_dimension_change(&mut self) {
        if !self.current_entry().is_some_and(|entry| entry.is_free()) {
            return;
        }
        self.send(CameraInstructionPacket { clear: Some(true), ..Default::default() });
        // The clear also reset the field of view
        if let Some(fov) = self.fov {
            self.send(CameraInstructionPacket {
                fov_instruction: Some(fov_instruction(fov, None)),
                ..Default::default()
            });
        }
        // It removed the target too. The player themselves isn't removed with the other entities.
        self.look_at = None;
        self.look_at_offset = None;
        self.preset = None;
        self.set_current(None);
        self.update_control_scheme();
    }

    /// The player starts to spectate an entity, before the first view of it is sent
    pub(crate) fn on_spectating_started(&mut self) {
        self.spectating = true;
    }

    /// Goes back to the camera from before, unless an extension replaced the spectator view
    pub(crate) fn on_spectating_stopped(&mut self) {
        self.spectating = false;
        if std::mem::take(&mut self.spectating_overridden) {
            return;
        }
        let Some(entry) = self.current_entry().cloned() else {
            self.hand_back(CameraInstructionPacket::default());
            self.update_control_scheme();
            return;
        };
        // The client kept the position and offsets, as the spectator view has a preset of its own
        let mut packet = CameraInstructionPacket {
            set_instruction: Some(CameraSetInstruction { preset_id: entry.id, ..Default::default() }),
            ..Default::default()
        };
        self.resend_bindings(&mut packet);
        self.session.send_packet(&packet);
        let set = self.current_set.as_deref().cloned();
        self.activated(&entry, set, None);
    }

    /// Whether Geyser shows the view of the entity the player spectates. Changes of the camera are
    /// only remembered then, except for the field of view.
    pub(crate) fn is_spectator_view_active(&self) -> bool {
        self.spectating && !self.spectating_overridden && !self.is_animation_playing()
    }

    /// Goes back to first person, and clears that a few ticks later to give the player their
    /// perspectives back. The client ignores a clear right after a set (1.26.70).
    fn hand_back(&mut self, mut packet: CameraInstructionPacket) {
        packet.set_instruction =
            Some(CameraSetInstruction { preset_id: FIRST_PERSON, default_preset: Some(true), ..Default::default() });
        self.send(packet);

        let activation = self.activations;
        self.session.schedule_in_event_loop(CLEAR_DELAY, move |session| {
            let camera = session.camera_view();
            // The clear would undo a camera that was asked for in the meantime
            if activation != camera.activations || camera.is_spectator_view_active() {
                return;
            }
            session.send_packet(&CameraInstructionPacket { clear: Some(true), ..Default::default() });
            if let Some(fov) = camera.fov {
                session.send_packet(&CameraInstructionPacket {
                    fov_instruction: Some(fov_instruction(fov, None)),
                    ..Default::default()
                });
            }
        });
    }

    fn current_entry(&self) -> Option<&Arc<PresetEntry>> {
        self.presets.get(self.preset.as_ref()?)
    }

    fn set_current(&mut self, set: Option<CameraSet>) {
        self.current_set = set.map(Box::new);
        self.set_number = self.set_number.wrapping_add(1);
    }

    fn target_instruction(&self) -> Option<CameraTargetInstruction> {
        self.look_at.as_ref().map(|entity| CameraTargetInstruction {
            target_center_offset: self.look_at_offset,
            unique_entity_id: entity.id(self.session),
        })
    }

    fn attach_instruction(&self) -> Option<CameraAttachToEntityInstruction> {
        let entity = self.attached.as_ref()?;
        Some(CameraAttachToEntityInstruction { unique_entity_id: entity.id(self.session) })
    }

    /// Adds the entities to a set, so that the new camera has them as well
    fn resend_bindings(&mut self, packet: &mut CameraInstructionPacket) {
        packet.target_instruction = self.target_instruction();
        packet.attach_instruction = self.attach_instruction();
        self.target_sent |= packet.target_instruction.is_some();
        self.attach_sent |= packet.attach_instruction.is_some();
    }

    /// Whether the active preset may still have an entity from an earlier camera
    fn is_stale(&self, entry: &PresetEntry) -> bool {
        (entry.is_free() && self.target_sent && self.look_at.is_none())
            || (entry.follows() && self.attach_sent && self.attached.is_none())
    }

    /// Waits until the client applied the camera packets before this.
    ///
    /// It answers the latency packet while it handles packets, builds its next input in the next
    /// game update, and handles what is sent after that one after the camera of that update moved
    /// (1.26.70).
    fn after_client_switched(&mut self, task: AfterSwitch) {
        // Takes its turn between the inputs that came before the answer and the next one
        self.session.send_network_latency_stack_packet(CAMERA_SWITCH_TIMESTAMP, true, move |session| {
            session.camera_view().after_next_input.push(task);
        });
    }

    pub(crate) fn on_player_auth_input(&mut self) {
        for task in std::mem::take(&mut self.after_next_input) {
            match task {
                AfterSwitch::Target { set_number, remove_first } => self.target_after_ease(set_number, remove_first),
                AfterSwitch::DropStaleBinding(entry) => self.drop_stale_binding(&entry),
            }
        }
    }

    /// Sends the target of an eased set. A target that an earlier camera left on the preset is
    /// removed first, and the camera only moves once the client applied that.
    fn target_after_ease(&mut self, set_number: u32, remove_first: bool) {
        if set_number != self.set_number || self.is_spectator_view_active() || self.look_at.is_none() {
            return;
        }
        if remove_first {
            self.send(CameraInstructionPacket { remove_target: Some(true), ..Default::default() });
            self.after_client_switched(AfterSwitch::Target { set_number, remove_first: false });
            return;
        }
        self.send(CameraInstructionPacket { target_instruction: self.target_instruction(), ..Default::default() });
    }

    fn drop_stale_binding(&mut self, entry: &PresetEntry) {
        if self.shown_preset().as_ref() != Some(entry.identifier()) || !self.is_stale(entry) {
            return;
        }
        let release = Some(true);
        self.send(if entry.is_free() {
            CameraInstructionPacket { remove_target: release, ..Default::default() }
        } else {
            CameraInstructionPacket { detach_from_entity: release, ..Default::default() }
        });
    }

    /// Remembers a preset that was sent. `shown` is the one the client showed before.
    fn activated(&mut self, entry: &Arc<PresetEntry>, set: Option<CameraSet>, shown: Option<Identifier>) {
        self.preset = Some(entry.identifier().clone());
        self.set_current(set);
        self.activations = self.activations.wrapping_add(1);
        // A removal in the same tick as the switch still reaches the camera before it. A set of the
        // preset that is shown, such as one every tick, finds it as it was left.
        if shown.as_ref() != Some(entry.identifier()) && self.is_stale(entry) {
            self.after_client_switched(AfterSwitch::DropStaleBinding(entry.clone()));
        }
        self.update_control_scheme();
    }

    /// `None` if the client shows none of the presets of extensions
    fn shown_preset(&self) -> Option<Identifier> {
        self.preset.clone().filter(|_| !self.is_spectator_view_active())
    }

    /// Sends a change of the camera. While the spectator view shows, only the field of view is
    /// sent, as that doesn't move the camera.
    fn send(&self, mut packet: CameraInstructionPacket) {
        if self.is_spectator_view_active() {
            // A clear also resets the field of view
            let resets_fov = packet.clear == Some(true) && self.fov.is_some();
            let fov_instruction = if resets_fov { Some(own_fov()) } else { packet.fov_instruction };
            if fov_instruction.is_none() {
                return;
            }
            packet = CameraInstructionPacket { fov_instruction, ..Default::default() };
        }
        if packet.remove_target == Some(true) {
            // The client ignores this in the same batch as a teleport of the player, and Java
            // servers send one right before spectating starts. So it also gets a batch of its own.
            self.session
                .send_packet_immediately(&CameraInstructionPacket { remove_target: Some(true), ..Default::default() });
        }
        self.session.send_packet(&packet);
    }

    /// Sends the control scheme that was asked for, or else that of the preset, if the client has
    /// another one
    fn update_control_scheme(&mut self) {
        let of_preset = || self.current_entry().map(|entry| entry.control_scheme());
        let scheme = self.control_scheme.or_else(of_preset).unwrap_or_default();
        if scheme == self.sent_control_scheme || self.is_spectator_view_active() {
            return;
        }
        self.sent_control_scheme = scheme;
        self.session.send_packet(&ClientboundControlSchemeSetPacket { scheme: to_scheme(scheme) });
    }

    /// Sends the offsets of the set, or those of the preset if an earlier set replaced them
    fn apply_offsets(&mut self, instruction: &mut CameraSetInstruction, entry: &PresetEntry, set: &CameraSet) {
        let has_offsets = set.view_offset().is_some() || set.entity_offset().is_some();
        let had_offsets = self.offset_overrides.remove(entry.identifier());
        if has_offsets {
            self.offset_overrides.insert(entry.identifier().clone());
        }
        if has_offsets || had_offsets {
            let view_offset = set.view_offset().or(entry.data.view_offset).unwrap_or_default();
            let entity_offset = set.entity_offset().or(entry.data.entity_offset).unwrap_or_default();
            instruction.view_offset = Some(to_vector2(view_offset));
            instruction.entity_offset = Some(to_vector(entity_offset));
        }
    }
}

fn ease_data((ease_type, time): (CameraEaseType, f32)) -> CameraEaseData {
    CameraEaseData { ease_type: to_ease(ease_type), time }
}

fn fov_instruction(fov: f32, ease: Option<(CameraEaseType, f32)>) -> CameraFovInstruction {
    let (ease_type, ease_time) = ease.unwrap_or_default();
    CameraFovInstruction { fov, ease_time, ease_type: to_ease(ease_type), clear: false }
}

/// Goes back to the field of view of the player
fn own_fov() -> CameraFovInstruction {
    CameraFovInstruction { clear: true, ..Default::default() }
}

/// Where the client has a place in the world
fn seen_position(session: &GeyserSession, at: geyserite_api::Vector3f) -> Vector3f {
    crate::origin::seen_position(session, Vec3f::new(at.x, at.y, at.z)).into()
}

fn spline_instruction(session: &GeyserSession, animation: &CameraAnimation) -> CameraSplineInstruction {
    use bedrock_protocol_rs::packet::CameraSplineType as BedrockSplineType;

    CameraSplineInstruction {
        total_time: animation.duration_seconds(),
        spline_type: match animation.spline_type() {
            CameraSplineType::CatmullRom => BedrockSplineType::CatmullRom,
            CameraSplineType::Linear => BedrockSplineType::Linear,
        },
        curve: animation.points().iter().map(|at| seen_position(session, *at)).collect(),
        progress_key_frames: animation
            .progress_key_frames()
            .iter()
            .map(|frame| SplineProgressOption {
                value: frame.progress(),
                time: frame.time_seconds(),
                ease: to_ease(frame.ease_type()).into(),
            })
            .collect(),
        rotation_options: animation
            .rotation_key_frames()
            .iter()
            .map(|frame| SplineRotationOption {
                key_frame_values: Vector3f::new(-frame.pitch(), 180.0 - frame.yaw(), frame.roll()),
                key_frame_times: frame.time_seconds(),
                ease: to_ease(frame.ease_type()).into(),
            })
            .collect(),
        ..Default::default()
    }
}

/// The same direction with a pitch between -90 and 90. The client would cut off the rest of the
/// pitch (1.26.70), so an animation that ends turned over would end looking elsewhere.
fn upright(pitch: f32, yaw: f32) -> Vector2f {
    let wrapped = pitch - 360.0 * ((pitch + 180.0) / 360.0).floor();
    if wrapped > 90.0 {
        Vector2f::new(180.0 - wrapped, yaw + 180.0)
    } else if wrapped < -90.0 {
        Vector2f::new(-180.0 - wrapped, yaw + 180.0)
    } else {
        Vector2f::new(wrapped, yaw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_end_of_an_animation_looks_the_same_way_upright() {
        assert_eq!(upright(45.0, 5.0), Vector2f::new(45.0, 5.0));
        assert_eq!(upright(120.0, 30.0), Vector2f::new(60.0, 210.0));
        assert_eq!(upright(-100.0, 10.0), Vector2f::new(-80.0, 190.0));
        assert_eq!(upright(270.0, 5.0), Vector2f::new(-90.0, 5.0));
    }
}
