//! Base entity type
//!
//! Ported from: org/geysermc/geyser/entity/type/Entity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/Entity.java
//!
//! Uses composition instead of Java's inheritance. Each entity type
//! contains an EntityBase and implements the Entity trait.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::{Arc, LazyLock};

use bedrock_protocol_rs::types::{entity_data_id, EntityDataMap, EntityDataValue, EntityFlags};
use geyserite_api::GeyserEntityDefinition;
use once_cell::race::OnceBox;
use parking_lot::{Mutex, RwLock};
use uuid::Uuid;

use super::class::living::{ArmorStandEntity, LivingEntity};
use super::class::{AvatarEntity, EntityClass, TextDisplayEntity};
use super::EntityDefinition;
use crate::util::interner::{Interned, Interner};

pub use bedrock_protocol_rs::types::EntityFlag;

/// 3D vector for positions and velocities
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vec3f {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl From<(f32, f32, f32)> for Vec3f {
    fn from((x, y, z): (f32, f32, f32)) -> Self {
        Self { x, y, z }
    }
}

impl From<Vec3f> for (f32, f32, f32) {
    fn from(Vec3f { x, y, z }: Vec3f) -> Self {
        (x, y, z)
    }
}

impl From<Vec3f> for bedrock_protocol_rs::types::Vector3f {
    fn from(value: Vec3f) -> Self {
        Self::new(value.x, value.y, value.z)
    }
}

impl Vec3f {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn zero() -> Self {
        Self::default()
    }

    /// Convert to vek::Vec3<f32> for Bedrock protocol
    pub fn to_vek(&self) -> vek::Vec3<f32> {
        vek::Vec3::new(self.x, self.y, self.z)
    }

    /// Create from vek::Vec3<f32>
    pub fn from_vek(v: vek::Vec3<f32>) -> Self {
        Self::new(v.x, v.y, v.z)
    }

    /// Add another vector
    pub fn add(&self, other: Vec3f) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    /// Subtract another vector
    pub fn sub(&self, other: Vec3f) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    pub fn mul(&self, factor: f32) -> Self {
        Self::new(self.x * factor, self.y * factor, self.z * factor)
    }

    /// This part of the way to another point, with the last digits as in `GenericMath.lerp` of Java
    pub fn lerp(&self, target: Vec3f, part: f32) -> Self {
        let between = |from: f32, to: f32| (1.0 - part) * from + part * to;
        Self::new(between(self.x, target.x), between(self.y, target.y), between(self.z, target.z))
    }

    pub fn to_f64(&self) -> [f64; 3] {
        [self.x.into(), self.y.into(), self.z.into()]
    }

    pub fn up(&self, offset: f32) -> Self {
        Self::new(self.x, self.y + offset, self.z)
    }

    /// The block this position is in
    pub fn block(&self) -> (i32, i32, i32) {
        (self.x.floor() as i32, self.y.floor() as i32, self.z.floor() as i32)
    }

    pub fn down(&self, offset: f32) -> Self {
        Self::new(self.x, self.y - offset, self.z)
    }

    /// Distance squared to another point
    pub fn distance_squared(&self, other: Vec3f) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        dx * dx + dy * dy + dz * dz
    }
}

#[cfg(test)]
mod vec3f_tests {
    use super::Vec3f;

    #[test]
    fn test_distance_squared() {
        let a = Vec3f::new(0.0, 0.0, 0.0);
        let b = Vec3f::new(3.0, 0.0, 4.0);
        assert_eq!(a.distance_squared(b), 25.0);
    }

    #[test]
    fn test_distance_squared_matches_entity_position_sync_teleport_threshold() {
        // GeyserMC/Geyser's JavaEntityPositionSyncTranslator treats a sync farther than 64
        // blocks (distance-squared > 4096) as a teleport rather than an interpolated move.
        let a = Vec3f::new(0.0, 64.0, 0.0);
        let just_inside = Vec3f::new(64.0, 64.0, 0.0);
        let just_outside = Vec3f::new(64.01, 64.0, 0.0);

        assert!(a.distance_squared(just_inside) <= 4096.0);
        assert!(a.distance_squared(just_outside) > 4096.0);
    }
}

/// The position to use in an entity spawn packet.
///
/// Ported from: `Entity#spawnPosition(Vector3f)`.
///
/// Bedrock discards an actor added far outside the area it has loaded, and no later movement
/// brings it back, while Java's entity tracker can legitimately pair an entity at an outdated
/// position and correct it right afterwards (e.g. a player teleporting into view). If the spawn
/// position is farther from the local player than the client's loaded radius, clamp it to just
/// inside that radius, along the real direction, so Bedrock doesn't discard the entity outright -
/// the first later correction or movement then fixes the real position.
pub fn spawn_position(session: &crate::session::GeyserSession, packet_position: Vec3f) -> Vec3f {
    let mut radius = crate::util::square_to_circle(session.server_render_distance());
    if session.client_render_distance() > 0 {
        radius = radius.min(session.client_render_distance());
    }
    if !session.is_spawned() || radius < 2 {
        return packet_position;
    }

    let player_position = session.player_entity().position();
    let dx = packet_position.x - player_position.x;
    let dz = packet_position.z - player_position.z;
    let limit = (radius << 4) as f32;
    let distance_squared = dx * dx + dz * dz;
    if distance_squared <= limit * limit {
        return packet_position;
    }

    // A chunk inside the edge, along the real direction, so it lands in terrain the client has loaded.
    let scale = (limit - 16.0) / distance_squared.sqrt();
    Vec3f::new(player_position.x + dx * scale, packet_position.y, player_position.z + dz * scale)
}

type ParkedVehicle = Mutex<Option<Box<super::vehicle::VehicleController>>>;

/// Base entity data shared by all entity types
///
/// In Java, Entity is a class with inheritance. In Rust, we use
/// composition - each entity type contains an EntityBase.
pub struct EntityBase {
    /// Java entity ID (assigned by Java server)
    entity_id: AtomicI32,

    /// Geyser runtime entity ID (for Bedrock client)
    /// This is unique per session and generated by Geyser
    ///
    /// Only changes for a fishing hook that the client reeled in without asking the server, see
    /// `EntityCache::reassign_geyser_id`.
    geyser_id: AtomicU32,

    /// The lock is only held while values are copied. Nothing else may be called with it.
    state: RwLock<State>,

    /// Whether the entity is on the ground
    on_ground: AtomicBool,

    /// Whether the entity has been spawned on the Bedrock client
    valid: AtomicBool,

    /// Whether it was spawned and is ticked. Its class decides if that does anything.
    ticked: AtomicBool,

    /// Whether the custom name (or standard type name fallback) should always be visible,
    /// even when the Bedrock player isn't looking directly at the entity.
    ///
    /// Ported from: Java's `Entity.customNameVisible`, driven by the `CustomNameVisible`
    /// (Java metadata index 3) entity metadata.
    custom_name_visible: AtomicBool,

    /// Whether the entity is silent (no sounds)
    silent: AtomicBool,

    /// Whether the flags have been modified since last update
    flags_dirty: AtomicBool,

    /// Whether nametag is always shown (EntityDataTypes.NAMETAG_ALWAYS_SHOW)
    nametag_always_show: AtomicBool,

    /// Extra entity data for entity-specific metadata (COLOR, VARIANT, etc.)
    /// This is used for metadata that isn't tracked as a regular field.
    extra_entity_data: crate::entity::GeyserEntityDataManager,

    /// What is known about this vehicle while the player does not ride it
    parked_vehicle: OnceBox<ParkedVehicle>,
}

struct State {
    /// Entity UUID
    uuid: Uuid,

    /// Entity position in the world
    position: Vec3f,

    /// Entity motion/velocity
    motion: Vec3f,

    /// Rotation: yaw (horizontal rotation)
    yaw: f32,

    /// Rotation: pitch (vertical rotation)
    pitch: f32,

    /// Rotation: head yaw (where the head is looking)
    head_yaw: f32,

    /// Bedrock entity flags, one bit each
    flags: EntityFlags,

    /// Entity scale (EntityDataTypes.SCALE = 38)
    scale: f32,
    attribute_scale: f32,

    /// Entity bounding box width (EntityDataTypes.WIDTH = 53)
    bounding_box_width: f32,

    /// Entity bounding box height (EntityDataTypes.HEIGHT = 54)
    bounding_box_height: f32,

    /// How much higher the position of the entity is on Bedrock
    offset: f32,

    /// Air supply (EntityDataTypes.AIR_SUPPLY = 7)
    air_supply: i16,

    /// Maximum air supply (EntityDataTypes.AIR_SUPPLY_MAX = 42)
    air_supply_max: i16,

    /// Freezing effect strength 0.0-1.0 (EntityDataTypes.FREEZING_EFFECT_STRENGTH = 120)
    freezing_effect_strength: f32,

    /// `None` without any name
    names: Option<Interned<Names>>,

    rare: Option<Box<Rare>>,
}

/// Where an entity is after [`EntityBase::move_by`]
pub struct Moved {
    pub position: Vec3f,
    /// See [`EntityBase::offset`]
    pub offset: f32,
    /// See [`EntityBase::bedrock_rotation`]
    pub previous_rotation: Vec3f,
}

/// Everybody who sees an entity knows it by the same names.
#[derive(Default, Clone, PartialEq, Eq, Hash)]
struct Names {
    /// Entity nametag (display name)
    ///
    /// The final, already-team-styled string sent to the Bedrock client as
    /// `EntityDataTypes.NAME`. Do not set this directly - go through the `Entity` trait's
    /// `apply_nametag`/`set_custom_name`/`set_custom_name_visible`/`update_nametag` methods,
    /// which apply team styling and fall back to the entity's standard display name correctly.
    /// Matches the same "do not call this setter directly" warning on Java's `Entity.nametag`.
    nametag: Box<str>,

    /// The entity's custom name (`EntityDataTypes.CUSTOM_NAME`/Java's `customName` field), if any.
    ///
    /// Ported from: Java's `Entity.customName`. `None` means no custom name has been set (the
    /// entity's standard type name is used as a fallback wherever custom names would go).
    custom_name: Option<Box<str>>,
}

static NAMES: LazyLock<Interner<Names>> = LazyLock::new(Interner::default);

/// What most entities don't have
#[derive(Default)]
struct Rare {
    /// The offset an extension wants instead
    offset_override: Option<f32>,

    /// What it is shown as, if that isn't the usual entity
    bedrock_definition: Option<Arc<dyn GeyserEntityDefinition>>,

    /// Vehicle this entity is riding (Geyser entity ID)
    /// Set when entity mounts another entity.
    vehicle: Option<u64>,

    /// List of passengers riding this entity (Geyser entity IDs)
    /// Tracked for proper dismount handling - we need to know previous passengers
    /// to send EntityLinkType::Remove when they dismount.
    passengers: Box<[u64]>,

    /// Bedrock runtime ID of this mob's current leash holder, if it has one. Java's
    /// `MobEntity.leashHolderBedrockId` is updated by the set-entity-link translator and consulted by
    /// base entity interactions.
    leash_holder_bedrock_id: Option<i64>,
}

impl State {
    /// How much higher the position of the entity is on Bedrock
    fn offset(&self) -> f32 {
        self.rare.as_ref().and_then(|rare| rare.offset_override).unwrap_or(self.offset)
    }

    fn change_names(&mut self, change: impl FnOnce(&mut Names)) {
        let mut names = self.names.as_deref().cloned().unwrap_or_default();
        change(&mut names);
        self.names = (names != Names::default()).then(|| NAMES.intern(names));
    }

    /// Changes something that most entities don't have. Nothing is allocated to store a default value.
    fn change_rare(&mut self, is_default: bool, change: impl FnOnce(&mut Rare)) {
        if !is_default || self.rare.is_some() {
            change(self.rare.get_or_insert_with(Box::default));
        }
    }
}

impl std::fmt::Debug for EntityBase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (uuid, position) = {
            let state = self.state.read();
            (state.uuid, state.position)
        };
        f.debug_struct("EntityBase")
            .field("entity_id", &self.entity_id.load(Ordering::Relaxed))
            .field("geyser_id", &self.geyser_id.load(Ordering::Relaxed))
            .field("uuid", &uuid)
            .field("position", &position)
            .finish_non_exhaustive()
    }
}

/// The flags of every new entity. Ported from: `Entity.initializeMetadata()`
fn default_flags() -> EntityFlags {
    EntityFlags::from([
        EntityFlag::HasCollision,
        EntityFlag::HasGravity,
        EntityFlag::CanShowName,
        EntityFlag::CanClimb,
        EntityFlag::HiddenWhenInvisible,
        // The server sends all sounds
        EntityFlag::Silent,
    ])
}

const DEFAULT_SCALE: f32 = 1.0;
/// The bounding box of a player
const DEFAULT_WIDTH: f32 = 0.6;
const DEFAULT_HEIGHT: f32 = 1.8;
/// 15 seconds
const DEFAULT_AIR_SUPPLY: i16 = 300;

/// The session counts them, so there are never that many.
pub(crate) fn short_id(geyser_id: u64) -> u32 {
    u32::try_from(geyser_id).expect("a session has less than four billion entities")
}

impl EntityBase {
    /// Create a new entity base with the given Geyser ID
    ///
    /// Ported from: Entity.initializeMetadata() in Java Geyser
    /// Sets default flags that most entities have, marking them dirty for sending to client.
    pub fn new(geyser_id: u64) -> Self {
        Self {
            entity_id: AtomicI32::new(0),
            geyser_id: AtomicU32::new(short_id(geyser_id)),
            state: RwLock::new(State {
                uuid: Uuid::nil(),
                position: Vec3f::zero(),
                motion: Vec3f::zero(),
                yaw: 0.0,
                pitch: 0.0,
                head_yaw: 0.0,
                flags: default_flags(),
                scale: DEFAULT_SCALE,
                attribute_scale: DEFAULT_SCALE,
                bounding_box_width: DEFAULT_WIDTH,
                bounding_box_height: DEFAULT_HEIGHT,
                offset: 0.0,
                air_supply: DEFAULT_AIR_SUPPLY,
                air_supply_max: DEFAULT_AIR_SUPPLY,
                freezing_effect_strength: 0.0,
                names: None,
                rare: None,
            }),
            on_ground: AtomicBool::new(false),
            valid: AtomicBool::new(false),
            ticked: AtomicBool::new(false),
            custom_name_visible: AtomicBool::new(false),
            silent: AtomicBool::new(false),
            // Mark flags as dirty since we just set initial values
            flags_dirty: AtomicBool::new(true),
            nametag_always_show: AtomicBool::new(false),
            extra_entity_data: crate::entity::GeyserEntityDataManager::new(),
            parked_vehicle: OnceBox::new(),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let base = Self::new(geyser_id);
        base.state.write().position = position;
        base
    }

    // Getters

    pub fn entity_id(&self) -> i32 {
        self.entity_id.load(Ordering::Acquire)
    }

    pub fn geyser_id(&self) -> u64 {
        self.geyser_id.load(Ordering::Acquire).into()
    }

    /// Reassigns this entity's Geyser/Bedrock runtime id.
    ///
    /// Only used for a fishing hook the Bedrock client reeled in on its own without server
    /// confirmation - see `EntityCache::reassign_geyser_id`. Never called for any other entity.
    pub(crate) fn set_geyser_id(&self, new_id: u64) {
        self.geyser_id.store(short_id(new_id), Ordering::Release);
    }

    pub fn uuid(&self) -> Uuid {
        self.state.read().uuid
    }

    pub fn position(&self) -> Vec3f {
        self.state.read().position
    }

    pub fn motion(&self) -> Vec3f {
        self.state.read().motion
    }

    pub fn yaw(&self) -> f32 {
        self.state.read().yaw
    }

    pub fn pitch(&self) -> f32 {
        self.state.read().pitch
    }

    pub fn head_yaw(&self) -> f32 {
        self.state.read().head_yaw
    }

    pub fn is_on_ground(&self) -> bool {
        self.on_ground.load(Ordering::Acquire)
    }

    pub fn is_valid(&self) -> bool {
        self.valid.load(Ordering::Acquire)
    }

    pub(crate) fn is_ticked(&self) -> bool {
        self.ticked.load(Ordering::Acquire)
    }

    pub(crate) fn set_ticked(&self, ticked: bool) {
        self.ticked.store(ticked, Ordering::Release);
    }

    pub fn nametag(&self) -> String {
        self.state.read().names.as_ref().map(|names| names.nametag.to_string()).unwrap_or_default()
    }

    /// Get the entity's custom name, if any.
    ///
    /// Ported from: Java's `Entity.customName` field (there is no direct getter in Java -
    /// callers go through `getDisplayName()`/the `Entity` trait's `display_name()`).
    pub fn custom_name(&self) -> Option<String> {
        self.state.read().names.as_ref()?.custom_name.as_deref().map(str::to_string)
    }

    /// Whether the custom name (or standard type name fallback) should always be shown.
    ///
    /// Ported from: Java's `Entity.customNameVisible` field.
    pub fn custom_name_visible(&self) -> bool {
        self.custom_name_visible.load(Ordering::Acquire)
    }

    pub fn is_silent(&self) -> bool {
        self.silent.load(Ordering::Acquire)
    }

    /// Get the vehicle this entity is riding (Geyser ID)
    pub fn vehicle(&self) -> Option<u64> {
        self.state.read().rare.as_ref()?.vehicle
    }

    /// Set the vehicle this entity is riding
    pub fn set_vehicle(&self, vehicle_id: Option<u64>) {
        self.state.write().change_rare(vehicle_id.is_none(), |rare| rare.vehicle = vehicle_id);
    }

    /// Only for entities that can be ridden, as all others have no space for it
    pub fn parked_vehicle(&self) -> &ParkedVehicle {
        self.parked_vehicle.get_or_init(Box::default)
    }

    pub fn shift_parked_vehicle(&self, by: crate::origin::Shift) {
        let Some(parked) = self.parked_vehicle.get() else { return };
        if let Some(vehicle) = parked.lock().as_mut() {
            vehicle.shift(by);
        }
    }

    /// Get this mob's Bedrock leash-holder runtime ID (`-1` when absent).
    pub fn leash_holder_bedrock_id(&self) -> i64 {
        self.state.read().rare.as_ref().and_then(|rare| rare.leash_holder_bedrock_id).unwrap_or(-1)
    }

    /// Update this mob's Bedrock leash-holder runtime ID.
    pub fn set_leash_holder_bedrock_id(&self, holder_id: i64) {
        let holder_id = Some(holder_id).filter(|holder_id| *holder_id != -1);
        self.state.write().change_rare(holder_id.is_none(), |rare| rare.leash_holder_bedrock_id = holder_id);
    }

    /// Get the list of passengers riding this entity (Geyser IDs)
    pub fn passengers(&self) -> Vec<u64> {
        self.state.read().rare.as_ref().map(|rare| rare.passengers.to_vec()).unwrap_or_default()
    }

    /// Set the list of passengers riding this entity
    pub fn set_passengers(&self, passengers: Vec<u64>) {
        self.state.write().change_rare(passengers.is_empty(), |rare| rare.passengers = passengers.into());
    }

    // Setters

    pub fn set_entity_id(&self, id: i32) {
        self.entity_id.store(id, Ordering::Release);
    }

    pub fn set_uuid(&self, uuid: Uuid) {
        self.state.write().uuid = uuid;
    }

    pub fn set_position(&self, position: Vec3f) {
        self.state.write().position = position;
    }

    pub fn set_motion(&self, motion: Vec3f) {
        self.state.write().motion = motion;
    }

    pub fn set_yaw(&self, yaw: f32) {
        self.state.write().yaw = yaw;
    }

    pub fn set_pitch(&self, pitch: f32) {
        self.state.write().pitch = pitch;
    }

    pub fn set_head_yaw(&self, head_yaw: f32) {
        self.state.write().head_yaw = head_yaw;
    }

    pub fn set_on_ground(&self, on_ground: bool) {
        self.on_ground.store(on_ground, Ordering::Release);
    }

    pub fn set_valid(&self, valid: bool) {
        self.valid.store(valid, Ordering::Release);
    }

    pub fn set_nametag(&self, nametag: String) {
        self.state.write().change_names(|names| names.nametag = nametag.into());
    }

    /// Set the raw custom name value.
    ///
    /// Low-level setter - does not recompute the nametag or apply team styling. Prefer the
    /// `Entity` trait's `set_custom_name()`, which ports Java's `Entity.setCustomName()` and
    /// calls this internally.
    pub fn set_custom_name_raw(&self, custom_name: Option<String>) {
        self.state.write().change_names(|names| names.custom_name = custom_name.map(String::into_boxed_str));
    }

    /// Set the raw custom-name-visible flag.
    ///
    /// Low-level setter - does not recompute the nametag or send `NAMETAG_ALWAYS_SHOW`. Prefer
    /// the `Entity` trait's `set_custom_name_visible()`, which ports Java's
    /// `Entity.setCustomNameVisible()` and calls this internally.
    pub fn set_custom_name_visible_raw(&self, visible: bool) {
        self.custom_name_visible.store(visible, Ordering::Release);
    }

    pub fn set_silent(&self, silent: bool) {
        self.silent.store(silent, Ordering::Release);
    }

    // --- New metadata getters/setters ---

    /// Get entity scale
    pub fn scale(&self) -> f32 {
        self.state.read().scale
    }

    /// The size of this kind of entity, like that of a small armor stand
    pub fn set_scale(&self, scale: f32) {
        self.state.write().scale = scale;
        self.apply_scale();
    }

    /// The size the server gave this entity, on top of [`Self::set_scale`]
    pub fn set_attribute_scale(&self, scale: f32) {
        self.state.write().attribute_scale = scale;
        self.apply_scale();
    }

    pub fn attribute_scale(&self) -> f32 {
        self.state.read().attribute_scale
    }

    pub fn total_scale(&self) -> f32 {
        let state = self.state.read();
        state.scale * state.attribute_scale
    }

    fn apply_scale(&self) {
        self.set_entity_data(entity_data_id::SCALE, EntityDataValue::Float(self.total_scale()));
    }

    /// Get bounding box width
    pub fn bounding_box_width(&self) -> f32 {
        self.state.read().bounding_box_width
    }

    /// Set bounding box width
    pub fn set_bounding_box_width(&self, width: f32) {
        self.state.write().bounding_box_width = width;
        self.set_entity_data(entity_data_id::WIDTH, EntityDataValue::Float(width));
    }

    /// Get bounding box height
    pub fn bounding_box_height(&self) -> f32 {
        self.state.read().bounding_box_height
    }

    /// Set bounding box height
    pub fn set_bounding_box_height(&self, height: f32) {
        self.state.write().bounding_box_height = height;
        self.set_entity_data(entity_data_id::HEIGHT, EntityDataValue::Float(height));
    }

    pub fn offset(&self) -> f32 {
        self.state.read().offset()
    }

    pub fn offset_override(&self) -> Option<f32> {
        self.state.read().rare.as_ref()?.offset_override
    }

    pub fn set_offset_override(&self, offset: Option<f32>) {
        self.state.write().change_rare(offset.is_none(), |rare| rare.offset_override = offset);
    }

    /// What it is shown as on Bedrock instead of what its type usually is
    pub fn bedrock_definition(&self) -> Option<Arc<dyn GeyserEntityDefinition>> {
        self.state.read().rare.as_ref()?.bedrock_definition.clone()
    }

    pub fn set_bedrock_definition(&self, definition: Option<Arc<dyn GeyserEntityDefinition>>) {
        self.state.write().change_rare(definition.is_none(), |rare| rare.bedrock_definition = definition);
    }

    pub fn set_offset(&self, offset: f32) {
        self.state.write().offset = offset;
    }

    /// Get current air supply
    pub fn air_supply(&self) -> i16 {
        self.state.read().air_supply
    }

    /// Set air supply
    pub fn set_air_supply(&self, air: i32) {
        let air = {
            let mut state = self.state.write();
            state.air_supply = crate::util::math::clamp(air, 0, state.air_supply_max.into()) as i16;
            state.air_supply
        };
        self.set_entity_data(entity_data_id::AIR_SUPPLY, EntityDataValue::Short(air));
    }

    /// Get maximum air supply
    pub fn air_supply_max(&self) -> i16 {
        self.state.read().air_supply_max
    }

    /// Set maximum air supply
    pub fn set_air_supply_max(&self, max_air: i16) {
        self.state.write().air_supply_max = max_air;
        self.set_entity_data(entity_data_id::AIR_SUPPLY_MAX, EntityDataValue::Short(max_air));
    }

    /// Check if nametag is always shown
    pub fn is_nametag_always_show(&self) -> bool {
        self.nametag_always_show.load(Ordering::Acquire)
    }

    /// Set nametag always show
    pub fn set_nametag_always_show(&self, always_show: bool) {
        self.nametag_always_show.store(always_show, Ordering::Release);
        self.set_entity_data(entity_data_id::NAMETAG_ALWAYS_SHOW, EntityDataValue::Byte(i8::from(always_show)));
    }

    /// Get freezing effect strength (0.0-1.0)
    pub fn freezing_effect_strength(&self) -> f32 {
        self.state.read().freezing_effect_strength
    }

    /// Set freezing effect strength (0.0-1.0)
    pub fn set_freezing_effect_strength(&self, strength: f32) {
        let strength = strength.clamp(0.0, 1.0);
        self.state.write().freezing_effect_strength = strength;
        self.set_entity_data(entity_data_id::FREEZING_EFFECT_STRENGTH, EntityDataValue::Float(strength));
    }

    /// Whether there is metadata Bedrock was not told yet
    pub fn is_metadata_dirty(&self) -> bool {
        self.extra_entity_data.has_entries()
    }

    /// Set an entity data value
    ///
    /// This is used for entity-specific metadata that isn't tracked as a regular field.
    /// Common IDs: VARIANT (2), COLOR (3), MARK_VARIANT (43), etc.
    pub fn set_entity_data(&self, id: u32, value: EntityDataValue) {
        self.extra_entity_data.put(id, value);
    }

    pub fn forget_entity_data(&self, id: u32) {
        self.extra_entity_data.forget(id);
    }

    /// Get an entity data value
    pub fn get_entity_data(&self, id: u32) -> Option<EntityDataValue> {
        self.extra_entity_data.get(id)
    }

    /// Applies or clears an API metadata override for one of the supported
    /// custom-entity data fields. Server updates continue to be tracked while
    /// an override is active, so clearing it restores the newest server value.
    pub fn update_entity_data_override(
        &self,
        id: u32,
        value: Option<EntityDataValue>,
    ) -> Result<(), crate::entity::EntityDataManagerError> {
        // Without a value of its own it would keep that of the override
        if value.is_none() && self.extra_entity_data.own_value(id).is_none() {
            if let Some(default) = self.default_entity_data(id) {
                self.set_entity_data(id, default);
            }
        }
        self.extra_entity_data.update_override(id, value)
    }

    /// What every entity has without being told
    fn default_entity_data(&self, id: u32) -> Option<EntityDataValue> {
        match id {
            entity_data_id::SCALE => Some(EntityDataValue::Float(self.total_scale())),
            entity_data_id::WIDTH => Some(EntityDataValue::Float(self.bounding_box_width())),
            entity_data_id::HEIGHT => Some(EntityDataValue::Float(self.bounding_box_height())),
            entity_data_id::COLOR => Some(EntityDataValue::Byte(0)),
            _ => None,
        }
    }

    pub fn entity_data_value(&self, id: u32) -> Result<Option<EntityDataValue>, crate::entity::EntityDataManagerError> {
        Ok(self.extra_entity_data.value(id)?.or_else(|| self.default_entity_data(id)))
    }

    pub fn entity_data_override(
        &self,
        id: u32,
    ) -> Result<Option<EntityDataValue>, crate::entity::EntityDataManagerError> {
        self.extra_entity_data.override_value(id)
    }

    /// Installs the complete property definitions selected for this entity's
    /// Bedrock representation. The data manager keeps their defaults and
    /// validates subsequent updates against the registered value domains.
    pub fn register_entity_properties(&self, properties: Arc<[geyserite_api::EntityPropertyDescriptor]>) {
        self.extra_entity_data.register_properties(properties);
    }

    /// Updates one property selected during the entity-property lifecycle.
    /// Passing `None` restores the definition's exact default value.
    pub fn update_entity_property(
        &self,
        identifier: &geyserite_api::Identifier,
        value: Option<geyserite_api::EntityPropertyValue>,
    ) -> Result<(), crate::entity::EntityDataManagerError> {
        self.extra_entity_data.update_property(identifier, value)?;
        Ok(())
    }

    /// Updates several properties. If one of the updates is wrong, nothing changes.
    pub fn update_entity_properties(
        &self,
        updates: Vec<geyserite_api::EntityPropertyUpdate>,
    ) -> Result<(), crate::entity::EntityDataManagerError> {
        self.extra_entity_data.update_properties(updates)
    }

    pub fn entity_property_value(
        &self,
        identifier: &geyserite_api::Identifier,
    ) -> Option<geyserite_api::EntityPropertyValue> {
        self.extra_entity_data.property_value(identifier)
    }

    /// Drains the registered API property values that need to accompany the
    /// next Bedrock entity packet.
    pub fn drain_registered_entity_properties(
        &self,
    ) -> (Vec<bedrock_protocol_rs::packet::EntityIntProperty>, Vec<bedrock_protocol_rs::packet::EntityFloatProperty>)
    {
        self.extra_entity_data.drain_dirty_properties()
    }

    /// Set rotation (yaw, pitch, head_yaw)
    pub fn set_rotation(&self, yaw: f32, pitch: f32, head_yaw: f32) {
        let mut state = self.state.write();
        (state.yaw, state.pitch, state.head_yaw) = (yaw, pitch, head_yaw);
    }

    /// Moves and turns the entity, with one lock for everything that the packet about it needs
    pub fn move_by(&self, delta: Vec3f, yaw: f32, pitch: f32, head_yaw: f32) -> Moved {
        let mut state = self.state.write();
        let previous_rotation = Vec3f::new(state.pitch, state.yaw, state.head_yaw);
        state.position = state.position.add(delta);
        (state.yaw, state.pitch, state.head_yaw) = (yaw, pitch, head_yaw);
        Moved { position: state.position, offset: state.offset(), previous_rotation }
    }

    /// The position, and the rotation as [`Self::bedrock_rotation`] tells it
    pub fn position_and_rotation(&self) -> (Vec3f, Vec3f) {
        let state = self.state.read();
        (state.position, Vec3f::new(state.pitch, state.yaw, state.head_yaw))
    }

    /// Get Bedrock-format rotation vector (pitch, yaw, head_yaw)
    pub fn bedrock_rotation(&self) -> Vec3f {
        let state = self.state.read();
        Vec3f::new(state.pitch, state.yaw, state.head_yaw)
    }

    // ==================== Entity Flags ====================

    /// Set an entity flag. The flags are only sent to the client again if this changes something.
    ///
    /// Ported from: `Entity.setFlag()`
    pub fn set_flag(&self, flag: EntityFlag, value: bool) {
        if self.state.write().flags.set(flag, value) {
            self.flags_dirty.store(true, Ordering::Release);
        }
    }

    /// Get an entity flag value
    pub fn get_flag(&self, flag: EntityFlag) -> bool {
        self.state.read().flags.has(flag)
    }

    pub fn copy_flags(&self, other: &EntityBase) {
        // Not with the lock of this one, the other could be the same or wait for it
        let flags = other.flags();
        self.state.write().flags.extend(flags);
        self.flags_dirty.store(true, Ordering::Release);
    }

    pub fn flags(&self) -> EntityFlags {
        self.state.read().flags
    }

    /// Check if flags are dirty (need to be sent to client)
    pub fn flags_dirty(&self) -> bool {
        self.flags_dirty.load(Ordering::Acquire)
    }

    /// Sends the flags again with the next metadata, even if nothing changes them. For when the
    /// client can have a different idea of them.
    pub fn force_flag_update(&self) {
        self.flags_dirty.store(true, Ordering::Release);
    }

    /// Clear the flags dirty flag
    pub fn clear_flags_dirty(&self) {
        self.flags_dirty.store(false, Ordering::Release);
    }

    /// Set multiple flags from Java entity flags byte
    ///
    /// Java flags byte (metadata ID 0):
    /// - Bit 0: On fire
    /// - Bit 1: Crouching (sneaking)
    /// - Bit 2: Unused (previously riding)
    /// - Bit 3: Sprinting
    /// - Bit 4: Swimming
    /// - Bit 5: Invisible
    /// - Bit 6: Glowing
    /// - Bit 7: Elytra flying
    pub fn set_from_java_flags(&self, java_flags: i8) {
        self.set_flag(EntityFlag::OnFire, (java_flags & 0x01) != 0);
        self.set_flag(EntityFlag::Sneaking, (java_flags & 0x02) != 0);
        self.set_flag(EntityFlag::Sprinting, (java_flags & 0x08) != 0);
        self.set_flag(EntityFlag::Swimming, (java_flags & 0x10) != 0);
        self.set_flag(EntityFlag::Invisible, (java_flags & 0x20) != 0);
        // Glowing is handled differently in Bedrock - no direct equivalent
        self.set_flag(EntityFlag::Gliding, (java_flags & 0x80u8 as i8) != 0); // Elytra flying
    }

    /// Forgets all of them
    pub fn reset_flags(&self) {
        self.state.write().flags = EntityFlags::default();
        self.flags_dirty.store(true, Ordering::Release);
    }

    /// Everything there is to know about the entity, for the packet that spawns it.
    pub fn build_entity_data(&self) -> EntityDataMap {
        let mut data = EntityDataMap::new();
        for (id, value) in [
            (entity_data_id::AIR_SUPPLY, EntityDataValue::Short(self.air_supply())),
            (entity_data_id::SCALE, EntityDataValue::Float(self.total_scale())),
            (entity_data_id::AIR_SUPPLY_MAX, EntityDataValue::Short(self.air_supply_max())),
            (entity_data_id::WIDTH, EntityDataValue::Float(self.bounding_box_width())),
            (entity_data_id::HEIGHT, EntityDataValue::Float(self.bounding_box_height())),
        ] {
            data.entries.insert(id, value);
        }
        self.extra_entity_data.apply_all(&mut data);
        data.flags = self.flags();
        data
    }

    /// Tells these data once more with the next update, if the entity has them.
    pub fn repeat_entity_data(&self, ids: &[u32]) {
        self.extra_entity_data.repeat(ids);
    }

    /// Tells all properties once more, for when the client forgot the entity.
    pub fn repeat_entity_properties(&self) {
        self.extra_entity_data.repeat_properties();
    }

    /// Everything about the entity, for a packet after which the client knows all of it.
    pub fn take_entity_data(&self) -> EntityDataMap {
        self.extra_entity_data.mark_sent();
        self.flags_dirty.store(false, Ordering::Release);
        self.build_entity_data()
    }

    /// Takes the changes Bedrock was not told yet. Flags are always sent together, as the client
    /// takes a missing one as unset.
    ///
    /// Ported from: `Entity.updateBedrockMetadata()`
    pub fn take_changed_entity_data(&self) -> EntityDataMap {
        let mut data = EntityDataMap::new();
        self.extra_entity_data.apply(&mut data);
        if self.flags_dirty.swap(false, Ordering::AcqRel) {
            data.flags = self.flags();
        }
        data
    }

    /// Resets all entity data to that of a new entity. Players are spawned again after they were
    /// removed, without anything of what they had before.
    ///
    /// Ported from: `PlayerEntity.resetMetadata()`
    pub fn reset_entity_data(&self) {
        self.state.write().flags = default_flags();
        self.flags_dirty.store(true, Ordering::Release);
        self.extra_entity_data.reset_values();
        self.set_attribute_scale(DEFAULT_SCALE);
        self.set_scale(DEFAULT_SCALE);
        self.set_bounding_box_width(DEFAULT_WIDTH);
        self.set_bounding_box_height(DEFAULT_HEIGHT);
        self.set_air_supply_max(DEFAULT_AIR_SUPPLY);
        self.set_air_supply(DEFAULT_AIR_SUPPLY.into());
        self.set_freezing_effect_strength(0.0);
    }
}

/// The pieces of `GeyserSession` state needed by the nametag/custom-name/team-styling methods
/// on the `Entity` trait: the session locale (for translating the standard entity type name
/// fallback), the scoreboard (for team lookups and visibility rules), and the local session
/// player's own team identifier (their username - team visibility for `HideForOtherTeams`/
/// `HideForOwnTeam` is always evaluated from the local viewer's perspective, never the
/// displayed entity's).
///
/// Bundling these (rather than taking a full `&GeyserSession`) keeps the nametag/team-styling
/// logic unit-testable without constructing a session.
pub struct NametagContext<'a> {
    pub locale: &'a str,
    pub scoreboard: &'a crate::scoreboard::Scoreboard,
    pub viewer_identifier: Option<&'a str>,
    /// `geyser_id` of the entity the local session is currently spectating (Bedrock
    /// `ClientboundSetCameraPacket`-driven ride-along), if any.
    ///
    /// Ported from: Java's `session.getSpectatedEntity()`, consulted by
    /// `LivingEntity.setCustomName()`.
    pub spectated_geyser_id: Option<u64>,
}

/// Owned counterpart of `NametagContext`, for call sites (e.g. translators) that only have a
/// `&GeyserSession` and need to build a `NametagContext` borrowing from data (locale, viewer
/// username) that only exists as owned `String`s on that session.
pub struct OwnedNametagContext {
    locale: String,
    viewer_identifier: String,
    spectated_geyser_id: Option<u64>,
}

impl OwnedNametagContext {
    /// Captures the locale/viewer-identifier snapshot needed for nametag/team-styling
    /// computations from the given session.
    ///
    /// `session.username()` (the Bedrock-authenticated username, which matches the Java
    /// server-side username the session logs in as) is used as the viewer identifier - this
    /// is what Java's `session.getPlayerEntity().getUsername()` resolves to for the local
    /// session player, per `PlayerEntity.teamIdentifier()`.
    pub fn for_session(session: &crate::session::GeyserSession) -> Self {
        Self {
            locale: session.locale(),
            viewer_identifier: session.username(),
            spectated_geyser_id: session.spectated_entity().map(|entity| entity.geyser_id()),
        }
    }

    /// Borrow this snapshot (plus the session's scoreboard) as a `NametagContext`.
    pub fn as_context<'a>(&'a self, scoreboard: &'a crate::scoreboard::Scoreboard) -> NametagContext<'a> {
        NametagContext {
            locale: &self.locale,
            scoreboard,
            viewer_identifier: Some(&self.viewer_identifier),
            spectated_geyser_id: self.spectated_geyser_id,
        }
    }
}

/// Something that the session knows by an id. What it does depends on its class, see
/// [`EntityClass`].
pub trait Entity: Send + Sync {
    fn base(&self) -> &EntityBase;

    /// The behavior of the entity. [`Cx::new`] has everything its methods need.
    fn class(&self) -> &dyn EntityClass;

    /// What is known about the Java type of the entity
    fn definition(&self) -> &'static EntityDefinition;

    fn as_network_entity(&self) -> Option<&super::NetworkEntity> {
        None
    }

    /// This entity as a player other than the one of the session, if it is one
    fn as_player(&self) -> Option<&super::PlayerEntity> {
        None
    }

    fn as_player_arc(self: Arc<Self>) -> Option<Arc<super::PlayerEntity>> {
        None
    }

    /// The entity it is on Bedrock. Plugins can choose another one than that of vanilla.
    fn bedrock_definition(&self) -> Arc<dyn GeyserEntityDefinition> {
        super::network_entity::vanilla_definition(self.definition().identifier)
    }

    /// Get Java entity ID
    fn entity_id(&self) -> i32 {
        self.base().entity_id()
    }

    /// Get Geyser runtime entity ID
    fn geyser_id(&self) -> u64 {
        self.base().geyser_id()
    }

    fn uuid(&self) -> Uuid {
        self.base().uuid()
    }

    fn position(&self) -> Vec3f {
        self.base().position()
    }

    /// How much higher the position of this entity is on Bedrock, `Entity.getOffset()` in Java
    fn bedrock_offset(&self) -> f32 {
        self.bedrock_offset_from(self.base().offset())
    }

    /// The same for somebody who has [`EntityBase::offset`] already
    fn bedrock_offset_from(&self, offset: f32) -> f32 {
        let is_in_bed = self.class().find::<AvatarEntity>().is_some_and(AvatarEntity::is_in_bed);
        if is_in_bed && self.base().get_flag(EntityFlag::Sleeping) {
            0.2
        } else {
            offset
        }
    }

    /// The position on Bedrock
    fn bedrock_position(&self) -> Vec3f {
        self.bedrock_position_from(self.position(), self.base().offset())
    }

    /// The same for somebody who has the position and [`EntityBase::offset`] already
    fn bedrock_position_from(&self, position: Vec3f, offset: f32) -> Vec3f {
        position.up(self.bedrock_offset_from(offset))
    }

    /// Whether Bedrock has the entity
    fn is_valid(&self) -> bool {
        self.base().is_valid()
    }

    /// The flags for the player who looks through the eyes of this entity, and must not see its
    /// model.
    ///
    /// Ported from: `Entity.spectateHiddenFlags`
    fn spectate_hidden_flags(&self) -> EntityFlags {
        let mut flags = self.base().flags();
        flags.set(EntityFlag::Invisible, true);
        // Shulkers and spiders are partly shown although they're invisible
        flags.set(EntityFlag::RenderWhenInvisible, false);
        flags
    }

    fn java_entity_type(&self) -> super::JavaEntityType {
        self.definition().entity_type
    }

    /// Whether it has health and equipment
    fn is_living_entity(&self) -> bool {
        self.class().is::<LivingEntity>()
    }

    /// Get the team identifier for this entity
    ///
    /// Ported from: Java's Entity.teamIdentifier() method.
    /// For non-player entities, this is the UUID string.
    /// For players, this should be overridden to return the username.
    ///
    /// Returns None if the entity has no UUID (e.g., some special entities).
    /// Entities without a team identifier cannot appear in scoreboards.
    fn team_identifier(&self) -> Option<String> {
        // Default implementation: use UUID string (for non-player entities)
        let uuid = self.base().uuid();
        // Only return if UUID is not nil (all zeros)
        if uuid.is_nil() {
            None
        } else {
            Some(uuid.to_string())
        }
    }

    // ==================== Nametag / Custom Name / Team Styling ====================
    //
    // Ported from: org/geysermc/geyser/entity/type/Entity.java's displayName/nametag/team
    // system, as it stands after GeyserMC/Geyser@ca842a226 ("Improve nametag / custom name
    // display translation"). `Team`/`Scoreboard` come from
    // `crate::scoreboard` - see `NametagContext` below, which bundles the
    // three pieces of session state (locale, scoreboard, viewer identifier) these methods
    // need, without requiring a full `&GeyserSession` (which would make this logic much
    // harder to unit test in isolation).

    /// The entity's fallback display name when no custom name is set (e.g. "Ender Dragon").
    ///
    /// Ported from: Java's `Entity.standardDisplayName()`.
    fn standard_display_name(&self, locale: &str) -> String {
        crate::util::entity_utils::translated_entity_name(self.java_entity_type(), locale)
    }

    /// Returns the appropriate name to use for nametags: either the custom name, or (if
    /// `include_standard_name`) the standard type name fallback.
    ///
    /// Ported from: Java's `Entity.getDisplayName(boolean includeStandardName)`.
    /// `AvatarEntity` overrides this so that `PlayerEntity` always returns the player's
    /// username, regardless of `include_standard_name` - see `PlayerEntity`'s `Entity` impl.
    fn display_name(&self, include_standard_name: bool, locale: &str) -> Option<String> {
        if let Some(name) = self.base().custom_name() {
            return Some(name);
        }
        if include_standard_name {
            Some(self.standard_display_name(locale))
        } else {
            None
        }
    }

    /// Whether neither the team nor passengers hide the name
    ///
    /// Ported from: `ArmorStandEntity.updateNametag` and `Entity.updateNametag`
    fn nametag_is_always_visible(&self) -> bool {
        !self.is_living_entity() || self.class().is::<ArmorStandEntity>()
    }

    /// Called whenever the entity's nametag visibility changes (empty vs non-empty), so
    /// subclasses that track a separate "score" display (the below-name text) can hide/show it
    /// in lockstep. Only meaningful for `PlayerEntity`/`AvatarEntity`-like types.
    ///
    /// Ported from: Java's `Entity.scoreVisibility(boolean)` (no-op default, overridden in
    /// `AvatarEntity`).
    fn score_visibility(&self, _show: bool) {}

    /// Fallback nametag used when a `None` nametag reaches `apply_nametag` without team
    /// styling being applied (i.e. after a team reset). Returns `None` by default so the
    /// nametag becomes empty; `PlayerEntity` overrides this to fall back to the username.
    ///
    /// Ported from: Java's `PlayerEntity.setNametag()`: "nametag = null means reset, so reset
    /// it back to username".
    fn nametag_null_fallback(&self, _locale: &str) -> Option<String> {
        None
    }

    /// Whether this is the first name of all. Even an empty one is a change then.
    ///
    /// Ported from: `Entity.nametag`, which is null for the player of the session until then
    fn is_first_nametag(&self) -> bool {
        false
    }

    /// Shows the name. Text displays do that with another entity.
    ///
    /// Ported from: `Entity.setNameEntityData`
    fn set_name_entity_data(&self, nametag: &str) {
        if self.class().is::<TextDisplayEntity>() {
            return;
        }
        self.base().set_entity_data(entity_data_id::NAME, EntityDataValue::String(nametag.to_string()));
    }

    /// Ported from: `Entity.setNametagAlwaysShow`
    fn set_nametag_always_show(&self, value: bool) {
        if !self.class().is::<TextDisplayEntity>() {
            self.base().set_nametag_always_show(value);
        }
    }

    /// Sets the entity's custom name from the `CustomName` entity metadata (Java metadata
    /// index 2). `name` is `None` when the metadata clears the custom name.
    ///
    /// Ported from: Java's `Entity.setCustomName(EntityMetadata)`. `AvatarEntity` overrides
    /// this to no-op for `PlayerEntity` (a player's nametag is always their username) - see
    /// `PlayerEntity`'s `Entity` impl. `LivingEntity`/`ArmorStandEntity` override it to reset
    /// the nametag to empty afterwards when the entity currently has passengers (a living
    /// entity acting as a vehicle has its own name hidden) - see `is_living_entity()`
    /// and commit 3e9112967 ("Fix: hide living entity name when it is a vehicle (#6290)") - or
    /// when this entity is the one the local session is currently spectating, so its nametag
    /// doesn't float in the spectator's own first-person view (Geyser@fac896ef3).
    fn set_custom_name(&self, name: Option<String>, ctx: &NametagContext) {
        self.base().set_custom_name_raw(name.clone());
        let nametag = match name {
            Some(name) => Some(name),
            None => self.display_name(self.base().custom_name_visible(), ctx.locale),
        };
        self.apply_nametag(nametag, true, ctx);
        if !self.is_living_entity() {
            return;
        }
        let is_spectated = ctx.spectated_geyser_id == Some(self.geyser_id());
        let is_hidden_by_passengers = || {
            let has_team = || self.team_identifier().is_some_and(|name| ctx.scoreboard.team_for(&name).is_some());
            !self.nametag_is_always_visible() && !self.base().passengers().is_empty() && !has_team()
        };
        if is_spectated || is_hidden_by_passengers() {
            self.apply_nametag(Some(String::new()), false, ctx);
        }
    }

    /// Sets whether the custom name (or standard type name fallback) is always visible, from
    /// the `CustomNameVisible` entity metadata (Java metadata index 3).
    ///
    /// Ported from: Java's `Entity.setCustomNameVisible(BooleanEntityMetadata)`. `AvatarEntity`
    /// overrides this to no-op for `PlayerEntity`.
    fn set_custom_name_visible(&self, visible: bool, ctx: &NametagContext) {
        self.base().set_custom_name_visible_raw(visible);
        // We must show a nametag (either custom name, or entity type fallback), but we also
        // have to apply team styling if present.
        let nametag = self.display_name(visible, ctx.locale);
        self.apply_nametag(nametag, true, ctx);
        self.set_nametag_always_show(visible);
    }

    /// Sets the entity's nametag, applying team styling (a scoreboard team's prefix/suffix/
    /// color) when `apply_team_styling` is true and the entity is on a team.
    ///
    /// Ported from: Java's `Entity.setNametag(String, boolean)` (the second parameter was
    /// renamed `applyTeamStyling` - formerly `fromDisplayName` - by ca842a226, its behavior is
    /// unchanged).
    fn apply_nametag(&self, nametag: Option<String>, apply_team_styling: bool, ctx: &NametagContext) {
        // Ensure that the team format is used when the nametag changes.
        if nametag.is_some() && apply_team_styling {
            if let Some(identifier) = self.team_identifier() {
                if let Some(team) = ctx.scoreboard.team_for(&identifier) {
                    self.update_nametag(Some(team), ctx);
                    return;
                }
            }
        }

        let mut final_nametag = nametag;
        if final_nametag.is_none() && !apply_team_styling {
            final_nametag = self.nametag_null_fallback(ctx.locale);
        }
        let final_nametag = final_nametag.unwrap_or_default();

        let changed = self.is_first_nametag() || self.base().nametag() != final_nametag;
        self.base().set_nametag(final_nametag.clone());
        // We only update metadata if the value has changed.
        if !changed {
            return;
        }

        self.set_name_entity_data(&final_nametag);
        // If nametag (player with team) is hidden for the player, so should the score
        // (below-name text).
        self.score_visibility(!final_nametag.is_empty());
    }

    /// Sets the name again after the team or the passengers changed. The team of a living entity
    /// decides who sees it. Without a team it is hidden while something rides the entity.
    ///
    /// Ported from: `updateNametag(Team)` of `Entity`, `LivingEntity` and `ArmorStandEntity`
    fn update_nametag(&self, team: Option<&crate::scoreboard::Team>, ctx: &NametagContext) {
        let visible = if self.nametag_is_always_visible() {
            true
        } else if let Some(team) = team {
            team.is_visible_for(ctx.viewer_identifier.unwrap_or(""), ctx.scoreboard)
        } else {
            self.base().passengers().is_empty()
        };
        self.update_nametag_with_visibility(team, visible, ctx);
    }

    /// Ported from: Java's `Entity.updateNametag(Team, boolean)`. As of commit 3e9112967, the
    /// `!visible` check is unconditional (previously it only applied when `team` was present,
    /// which meant a vehicle's name was never actually hidden absent a scoreboard team).
    fn update_nametag_with_visibility(
        &self,
        team: Option<&crate::scoreboard::Team>,
        visible: bool,
        ctx: &NametagContext,
    ) {
        if !visible {
            // The name is not visible to the session player; clear name.
            self.apply_nametag(Some(String::new()), false, ctx);
            return;
        }
        if let Some(team) = team {
            // (Team) visibility is LivingEntity+, team display name is Entity+ - always
            // includes the standard-name fallback here, regardless of customNameVisible.
            let new_nametag = team.display_name(&self.display_name(true, ctx.locale).unwrap_or_default());
            self.apply_nametag(Some(new_nametag), false, ctx);
            return;
        }
        // The name might need to be reset: no more team!
        let fallback = self.display_name(self.base().custom_name_visible(), ctx.locale);
        self.apply_nametag(fallback, false, ctx);
    }
}

/// Refreshes `entity`'s nametag after its passenger list changes. The base `Entity.setPassengers`
/// (a plain field setter) never touches the nametag; only `LivingEntity`'s override does, since
/// `updateNametag` now factors in whether the entity currently has passengers (a living entity
/// acting as a vehicle has its own nametag hidden). No-ops for entity types that don't
/// participate in that behavior (`is_living_entity()`).
///
/// Ported from: Java's `LivingEntity.setPassengers(List<Entity>)`, added by commit 3e9112967
/// ("Fix: hide living entity name when it is a vehicle (#6290)"). Called from
/// `JavaSetPassengersTranslator` after updating the vehicle's passenger list.
pub fn refresh_nametag_after_passengers_change(session: &crate::session::GeyserSession, entity: &dyn Entity) {
    if !entity.is_living_entity() {
        return;
    }
    let owned_ctx = OwnedNametagContext::for_session(session);
    let scoreboard = session.scoreboard();
    let team = entity.team_identifier().and_then(|identifier| scoreboard.team_for(&identifier));
    entity.update_nametag(team.map(AsRef::as_ref), &owned_ctx.as_context(&scoreboard));
}

/// Sends the properties that changed since the last packet, if the client knows the entity.
///
/// Ported from: Java's `Entity.updateBedrockEntityProperties()`.
pub fn send_dirty_entity_properties(session: &crate::session::GeyserSession, entity: &dyn Entity) {
    use bedrock_protocol_rs::packet::{EntityProperties, SetEntityDataPacket};

    if !entity.is_valid() {
        return;
    }
    let (int_properties, float_properties) = entity.base().drain_registered_entity_properties();
    if !int_properties.is_empty() || !float_properties.is_empty() {
        session.send_packet(&SetEntityDataPacket {
            runtime_entity_id: entity.geyser_id(),
            metadata: EntityDataMap::new(),
            tick: 0,
            properties: EntityProperties { int_properties, float_properties },
        });
    }
}

/// Sends the entity data that changed since the last packet, if the client knows the entity.
///
/// Ported from: Java's `Entity.updateBedrockMetadata()`.
pub fn send_dirty_entity_data(session: &crate::session::GeyserSession, entity: &dyn Entity) {
    use bedrock_protocol_rs::packet::{EntityProperties, SetEntityDataPacket};

    if !entity.is_valid() {
        return;
    }
    let mut metadata = entity.base().take_changed_entity_data();
    // The camera is inside of an entity that is spectated in first person, so it stays hidden
    if !metadata.flags.is_empty()
        && session.spectate_mode() == crate::entity::spectate::SpectateMode::FirstPerson
        && session.spectated_entity().is_some_and(|spectated| spectated.geyser_id() == entity.geyser_id())
    {
        metadata.flags = entity.spectate_hidden_flags();
    }
    let (int_properties, float_properties) = entity.base().drain_registered_entity_properties();
    if !metadata.entries.is_empty()
        || !metadata.flags.is_empty()
        || !int_properties.is_empty()
        || !float_properties.is_empty()
    {
        let packet = SetEntityDataPacket {
            runtime_entity_id: entity.geyser_id(),
            metadata,
            tick: 0,
            properties: EntityProperties { int_properties, float_properties },
        };
        session.send_packet(&packet);
    }
}

/// Convert degrees to Bedrock's i8 rotation format (256 steps = 360°)
#[inline]
pub fn degrees_to_bedrock_rotation(degrees: f32) -> i8 {
    (degrees * 256.0 / 360.0) as i8
}

#[cfg(test)]
mod nametag_tests {
    //! Exercises the nametag/custom-name/team-styling infrastructure ported from
    //! GeyserMC/Geyser@ca842a226 ("Improve nametag / custom name display translation") -
    //! `Entity::apply_nametag`/`update_nametag`/`set_custom_name`/`set_custom_name_visible`
    //! and their interplay with `Scoreboard`/`Team`.

    use super::*;
    use crate::entity::class::Root;
    use crate::entity::{JavaEntityType, ENTITY_DEFINITIONS};
    use crate::scoreboard::Scoreboard;
    use crate::session::GeyserSession;
    use geyserite_protocol_java::packets::clientbound::NameTagVisibility;

    /// A minimal `Entity` implementation for exercising the nametag system in isolation,
    /// analogous to a generic mob entity (not a player, not an armor stand).
    struct TestEntity {
        base: EntityBase,
        class: Box<dyn EntityClass>,
        team_id: RwLock<Option<String>>,
    }

    impl TestEntity {
        fn new(geyser_id: u64) -> Self {
            Self {
                base: EntityBase::new(geyser_id),
                class: Box::new(Root),
                team_id: RwLock::new(Some("entity-1".to_string())),
            }
        }

        fn living(self) -> Self {
            Self { class: Box::<LivingEntity>::default(), ..self }
        }

        fn armor_stand(self) -> Self {
            Self { class: Box::<ArmorStandEntity>::default(), ..self }
        }
    }

    impl Entity for TestEntity {
        fn base(&self) -> &EntityBase {
            &self.base
        }

        fn class(&self) -> &dyn EntityClass {
            self.class.as_ref()
        }

        fn definition(&self) -> &'static EntityDefinition {
            ENTITY_DEFINITIONS.get(JavaEntityType::Bat).unwrap()
        }

        fn team_identifier(&self) -> Option<String> {
            self.team_id.read().clone()
        }
    }

    /// Teams with a prefix, a visibility and one or more members
    async fn scoreboard_with(teams: &[(&str, NameTagVisibility, &[&str])]) -> Scoreboard {
        let session = GeyserSession::for_test().await;
        let mut scoreboard = Scoreboard::default();
        for (name, (prefix, visibility, members)) in teams.iter().enumerate() {
            let members: Vec<_> = members.iter().map(ToString::to_string).collect();
            let prefix = format!("\"{prefix}\"");
            let name = name.to_string();
            scoreboard.register_new_team(&session, &name, &members, &prefix, "", Some(*visibility), None);
        }
        scoreboard
    }

    fn ctx<'a>(scoreboard: &'a Scoreboard, viewer: Option<&'a str>) -> NametagContext<'a> {
        NametagContext { locale: "en_US", scoreboard, viewer_identifier: viewer, spectated_geyser_id: None }
    }

    #[test]
    fn set_custom_name_with_no_team_sets_raw_nametag() {
        let entity = TestEntity::new(1);
        let scoreboard = Scoreboard::default();

        entity.set_custom_name(Some("Bob".to_string()), &ctx(&scoreboard, None));

        assert_eq!(entity.base().nametag(), "Bob");
        assert_eq!(entity.base().custom_name(), Some("Bob".to_string()));
    }

    /// Regression test: `LivingEntity.setCustomName()` (Geyser@fac896ef3) resets the nametag to
    /// empty when this entity is the local session's currently spectated entity, even with zero
    /// passengers - so the name doesn't float in the spectator's own first-person view.
    #[test]
    fn set_custom_name_resets_nametag_when_entity_is_spectated() {
        let entity = TestEntity::new(1).living();
        let scoreboard = Scoreboard::default();
        let spectating_ctx = NametagContext {
            locale: "en_US",
            scoreboard: &scoreboard,
            viewer_identifier: None,
            spectated_geyser_id: Some(1),
        };

        entity.set_custom_name(Some("Bob".to_string()), &spectating_ctx);

        assert_eq!(entity.base().nametag(), "");
        assert_eq!(entity.base().custom_name(), Some("Bob".to_string()));
    }

    /// A different entity being spectated must not clear this entity's nametag.
    #[test]
    fn set_custom_name_keeps_nametag_when_a_different_entity_is_spectated() {
        let entity = TestEntity::new(1).living();
        let scoreboard = Scoreboard::default();
        let spectating_ctx = NametagContext {
            locale: "en_US",
            scoreboard: &scoreboard,
            viewer_identifier: None,
            spectated_geyser_id: Some(2),
        };

        entity.set_custom_name(Some("Bob".to_string()), &spectating_ctx);

        assert_eq!(entity.base().nametag(), "Bob");
    }

    #[test]
    fn set_custom_name_none_with_visible_false_gives_empty_nametag() {
        // Matches Java: getDisplayName(customNameVisible) with customNameVisible == false and
        // no custom name returns null, so the nametag becomes empty - not the standard type
        // name. This was the exact bug ca842a226 fixed (previously any entity without a
        // custom name always got the standard type name as its nametag).
        let entity = TestEntity::new(1);
        let scoreboard = Scoreboard::default();

        entity.set_custom_name(None, &ctx(&scoreboard, None));

        assert_eq!(entity.base().nametag(), "");
        assert_eq!(entity.base().custom_name(), None);
    }

    #[test]
    fn custom_name_visible_with_no_custom_name_shows_standard_type_name() {
        let entity = TestEntity::new(1);
        let scoreboard = Scoreboard::default();

        entity.set_custom_name_visible(true, &ctx(&scoreboard, None));

        // No locale file is loaded in unit tests, so the translation key itself is returned.
        assert_eq!(entity.base().nametag(), "entity.minecraft.bat");
        assert!(entity.base().custom_name_visible());
        assert!(entity.base().is_nametag_always_show());
    }

    #[test]
    fn custom_name_visible_false_hides_standard_type_name_fallback() {
        let entity = TestEntity::new(1);
        let scoreboard = Scoreboard::default();

        entity.set_custom_name_visible(true, &ctx(&scoreboard, None));
        assert_eq!(entity.base().nametag(), "entity.minecraft.bat");

        entity.set_custom_name_visible(false, &ctx(&scoreboard, None));
        assert_eq!(entity.base().nametag(), "");
        assert!(!entity.base().is_nametag_always_show());
    }

    #[tokio::test]
    async fn set_custom_name_applies_team_styling_when_on_a_team() {
        let entity = TestEntity::new(1);
        let scoreboard = scoreboard_with(&[("[RED] ", NameTagVisibility::Always, &["entity-1"])]).await;

        entity.set_custom_name(Some("Bob".to_string()), &ctx(&scoreboard, None));

        // chatColor("") + prefix + reset + chatColor("") + name + reset + chatColor("") + suffix("")
        assert_eq!(entity.base().nametag(), "[RED] §rBob§r");
    }

    #[tokio::test]
    async fn living_entity_hides_nametag_when_team_visibility_says_hide_for_other_teams() {
        let entity = TestEntity::new(1).living();
        let scoreboard = scoreboard_with(&[
            ("", NameTagVisibility::HideForOtherTeams, &["entity-1"]),
            ("", NameTagVisibility::Always, &["Viewer"]),
        ])
        .await;
        // HideForOtherTeams only hides the name from viewers who are themselves on a
        // *different* team (Java: "Player must be in a team in order for
        // HIDE_FOR_OTHER_TEAMS to be triggered" - a viewer on no team at all still sees it).

        entity.set_custom_name(Some("Bob".to_string()), &ctx(&scoreboard, Some("Viewer")));

        assert_eq!(entity.base().nametag(), "");
    }

    #[tokio::test]
    async fn living_entity_shows_nametag_to_viewer_with_no_team_at_all() {
        let entity = TestEntity::new(1).living();
        let scoreboard = scoreboard_with(&[("", NameTagVisibility::HideForOtherTeams, &["entity-1"])]).await;

        // "Viewer" is not on any team - HideForOtherTeams does not apply to them.
        entity.set_custom_name(Some("Bob".to_string()), &ctx(&scoreboard, Some("Viewer")));

        assert_eq!(entity.base().nametag(), "§rBob§r");
    }

    #[tokio::test]
    async fn living_entity_shows_nametag_when_viewer_shares_the_team() {
        let entity = TestEntity::new(1).living();
        let scoreboard = scoreboard_with(&[("", NameTagVisibility::HideForOtherTeams, &["entity-1", "Viewer"])]).await;

        entity.set_custom_name(Some("Bob".to_string()), &ctx(&scoreboard, Some("Viewer")));

        assert_eq!(entity.base().nametag(), "§rBob§r");
    }

    #[tokio::test]
    async fn armor_stand_style_entity_ignores_team_visibility() {
        // Matches Java's ArmorStandEntity.updateNametag(Team): always visible regardless of
        // NameTagVisibility, unlike every other LivingEntity.
        let entity = TestEntity::new(1).armor_stand();
        let scoreboard = scoreboard_with(&[("", NameTagVisibility::Never, &["entity-1"])]).await;

        entity.set_custom_name(Some("Bob".to_string()), &ctx(&scoreboard, Some("Viewer")));

        assert_eq!(entity.base().nametag(), "§rBob§r");
    }

    #[tokio::test]
    async fn update_nametag_resets_to_standard_fallback_after_team_removed() {
        let entity = TestEntity::new(1);
        let scoreboard = scoreboard_with(&[("", NameTagVisibility::Always, &["entity-1"])]).await;
        entity.set_custom_name_visible(true, &ctx(&scoreboard, None));
        entity.set_custom_name(Some("Bob".to_string()), &ctx(&scoreboard, None));
        assert!(entity.base().nametag().contains("Bob"));

        // Team removed - Team.remove()/refreshAllEntities() calls updateNametag(null).
        entity.update_nametag(None, &ctx(&scoreboard, None));

        // customNameVisible is still true and the custom name is still set, so the nametag
        // falls back to the (styled) custom name, without team prefix/suffix.
        assert_eq!(entity.base().nametag(), "Bob");
    }

    #[test]
    fn apply_nametag_only_marks_dirty_when_value_changes() {
        let entity = TestEntity::new(1);
        let scoreboard = Scoreboard::default();

        entity.set_custom_name(Some("Bob".to_string()), &ctx(&scoreboard, None));
        assert!(entity.base().is_metadata_dirty());
        entity.base().take_entity_data();

        // Setting the exact same name again should not re-mark metadata dirty.
        entity.set_custom_name(Some("Bob".to_string()), &ctx(&scoreboard, None));
        assert!(!entity.base().is_metadata_dirty());
    }

    #[test]
    fn living_entity_with_passengers_hides_nametag_even_with_no_team() {
        let entity = TestEntity::new(1).living();
        let scoreboard = Scoreboard::default();
        entity.base().set_passengers(vec![99]);

        entity.set_custom_name(Some("Bob".to_string()), &ctx(&scoreboard, None));

        assert_eq!(entity.base().nametag(), "");
    }

    #[tokio::test]
    async fn the_team_decides_about_the_nametag_of_an_entity_with_passengers() {
        let entity = TestEntity::new(1).living();
        let scoreboard = scoreboard_with(&[("", NameTagVisibility::Always, &["entity-1"])]).await;
        entity.base().set_passengers(vec![99]);

        entity.set_custom_name(Some("Bob".to_string()), &ctx(&scoreboard, Some("Viewer")));

        assert_eq!(entity.base().nametag(), "§rBob§r");
    }

    #[test]
    fn armor_stands_with_passengers_keep_their_nametag() {
        let entity = TestEntity::new(1).armor_stand();
        let scoreboard = Scoreboard::default();
        entity.base().set_passengers(vec![99]);

        entity.set_custom_name(Some("apples are gud".to_string()), &ctx(&scoreboard, None));

        assert_eq!(entity.base().nametag(), "apples are gud");
    }

    #[test]
    fn armor_stand_style_entity_without_passengers_shows_nametag() {
        let entity = TestEntity::new(1).armor_stand();
        let scoreboard = Scoreboard::default();

        entity.set_custom_name(Some("apples are gud".to_string()), &ctx(&scoreboard, None));

        assert_eq!(entity.base().nametag(), "apples are gud");
    }

    #[test]
    fn update_nametag_after_dismount_shows_nametag_again() {
        let entity = TestEntity::new(1).living();
        let scoreboard = Scoreboard::default();
        entity.set_custom_name(Some("Bob".to_string()), &ctx(&scoreboard, None));
        assert_eq!(entity.base().nametag(), "Bob");

        entity.base().set_passengers(vec![99]);
        entity.update_nametag(None, &ctx(&scoreboard, None));
        assert_eq!(entity.base().nametag(), "");

        entity.base().set_passengers(vec![]);
        entity.update_nametag(None, &ctx(&scoreboard, None));
        assert_eq!(entity.base().nametag(), "Bob");
    }

    #[test]
    fn non_living_entity_ignores_passengers_for_nametag() {
        // Base (non-living, non-ArmorStand) Entity.updateNametag(Team) always passes
        // visible=true, regardless of passengers - only LivingEntity subtypes hide their name
        // when acting as a vehicle.
        let entity = TestEntity::new(1);
        let scoreboard = Scoreboard::default();
        entity.base().set_passengers(vec![99]);

        entity.set_custom_name(Some("Bob".to_string()), &ctx(&scoreboard, None));

        assert_eq!(entity.base().nametag(), "Bob");
    }
}
