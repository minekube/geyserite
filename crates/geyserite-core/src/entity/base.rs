//! Base entity type
//!
//! Ported from: org/geysermc/geyser/entity/type/Entity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/Entity.java
//!
//! Uses composition instead of Java's inheritance. Each entity type
//! contains an EntityBase and implements the Entity trait.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU64, Ordering};

use bedrock_protocol_rs::types::entity_data_id;
use parking_lot::RwLock;
use uuid::Uuid;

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
    Vec3f::new(
        player_position.x + dx * scale,
        packet_position.y,
        player_position.z + dz * scale,
    )
}

/// Bedrock entity flag indices
///
/// Based on ActorFlags enum in Bedrock protocol
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityFlag {
    OnFire = 0,
    Sneaking = 1,
    Riding = 2,
    Sprinting = 3,
    UsingItem = 4,
    Invisible = 5,
    Tempted = 6,
    InLove = 7,
    Saddled = 8,
    Powered = 9,
    Ignited = 10,
    Baby = 11,
    Converting = 12,
    Critical = 13,
    CanShowName = 14,
    AlwaysShowName = 15,
    NoAi = 16,
    Silent = 17,
    WallClimbing = 18,
    CanClimb = 19,
    CanSwim = 20,
    CanFly = 21,
    CanWalk = 22,
    Resting = 23,
    Sitting = 24,
    Angry = 25,
    Interested = 26,
    Charged = 27,
    Tamed = 28,
    Orphaned = 29,
    Leashed = 30,
    Sheared = 31,
    Gliding = 32,
    Elder = 33,
    Moving = 34,
    Breathing = 35,
    Chested = 36,
    Stackable = 37,
    ShowBottom = 38,
    Standing = 39,
    Shaking = 40,
    Idling = 41,
    Casting = 42,
    Charging = 43,
    WasdControlled = 44,
    CanPowerJump = 45,
    CanDash = 46,
    Lingering = 47,
    HasCollision = 48,
    HasGravity = 49,
    FireImmune = 50,
    Dancing = 51,
    Enchanted = 52,
    ReturnTrident = 53,
    ContainerIsPrivate = 54,
    IsTransforming = 55,
    DamageNearbyMobs = 56,
    Swimming = 57,
    Bribed = 58,
    IsPregnant = 59,
    LayingEgg = 60,
    PassengerCanPick = 61,
    TransitionSitting = 62,
    Eating = 63,
    // Flags 64+ are in the extended flags long
    LayingDown = 64,
    Sneezing = 65,
    Trusting = 66,
    Rolling = 67,
    Scared = 68,
    InScaffolding = 69,
    OverScaffolding = 70,
    DescendThroughBlock = 71,
    Blocking = 72,
    TransitionBlocking = 73,
    BlockedUsingShield = 74,
    BlockedUsingDamagedShield = 75,
    Sleeping = 76,
    WantsToWake = 77,
    TradeInterest = 78,
    DoorBreaker = 79,
    BreakingObstruction = 80,
    DoorOpener = 81,
    IsIllagerCaptain = 82,
    Stunned = 83,
    Roaring = 84,
    DelayedAttack = 85,
    IsAvoidingMobs = 86,
    IsAvoidingBlock = 87,
    FacingTargetToRangeAttack = 88,
    HiddenWhenInvisible = 89,
    IsInUi = 90,
    Stalking = 91,
    Emoting = 92,
    Celebrating = 93,
    Admiring = 94,
    CelebratingSpecial = 95,
    OutOfControl = 96,
    RamAttack = 97,
    PlayingDead = 98,
    InAscendableBlock = 99,
    OverDescendableBlock = 100,
    Croaking = 101,
    EatMob = 102,
    JumpGoalJump = 103,
    Emerging = 104,
    Sniffing = 105,
    Digging = 106,
    SonicBoom = 107,
    HasDashCooldown = 108,
    PushTowardsClosestSpace = 109,
    Scenting = 110,
    Rising = 111,
    FeelingHappy = 112,
    Searching = 113,
    Crawling = 114,
    // Flags 115-117 are reserved/unused
    BodyRotationBlocked = 118,
    RenderWhenInvisible = 119,
    // Flag 120 is reserved/unused
    Collidable = 121,
}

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
    /// Interior-mutable so a fishing hook can be reassigned to a fresh id after the Bedrock
    /// client reels it in on its own without server confirmation - see
    /// `EntityCache::reassign_geyser_id` and `CachedEntityWithType::respawn_if_retrieved_by_client`
    /// (ported from GeyserMC/Geyser@506f8b179). Every other entity never calls the setter, so
    /// this changes nothing for them.
    geyser_id: AtomicU64,

    /// Entity UUID
    uuid: RwLock<Uuid>,

    /// Entity position in the world
    position: RwLock<Vec3f>,

    /// Entity motion/velocity
    motion: RwLock<Vec3f>,

    /// Rotation: yaw (horizontal rotation)
    yaw: RwLock<f32>,

    /// Rotation: pitch (vertical rotation)
    pitch: RwLock<f32>,

    /// Rotation: head yaw (where the head is looking)
    head_yaw: RwLock<f32>,

    /// Whether the entity is on the ground
    on_ground: AtomicBool,

    /// Whether the entity has been spawned on the Bedrock client
    valid: AtomicBool,

    /// Entity nametag (display name)
    ///
    /// The final, already-team-styled string sent to the Bedrock client as
    /// `EntityDataTypes.NAME`. Do not set this directly - go through the `Entity` trait's
    /// `apply_nametag`/`set_custom_name`/`set_custom_name_visible`/`update_nametag` methods,
    /// which apply team styling and fall back to the entity's standard display name correctly.
    /// Matches the same "do not call this setter directly" warning on Java's `Entity.nametag`.
    nametag: RwLock<String>,

    /// The entity's custom name (`EntityDataTypes.CUSTOM_NAME`/Java's `customName` field), if any.
    ///
    /// Ported from: Java's `Entity.customName`. `None` means no custom name has been set (the
    /// entity's standard type name is used as a fallback wherever custom names would go).
    custom_name: RwLock<Option<String>>,

    /// Whether the custom name (or standard type name fallback) should always be visible,
    /// even when the Bedrock player isn't looking directly at the entity.
    ///
    /// Ported from: Java's `Entity.customNameVisible`, driven by the `CustomNameVisible`
    /// (Java metadata index 3) entity metadata.
    custom_name_visible: AtomicBool,

    /// Whether the entity is silent (no sounds)
    silent: AtomicBool,

    /// Bedrock entity flags (first 64 flags)
    /// These are sent in DataItem ID 0 (FLAGS)
    flags: RwLock<u64>,

    /// Bedrock entity flags (extended, flags 64+)
    /// These are sent in DataItem ID 94 (FLAGS2)
    flags_extended: RwLock<u64>,

    /// Whether the flags have been modified since last update
    flags_dirty: AtomicBool,

    /// Entity scale (EntityDataTypes.SCALE = 38)
    scale: RwLock<f32>,
    attribute_scale: RwLock<f32>,

    /// Entity bounding box width (EntityDataTypes.WIDTH = 53)
    bounding_box_width: RwLock<f32>,

    /// Entity bounding box height (EntityDataTypes.HEIGHT = 54)
    bounding_box_height: RwLock<f32>,

    /// Air supply (EntityDataTypes.AIR_SUPPLY = 7)
    air_supply: RwLock<i16>,

    /// Maximum air supply (EntityDataTypes.AIR_SUPPLY_MAX = 42)
    air_supply_max: RwLock<i16>,

    /// Whether nametag is always shown (EntityDataTypes.NAMETAG_ALWAYS_SHOW = 80)
    nametag_always_show: AtomicBool,

    /// Freezing effect strength 0.0-1.0 (EntityDataTypes.FREEZING_EFFECT_STRENGTH = 120)
    freezing_effect_strength: RwLock<f32>,

    /// Whether any metadata fields have changed (for dirty tracking)
    metadata_dirty: AtomicBool,

    /// Extra entity data for entity-specific metadata (COLOR, VARIANT, etc.)
    /// This is used for metadata that isn't tracked as a regular field.
    extra_entity_data: crate::entity::GeyserEntityDataManager,

    /// Vehicle this entity is riding (Geyser entity ID)
    /// Set when entity mounts another entity.
    vehicle: RwLock<Option<u64>>,

    /// Attributes and effects the server sent for this vehicle, before the player gets on it
    vehicle_traits: RwLock<Vec<super::vehicle::VehicleTrait>>,

    /// Bedrock runtime ID of this mob's current leash holder, or `-1` when
    /// un-leashed. Java's `MobEntity.leashHolderBedrockId` is updated by the
    /// set-entity-link translator and consulted by base entity interactions.
    leash_holder_bedrock_id: AtomicI64,

    /// List of passengers riding this entity (Geyser entity IDs)
    /// Tracked for proper dismount handling - we need to know previous passengers
    /// to send EntityLinkType::Remove when they dismount.
    passengers: RwLock<Vec<u64>>,

    /// Bedrock entity-property manager, for entity types that register Bedrock entity
    /// properties (e.g. the `minecraft:climate_variant` enum property on pigs/cows/chickens,
    /// or `minecraft:variant` on zombie nautiluses). `None` for entity types with no
    /// registered properties.
    ///
    /// Ported from: Java's `Entity.propertyManager` (`GeyserEntityPropertyManager`), which is
    /// `null` when `definition.registeredProperties().isEmpty()`.
    property_manager: RwLock<Option<crate::entity::properties::GeyserEntityPropertyManager>>,
}

impl std::fmt::Debug for EntityBase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EntityBase")
            .field("entity_id", &self.entity_id.load(Ordering::Relaxed))
            .field("geyser_id", &self.geyser_id.load(Ordering::Relaxed))
            .field("uuid", &*self.uuid.read())
            .field("position", &*self.position.read())
            .finish_non_exhaustive()
    }
}

/// The flags of every new entity. Ported from: `Entity.initializeMetadata()`
const DEFAULT_FLAGS: u64 = (1 << EntityFlag::HasCollision as u64)
    | (1 << EntityFlag::HasGravity as u64)
    | (1 << EntityFlag::CanShowName as u64)
    | (1 << EntityFlag::CanClimb as u64)
    // The server sends all sounds
    | (1 << EntityFlag::Silent as u64);

/// The flags from 64 on
const DEFAULT_FLAGS_EXTENDED: u64 = 1 << (EntityFlag::HiddenWhenInvisible as u64 - 64);

const DEFAULT_SCALE: f32 = 1.0;
/// The bounding box of a player
const DEFAULT_WIDTH: f32 = 0.6;
const DEFAULT_HEIGHT: f32 = 1.8;
/// 15 seconds
const DEFAULT_AIR_SUPPLY: i16 = 300;

impl EntityBase {
    /// Create a new entity base with the given Geyser ID
    ///
    /// Ported from: Entity.initializeMetadata() in Java Geyser
    /// Sets default flags that most entities have, marking them dirty for sending to client.
    pub fn new(geyser_id: u64) -> Self {
        Self {
            entity_id: AtomicI32::new(0),
            geyser_id: AtomicU64::new(geyser_id),
            uuid: RwLock::new(Uuid::nil()),
            position: RwLock::new(Vec3f::zero()),
            motion: RwLock::new(Vec3f::zero()),
            yaw: RwLock::new(0.0),
            pitch: RwLock::new(0.0),
            head_yaw: RwLock::new(0.0),
            on_ground: AtomicBool::new(false),
            valid: AtomicBool::new(false),
            nametag: RwLock::new(String::new()),
            custom_name: RwLock::new(None),
            custom_name_visible: AtomicBool::new(false),
            silent: AtomicBool::new(false),
            flags: RwLock::new(DEFAULT_FLAGS),
            flags_extended: RwLock::new(DEFAULT_FLAGS_EXTENDED),
            // Mark flags as dirty since we just set initial values
            flags_dirty: AtomicBool::new(true),
            scale: RwLock::new(DEFAULT_SCALE),
            attribute_scale: RwLock::new(DEFAULT_SCALE),
            bounding_box_width: RwLock::new(DEFAULT_WIDTH),
            bounding_box_height: RwLock::new(DEFAULT_HEIGHT),
            air_supply: RwLock::new(DEFAULT_AIR_SUPPLY),
            air_supply_max: RwLock::new(DEFAULT_AIR_SUPPLY),
            nametag_always_show: AtomicBool::new(false),
            freezing_effect_strength: RwLock::new(0.0),
            metadata_dirty: AtomicBool::new(false),
            // These are the metadata values exposed by the custom-entity API.
            // Other entity-specific values still pass through unchanged.
            extra_entity_data: crate::entity::GeyserEntityDataManager::new([
                2, 3, 38, 53, 54, 57, 58, 117,
            ]),
            vehicle: RwLock::new(None),
            vehicle_traits: RwLock::default(),
            leash_holder_bedrock_id: AtomicI64::new(-1),
            passengers: RwLock::new(Vec::new()),
            property_manager: RwLock::new(None),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let base = Self::new(geyser_id);
        *base.position.write() = position;
        base
    }

    // Getters

    pub fn entity_id(&self) -> i32 {
        self.entity_id.load(Ordering::Acquire)
    }

    pub fn geyser_id(&self) -> u64 {
        self.geyser_id.load(Ordering::Acquire)
    }

    /// Reassigns this entity's Geyser/Bedrock runtime id.
    ///
    /// Only used for a fishing hook the Bedrock client reeled in on its own without server
    /// confirmation - see `EntityCache::reassign_geyser_id`. Never called for any other entity.
    pub(crate) fn set_geyser_id(&self, new_id: u64) {
        self.geyser_id.store(new_id, Ordering::Release);
    }

    pub fn uuid(&self) -> Uuid {
        *self.uuid.read()
    }

    pub fn position(&self) -> Vec3f {
        *self.position.read()
    }

    pub fn motion(&self) -> Vec3f {
        *self.motion.read()
    }

    pub fn yaw(&self) -> f32 {
        *self.yaw.read()
    }

    pub fn pitch(&self) -> f32 {
        *self.pitch.read()
    }

    pub fn head_yaw(&self) -> f32 {
        *self.head_yaw.read()
    }

    pub fn is_on_ground(&self) -> bool {
        self.on_ground.load(Ordering::Acquire)
    }

    pub fn is_valid(&self) -> bool {
        self.valid.load(Ordering::Acquire)
    }

    pub fn nametag(&self) -> String {
        self.nametag.read().clone()
    }

    /// Get the entity's custom name, if any.
    ///
    /// Ported from: Java's `Entity.customName` field (there is no direct getter in Java -
    /// callers go through `getDisplayName()`/the `Entity` trait's `display_name()`).
    pub fn custom_name(&self) -> Option<String> {
        self.custom_name.read().clone()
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
        *self.vehicle.read()
    }

    /// Set the vehicle this entity is riding
    pub fn set_vehicle(&self, vehicle_id: Option<u64>) {
        *self.vehicle.write() = vehicle_id;
    }

    pub fn vehicle_traits(&self) -> Vec<super::vehicle::VehicleTrait> {
        self.vehicle_traits.read().clone()
    }

    pub fn remember_vehicle_trait(&self, new: super::vehicle::VehicleTrait) {
        let mut traits = self.vehicle_traits.write();
        traits.retain(|old| !old.is_same_kind(new));
        traits.push(new);
    }

    /// Get this mob's Bedrock leash-holder runtime ID (`-1` when absent).
    pub fn leash_holder_bedrock_id(&self) -> i64 {
        self.leash_holder_bedrock_id.load(Ordering::Acquire)
    }

    /// Update this mob's Bedrock leash-holder runtime ID.
    pub fn set_leash_holder_bedrock_id(&self, holder_id: i64) {
        self.leash_holder_bedrock_id
            .store(holder_id, Ordering::Release);
    }

    /// Get the list of passengers riding this entity (Geyser IDs)
    pub fn passengers(&self) -> Vec<u64> {
        self.passengers.read().clone()
    }

    /// Set the list of passengers riding this entity
    pub fn set_passengers(&self, passengers: Vec<u64>) {
        *self.passengers.write() = passengers;
    }

    // Setters

    pub fn set_entity_id(&self, id: i32) {
        self.entity_id.store(id, Ordering::Release);
    }

    pub fn set_uuid(&self, uuid: Uuid) {
        *self.uuid.write() = uuid;
    }

    pub fn set_position(&self, position: Vec3f) {
        *self.position.write() = position;
    }

    pub fn set_motion(&self, motion: Vec3f) {
        *self.motion.write() = motion;
    }

    pub fn set_yaw(&self, yaw: f32) {
        *self.yaw.write() = yaw;
    }

    pub fn set_pitch(&self, pitch: f32) {
        *self.pitch.write() = pitch;
    }

    pub fn set_head_yaw(&self, head_yaw: f32) {
        *self.head_yaw.write() = head_yaw;
    }

    pub fn set_on_ground(&self, on_ground: bool) {
        self.on_ground.store(on_ground, Ordering::Release);
    }

    pub fn set_valid(&self, valid: bool) {
        self.valid.store(valid, Ordering::Release);
    }

    pub fn set_nametag(&self, nametag: String) {
        *self.nametag.write() = nametag;
    }

    /// Set the raw custom name value.
    ///
    /// Low-level setter - does not recompute the nametag or apply team styling. Prefer the
    /// `Entity` trait's `set_custom_name()`, which ports Java's `Entity.setCustomName()` and
    /// calls this internally.
    pub fn set_custom_name_raw(&self, custom_name: Option<String>) {
        *self.custom_name.write() = custom_name;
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
        *self.scale.read()
    }

    /// The size of this kind of entity, like that of a small armor stand
    pub fn set_scale(&self, scale: f32) {
        *self.scale.write() = scale;
        self.apply_scale();
    }

    /// The size the server gave this entity, on top of [`Self::set_scale`]
    pub fn set_attribute_scale(&self, scale: f32) {
        *self.attribute_scale.write() = scale;
        self.apply_scale();
    }

    pub fn total_scale(&self) -> f32 {
        self.scale() * *self.attribute_scale.read()
    }

    fn apply_scale(&self) {
        use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
        self.set_entity_data(entity_data_id::SCALE, EntityDataValue::Float(self.total_scale()));
    }

    /// Get bounding box width
    pub fn bounding_box_width(&self) -> f32 {
        *self.bounding_box_width.read()
    }

    /// Set bounding box width
    pub fn set_bounding_box_width(&self, width: f32) {
        *self.bounding_box_width.write() = width;
        self.extra_entity_data.put(
            53,
            bedrock_protocol_rs::types::EntityDataValue::Float(width),
        );
        self.metadata_dirty.store(true, Ordering::Release);
    }

    /// Get bounding box height
    pub fn bounding_box_height(&self) -> f32 {
        *self.bounding_box_height.read()
    }

    /// Set bounding box height
    pub fn set_bounding_box_height(&self, height: f32) {
        *self.bounding_box_height.write() = height;
        self.extra_entity_data.put(
            54,
            bedrock_protocol_rs::types::EntityDataValue::Float(height),
        );
        self.metadata_dirty.store(true, Ordering::Release);
    }

    /// Get current air supply
    pub fn air_supply(&self) -> i16 {
        *self.air_supply.read()
    }

    /// Set air supply
    pub fn set_air_supply(&self, air: i32) {
        let max = *self.air_supply_max.read();
        *self.air_supply.write() = air.clamp(0, max.into()) as i16;
        self.extra_entity_data.mark_changed(entity_data_id::AIR_SUPPLY);
        self.metadata_dirty.store(true, Ordering::Release);
    }

    /// Get maximum air supply
    pub fn air_supply_max(&self) -> i16 {
        *self.air_supply_max.read()
    }

    /// Set maximum air supply
    pub fn set_air_supply_max(&self, max_air: i16) {
        *self.air_supply_max.write() = max_air;
        self.extra_entity_data.mark_changed(entity_data_id::AIR_SUPPLY_MAX);
        self.metadata_dirty.store(true, Ordering::Release);
    }

    /// Check if nametag is always shown
    pub fn is_nametag_always_show(&self) -> bool {
        self.nametag_always_show.load(Ordering::Acquire)
    }

    /// Set nametag always show
    pub fn set_nametag_always_show(&self, always_show: bool) {
        self.nametag_always_show
            .store(always_show, Ordering::Release);
        self.extra_entity_data.mark_changed(entity_data_id::NAMETAG_ALWAYS_SHOW);
        self.metadata_dirty.store(true, Ordering::Release);
    }

    /// Get freezing effect strength (0.0-1.0)
    pub fn freezing_effect_strength(&self) -> f32 {
        *self.freezing_effect_strength.read()
    }

    /// Set freezing effect strength (0.0-1.0)
    pub fn set_freezing_effect_strength(&self, strength: f32) {
        *self.freezing_effect_strength.write() = strength.clamp(0.0, 1.0);
        self.extra_entity_data.mark_changed(entity_data_id::FREEZING_EFFECT_STRENGTH);
        self.metadata_dirty.store(true, Ordering::Release);
    }

    /// Check if metadata has changed
    pub fn is_metadata_dirty(&self) -> bool {
        self.metadata_dirty.load(Ordering::Acquire)
    }

    /// Clear metadata dirty flag
    pub fn clear_metadata_dirty(&self) {
        self.metadata_dirty.store(false, Ordering::Release);
    }

    /// Mark metadata as dirty (changed)
    pub fn mark_metadata_dirty(&self) {
        self.metadata_dirty.store(true, Ordering::Release);
    }

    /// Set an entity data value
    ///
    /// This is used for entity-specific metadata that isn't tracked as a regular field.
    /// Common IDs: VARIANT (2), COLOR (3), MARK_VARIANT (43), etc.
    pub fn set_entity_data(&self, id: u32, value: bedrock_protocol_rs::types::EntityDataValue) {
        self.extra_entity_data.put(id, value);
        self.mark_metadata_dirty();
    }

    /// Get an entity data value
    pub fn get_entity_data(&self, id: u32) -> Option<bedrock_protocol_rs::types::EntityDataValue> {
        self.extra_entity_data.get(id)
    }

    /// Applies or clears an API metadata override for one of the supported
    /// custom-entity data fields. Server updates continue to be tracked while
    /// an override is active, so clearing it restores the newest server value.
    pub fn update_entity_data_override(
        &self,
        id: u32,
        value: Option<bedrock_protocol_rs::types::EntityDataValue>,
    ) -> Result<(), crate::entity::EntityDataManagerError> {
        self.extra_entity_data.update_override(id, value)?;
        self.mark_metadata_dirty();
        Ok(())
    }

    pub fn entity_data_value(
        &self,
        id: u32,
    ) -> Result<
        Option<bedrock_protocol_rs::types::EntityDataValue>,
        crate::entity::EntityDataManagerError,
    > {
        self.extra_entity_data.value(id)
    }

    pub fn entity_data_override(
        &self,
        id: u32,
    ) -> Result<
        Option<bedrock_protocol_rs::types::EntityDataValue>,
        crate::entity::EntityDataManagerError,
    > {
        self.extra_entity_data.override_value(id)
    }

    /// Installs the complete property definitions selected for this entity's
    /// Bedrock representation. The data manager keeps their defaults and
    /// validates subsequent updates against the registered value domains.
    pub fn register_entity_properties(
        &self,
        properties: impl IntoIterator<Item = geyserite_api::EntityPropertyDescriptor>,
    ) {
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
        self.mark_metadata_dirty();
        Ok(())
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
    ) -> (
        Vec<bedrock_protocol_rs::packet::EntityIntProperty>,
        Vec<bedrock_protocol_rs::packet::EntityFloatProperty>,
    ) {
        self.extra_entity_data.drain_dirty_properties()
    }

    // ==================== Bedrock Entity Properties ====================
    //
    // Ported from: the parts of Java's `Entity` class dealing with `propertyManager`
    // (`GeyserEntityPropertyManager`): the constructor (`this.propertyManager =
    // definition.registeredProperties().isEmpty() ? null : new
    // GeyserEntityPropertyManager(definition.registeredProperties())`),
    // `spawnEntity()`'s initial `propertyManager.applyIntProperties(...)` /
    // `applyFloatProperties(...)` calls, and `updateBedrockEntityProperties()`.

    /// Registers this entity's Bedrock entity-property definitions and seeds `property` with
    /// `default`. Mirrors Java's `Entity()` constructor combined with
    /// `GeyserEntityPropertyManager`'s constructor (which pre-populates every registered
    /// property with `property.defaultValue(index)`).
    ///
    /// No-ops if `properties` is empty (matches `definition.registeredProperties().isEmpty()`
    /// short-circuit in Java - such entity types simply have no `propertyManager`).
    ///
    /// Every entity type wired up so far registers exactly one property, so a single
    /// `(property, default)` pair is enough; a future entity type with more than one
    /// registered property would need this extended to accept several.
    pub fn init_property_manager<E: crate::entity::properties::PropertyEnum>(
        &self,
        properties: crate::entity::properties::GeyserEntityProperties,
        property: &crate::entity::properties::EnumPropertyType<E>,
        default: E,
    ) {
        use crate::entity::properties::PropertyType;

        if properties.is_empty() {
            return;
        }
        let mut manager = crate::entity::properties::GeyserEntityPropertyManager::new(properties);
        property.apply(&mut manager, default);
        *self.property_manager.write() = Some(manager);
    }

    /// Whether this entity has a registered property manager (i.e. its entity type registers
    /// at least one Bedrock entity property).
    pub fn has_property_manager(&self) -> bool {
        self.property_manager.read().is_some()
    }

    /// Applies an enum property value to this entity's property manager, if it has one.
    /// No-op (does nothing) if this entity type has no registered properties, or if the given
    /// property wasn't registered for it.
    ///
    /// Ported from: `PropertyType.apply()`, as called from e.g.
    /// `TemperatureVariantAnimal.setBedrockVariant()`.
    pub fn set_enum_property<E: crate::entity::properties::PropertyEnum>(
        &self,
        property: &crate::entity::properties::EnumPropertyType<E>,
        value: E,
    ) {
        use crate::entity::properties::PropertyType;

        if let Some(manager) = self.property_manager.write().as_mut() {
            property.apply(manager, value);
        }
    }

    /// Drains any pending int/float property updates, returning them for the caller to send.
    /// Empty vectors if there's no property manager or nothing pending.
    ///
    /// Ported from: `GeyserEntityPropertyManager.applyIntProperties()`/
    /// `applyFloatProperties()`, as called from `Entity.spawnEntity()` and
    /// `Entity.updateBedrockEntityProperties()`.
    pub fn drain_dirty_properties(
        &self,
    ) -> (
        Vec<crate::entity::properties::IntEntityProperty>,
        Vec<crate::entity::properties::FloatEntityProperty>,
    ) {
        let mut guard = self.property_manager.write();
        if let Some(manager) = guard.as_mut() {
            if manager.has_properties() {
                let mut ints = Vec::new();
                let mut floats = Vec::new();
                manager.apply_int_properties(&mut ints);
                manager.apply_float_properties(&mut floats);
                return (ints, floats);
            }
        }
        (Vec::new(), Vec::new())
    }

    /// Set rotation (yaw, pitch, head_yaw)
    pub fn set_rotation(&self, yaw: f32, pitch: f32, head_yaw: f32) {
        *self.yaw.write() = yaw;
        *self.pitch.write() = pitch;
        *self.head_yaw.write() = head_yaw;
    }

    /// Move relative to current position (raw implementation)
    ///
    /// Based on Java's Entity.moveRelativeRaw() from upstream commit 192c7551f.
    /// This is the base implementation - subclasses can override move_relative()
    /// to add lerping or other behavior, then call this for the actual movement.
    pub fn move_relative_raw(
        &self,
        delta_x: f64,
        delta_y: f64,
        delta_z: f64,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        on_ground: bool,
    ) {
        // Java uses short deltas that are divided by 4096
        let pos = self.position();
        let new_pos = Vec3f::new(
            pos.x + (delta_x / 4096.0) as f32,
            pos.y + (delta_y / 4096.0) as f32,
            pos.z + (delta_z / 4096.0) as f32,
        );
        self.set_position(new_pos);
        self.set_rotation(yaw, pitch, head_yaw);
        self.set_on_ground(on_ground);
    }

    /// Move to absolute position (raw implementation)
    ///
    /// Based on Java's Entity.moveAbsoluteRaw() from upstream commit 192c7551f.
    /// This is the base implementation - subclasses can override move_absolute()
    /// to add lerping or other behavior, then call this for the actual movement.
    pub fn move_absolute_raw(
        &self,
        position: Vec3f,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        on_ground: bool,
        teleport: bool,
    ) {
        self.set_position(position);
        self.set_yaw(yaw);
        self.set_pitch(pitch);
        self.set_head_yaw(head_yaw);
        self.set_on_ground(on_ground);
        // The teleport flag affects packet mode (instant vs smooth movement)
        // When teleport is true, callers should use MoveEntityPacket with MODE_TELEPORT
        // rather than MODE_NORMAL to prevent rubber-banding
        let _ = teleport; // Flag is passed through to callers who handle packet sending
    }

    /// Get Bedrock-format rotation vector (pitch, yaw, head_yaw)
    pub fn bedrock_rotation(&self) -> Vec3f {
        Vec3f::new(self.pitch(), self.yaw(), self.head_yaw())
    }

    /// Update head look rotation only
    ///
    /// This is called when the server sends a RotateHead packet.
    /// Uses move_relative_raw directly as per Java's updateHeadLookRotation().
    pub fn update_head_look_rotation(&self, head_yaw: f32) {
        self.move_relative_raw(
            0.0,
            0.0,
            0.0,
            self.yaw(),
            self.pitch(),
            head_yaw,
            self.is_on_ground(),
        );
    }

    // ==================== Entity Flags ====================

    /// Set an entity flag. The flags are only sent to the client again if this changes something.
    ///
    /// Based on Java's Entity.setFlag()
    pub fn set_flag(&self, flag: EntityFlag, value: bool) {
        let index = flag as u8;
        let (flags, bit) = if index < 64 {
            (&self.flags, 1u64 << index)
        } else {
            (&self.flags_extended, 1u64 << (index - 64))
        };
        let mut flags = flags.write();
        let new = if value { *flags | bit } else { *flags & !bit };
        if new != *flags {
            *flags = new;
            self.flags_dirty.store(true, Ordering::Release);
        }
    }

    /// Get an entity flag value
    ///
    /// Based on Java's Entity.getFlag()
    pub fn get_flag(&self, flag: EntityFlag) -> bool {
        let flag_index = flag as u8;
        if flag_index < 64 {
            (*self.flags.read() & (1u64 << flag_index)) != 0
        } else {
            let extended_index = flag_index - 64;
            (*self.flags_extended.read() & (1u64 << extended_index)) != 0
        }
    }

    /// Get all flags as a raw u64 value
    pub fn flags(&self) -> u64 {
        *self.flags.read()
    }

    /// Get extended flags as a raw u64 value
    pub fn flags_extended(&self) -> u64 {
        *self.flags_extended.read()
    }

    /// Get all flags combined into Bedrock's wire `u128` format: regular flags (0-63) in the
    /// low bits, extended flags (64+) shifted into the high bits.
    ///
    /// Factored out of `build_entity_data()`'s inline combination below so
    /// `Entity::spectate_hidden_flags()` (entity spectating - see `entity/spectate.rs`) can
    /// read the same current-flags value without duplicating the shift/OR.
    pub fn combined_flags(&self) -> u128 {
        let flags = *self.flags.read();
        let flags_extended = *self.flags_extended.read();
        (flags as u128) | ((flags_extended as u128) << 64)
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

    /// Reset all entity flags to defaults
    ///
    /// Called during respawn when not keeping metadata
    pub fn reset_flags(&self) {
        // Reset to default flags that most entities have
        let default_flags = (1u64 << EntityFlag::HasCollision as u64)
            | (1u64 << EntityFlag::HasGravity as u64)
            | (1u64 << EntityFlag::CanClimb as u64);

        *self.flags.write() = default_flags;
        *self.flags_extended.write() = 0;
        self.flags_dirty.store(true, Ordering::Release);
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    ///
    /// This returns all metadata that needs to be sent to the client.
    /// Based on Java's Entity.setFlags() and Entity.getDirtyMetadata()
    ///
    /// Entity data type IDs:
    /// - FLAGS = 0 (Long)
    /// - NAME = 4 (String)
    /// - AIR_SUPPLY = 7 (Short)
    /// - SCALE = 38 (Float)
    /// - AIR_SUPPLY_MAX = 42 (Short)
    /// - WIDTH = 53 (Float)
    /// - HEIGHT = 54 (Float)
    /// - NAMETAG_ALWAYS_SHOW = 80 (Byte)
    /// - FLAGS_2 = 92 (Long) - mirrors FLAGS, handled by EntityDataMap
    /// - FREEZING_EFFECT_STRENGTH = 120 (Float)
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.build_entity_data_with(&HashSet::new())
    }

    /// Nothing is frozen at first, so the client has to know about it only if it changed.
    fn build_entity_data_with(&self, changed: &HashSet<u32>) -> bedrock_protocol_rs::types::EntityDataMap {
        use bedrock_protocol_rs::types::{EntityDataMap, EntityDataValue};

        let mut data = EntityDataMap::new();

        // FLAGS (id=0) - entity flags (stored as u128 in EntityDataMap)
        // Combine regular flags (bits 0-63) with extended flags (bits 64+)
        let flags = *self.flags.read();
        let flags_extended = *self.flags_extended.read();
        // Combine: lower 64 bits from flags, upper 64 bits from extended flags
        data.flags = (flags as u128) | ((flags_extended as u128) << 64);

        // NAME (id=4) - entity display name
        let nametag = self.nametag.read().clone();
        if !nametag.is_empty() {
            data.entries.insert(4, EntityDataValue::String(nametag));
        }

        // AIR_SUPPLY (id=7) - current air level
        let air_supply = *self.air_supply.read();
        data.entries.insert(7, EntityDataValue::Short(air_supply));

        // SCALE (id=38) - entity scale multiplier
        data.entries.insert(38, EntityDataValue::Float(self.total_scale()));

        // AIR_SUPPLY_MAX (id=42) - maximum air level
        let air_supply_max = *self.air_supply_max.read();
        data.entries
            .insert(42, EntityDataValue::Short(air_supply_max));

        // WIDTH (id=53) - bounding box width
        let width = *self.bounding_box_width.read();
        data.entries.insert(53, EntityDataValue::Float(width));

        // HEIGHT (id=54) - bounding box height
        let height = *self.bounding_box_height.read();
        data.entries.insert(54, EntityDataValue::Float(height));

        // NAMETAG_ALWAYS_SHOW
        let nametag_always_show = if self.nametag_always_show.load(Ordering::Acquire) {
            1i8
        } else {
            0i8
        };
        data.entries
            .insert(entity_data_id::NAMETAG_ALWAYS_SHOW, EntityDataValue::Byte(nametag_always_show));

        // FREEZING_EFFECT_STRENGTH (id=120) - 0.0 to 1.0
        let freezing = *self.freezing_effect_strength.read();
        if freezing > 0.0 || changed.contains(&entity_data_id::FREEZING_EFFECT_STRENGTH) {
            data.entries.insert(120, EntityDataValue::Float(freezing));
        }

        // Include extra entity data (COLOR, VARIANT, etc.)
        self.extra_entity_data.apply_to(&mut data);

        // Extended flags (flags 64+) are combined with the main flags in EntityDataMap

        data
    }

    /// Builds all entity data, for a packet after which the client knows all of it.
    pub fn build_dirty_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.clear_flags_dirty();
        self.build_entity_data_with(&self.extra_entity_data.take_changed())
    }

    /// Builds the entity data that changed since the last packet.
    pub fn take_changed_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        let flags_changed = self.flags_dirty.swap(false, Ordering::AcqRel);
        let changed = self.extra_entity_data.take_changed();
        let mut data = self.build_entity_data_with(&changed);
        data.entries.retain(|id, _| changed.contains(id));
        if !flags_changed {
            data.flags = 0;
        }
        data
    }

    /// Resets all entity data to that of a new entity. Players are spawned again after they were
    /// removed, without anything of what they had before.
    ///
    /// Ported from: `PlayerEntity.resetMetadata()`
    pub fn reset_entity_data(&self) {
        *self.flags.write() = DEFAULT_FLAGS;
        *self.flags_extended.write() = DEFAULT_FLAGS_EXTENDED;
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
    pub fn as_context<'a>(
        &'a self,
        scoreboard: &'a crate::scoreboard::Scoreboard,
    ) -> NametagContext<'a> {
        NametagContext {
            locale: &self.locale,
            scoreboard,
            viewer_identifier: Some(&self.viewer_identifier),
            spectated_geyser_id: self.spectated_geyser_id,
        }
    }
}

/// Trait for all entity types
pub trait Entity: Send + Sync {
    /// Get the base entity data
    fn base(&self) -> &EntityBase;

    /// Returns the definition selected by a spawn event, when this entity has
    /// one. Other live entities resolve their canonical vanilla definition
    /// from the startup registry by identifier.
    fn selected_bedrock_definition(
        &self,
    ) -> Option<std::sync::Arc<dyn geyserite_api::GeyserEntityDefinition>> {
        let identifier = geyserite_api::Identifier::parse(self.bedrock_entity_type()).ok()?;
        crate::geyser::Geyser::instance().entity_definitions().get(&identifier)
    }

    /// Get Java entity ID
    fn entity_id(&self) -> i32 {
        self.base().entity_id()
    }

    /// Get Geyser runtime entity ID
    fn geyser_id(&self) -> u64 {
        self.base().geyser_id()
    }

    /// Get entity UUID
    fn uuid(&self) -> Uuid {
        self.base().uuid()
    }

    /// Called when the Bedrock client uses its rod while this entity is the local session
    /// player's fishing hook, reeling the hook in client-side without waiting for the server.
    /// No-op for every entity type except the fishing hook
    /// (`CachedEntityWithType::mark_retrieved_by_client`), matching Java's `FishingHookEntity`-
    /// only override.
    ///
    /// Ported from: `FishingHookEntity#markRetrievedByClient` (GeyserMC/Geyser@506f8b179, #6665).
    fn mark_retrieved_by_client(&self) {}

    /// Get position
    fn position(&self) -> Vec3f {
        self.base().position()
    }

    /// How much higher the position of this entity is on Bedrock, `Entity.getOffset()` in Java
    fn bedrock_offset(&self) -> f32 {
        0.0
    }

    /// Get the position used on the Bedrock side.
    fn bedrock_position(&self) -> Vec3f {
        self.position().up(self.bedrock_offset())
    }

    /// Get motion
    fn motion(&self) -> Vec3f {
        self.base().motion()
    }

    /// Set motion
    fn set_motion(&self, motion: Vec3f) {
        self.base().set_motion(motion);
    }

    /// Get yaw (horizontal rotation)
    fn yaw(&self) -> f32 {
        self.base().yaw()
    }

    /// Get pitch (vertical rotation)
    fn pitch(&self) -> f32 {
        self.base().pitch()
    }

    /// Get head yaw
    fn head_yaw(&self) -> f32 {
        self.base().head_yaw()
    }

    /// Is on ground
    fn is_on_ground(&self) -> bool {
        self.base().is_on_ground()
    }

    /// Is entity valid (spawned)
    fn is_valid(&self) -> bool {
        self.base().is_valid()
    }

    // ==================== Entity Spectating ====================
    //
    // Ported from: Java's `Entity.sendSpectateInvisible(boolean)` / `Entity.spectateHiddenFlags()`,
    // added by GeyserMC/Geyser@15559c6ad ("Add support for spectating entities on Bedrock").
    // Drives the "hide the spectated entity's own model while the spectator watches it in
    // first person" part of `crate::entity::spectate::EntitySpectateHelper`.

    /// The flags value to send while this entity is being hidden from the local spectating
    /// viewer only (does not mutate the cached flags other viewers still see): the entity's
    /// current flags with `Invisible` forced on.
    ///
    /// Ported from: Java's `Entity.spectateHiddenFlags()`. Java's base implementation copies
    /// `flags` into a fresh `EnumMap` and overrides `INVISIBLE`; `ShulkerEntity`/`SpiderEntity`
    /// additionally force `RENDER_WHEN_INVISIBLE` off there so their invisibility-surviving
    /// shell/eyes overlay also disappears. The live Rust path stores those as generic cached
    /// entities, so the exact type override is dispatched here.
    fn spectate_hidden_flags(&self) -> u128 {
        let mut flags = self.base().combined_flags() | (1u128 << (EntityFlag::Invisible as u8));
        if matches!(
            self.java_entity_type(),
            Some(super::JavaEntityType::Shulker | super::JavaEntityType::Spider)
        ) {
            flags &= !(1u128 << (EntityFlag::RenderWhenInvisible as u8));
        }
        flags
    }

    /// Per-viewer invisibility toggle that doesn't mutate the cached flags: sends a
    /// `SetEntityDataPacket` carrying either [`spectate_hidden_flags`](Self::spectate_hidden_flags)
    /// (`hidden = true`) or the real current flags (`hidden = false`), without touching
    /// `EntityBase`'s stored flags or clearing its dirty bit - a later real flags update still
    /// sees the true state.
    ///
    /// Ported from: Java's `Entity.sendSpectateInvisible(boolean)`.
    fn send_spectate_invisible(&self, session: &crate::session::GeyserSession, hidden: bool) {
        if !self.is_valid() {
            return;
        }
        use bedrock_protocol_rs::packet::SetEntityDataPacket;
        use bedrock_protocol_rs::types::EntityDataMap;

        let mut metadata = EntityDataMap::new();
        metadata.flags = if hidden {
            self.spectate_hidden_flags()
        } else {
            self.base().combined_flags()
        };
        let packet = SetEntityDataPacket::new(self.geyser_id()).with_metadata(metadata);
        session.send_packet(&packet);
    }

    /// Get entity type identifier for Bedrock
    fn bedrock_entity_type(&self) -> &str {
        "minecraft:entity"
    }

    /// Get the Java entity type
    ///
    /// Returns the JavaEntityType for this entity, used for entity-specific
    /// metadata translation. Returns None if the entity type is not known.
    fn java_entity_type(&self) -> Option<super::JavaEntityType> {
        None
    }

    /// Whether this entity supports Java's leash-holder state.
    ///
    /// Ported from: org/geysermc/geyser/entity/type/Leashable.java
    ///
    /// Rust stores all live remote entities as `CachedEntity`, so this uses
    /// the canonical Java entity-type classification instead of Java's
    /// `instanceof Leashable` check.
    fn is_leashable(&self) -> bool {
        self.java_entity_type()
            .is_some_and(|entity_type| entity_type.is_leashable())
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
        match self.java_entity_type() {
            Some(entity_type) => {
                crate::util::entity_utils::translated_entity_name(entity_type, locale)
            }
            // Matches Java's `EntityUtils.translatedEntityName(null, session)` fallback.
            None => "entity.unregistered_sadface".to_string(),
        }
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

    /// Whether this entity's nametag should ignore team-based visibility rules (always shown
    /// regardless of `HideForOtherTeams`/`HideForOwnTeam`/`Never`).
    ///
    /// Matches Java: the base `Entity`/`LivingEntity` classes have no such override, so this
    /// defaults to `false` for every entity type except `ArmorStandEntity`.
    ///
    /// Ported from: Java's `ArmorStandEntity.updateNametag(Team)`, which always calls
    /// `super.updateNametag(team, true)` - "unlike all other LivingEntities, armor stands are
    /// not affected by team nametag visibility".
    fn nametag_ignores_team_visibility(&self) -> bool {
        false
    }

    /// Whether this entity type participates in the "a `LivingEntity` acting as a vehicle
    /// hides its own nametag" behavior (`LivingEntity.setPassengers`/`setCustomName`/
    /// `updateNametag` all factor in `!passengers.isEmpty()`).
    ///
    /// Defaults to `is_living_entity()`, which covers every `LivingEntity` subtype except
    /// `ArmorStandEntity` - in this port `ArmorStandEntity::is_living_entity()` returns `false`
    /// (its equipment/attribute handling uses a separate code path, unrelated to this commit),
    /// so `ArmorStandEntity` overrides this method directly to `true` to match Java, where it
    /// is a genuine `LivingEntity` subclass.
    ///
    /// Ported from: Java's `LivingEntity`/`ArmorStandEntity` class hierarchy, added by commit
    /// 3e9112967 ("Fix: hide living entity name when it is a vehicle (#6290)").
    fn nametag_hides_for_passengers(&self) -> bool {
        self.is_living_entity()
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

    /// Writes the final nametag string into the entity data that gets sent to Bedrock.
    ///
    /// Ported from: Java's `Entity.setNameEntityData(String)`, split out of `setNametag()` so
    /// `TextDisplayEntity` can no-op it (it renders its custom name via a separate armor stand
    /// instead of `EntityDataTypes.NAME` on itself) - not yet ported, see crate-level notes.
    fn set_name_entity_data(&self, nametag: &str) {
        use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
        self.base().set_entity_data(
            entity_data_id::NAME,
            EntityDataValue::String(nametag.to_string()),
        );
    }

    /// Sends `EntityDataTypes.NAMETAG_ALWAYS_SHOW` to the client.
    ///
    /// Ported from: Java's `Entity.setNametagAlwaysShow(boolean)`, split out of
    /// `setCustomNameVisible()` so `TextDisplayEntity` can no-op it - not yet ported.
    fn set_nametag_always_show(&self, value: bool) {
        self.base().set_nametag_always_show(value);
    }

    /// Sets the entity's custom name from the `CustomName` entity metadata (Java metadata
    /// index 2). `name` is `None` when the metadata clears the custom name.
    ///
    /// Ported from: Java's `Entity.setCustomName(EntityMetadata)`. `AvatarEntity` overrides
    /// this to no-op for `PlayerEntity` (a player's nametag is always their username) - see
    /// `PlayerEntity`'s `Entity` impl. `LivingEntity`/`ArmorStandEntity` override it to reset
    /// the nametag to empty afterwards when the entity currently has passengers (a living
    /// entity acting as a vehicle has its own name hidden) - see `nametag_hides_for_passengers()`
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
        let is_spectated = ctx.spectated_geyser_id == Some(self.geyser_id());
        if self.nametag_hides_for_passengers()
            && (!self.base().passengers().is_empty() || is_spectated)
        {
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
    fn apply_nametag(
        &self,
        nametag: Option<String>,
        apply_team_styling: bool,
        ctx: &NametagContext,
    ) {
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

        let changed = self.base().nametag() != final_nametag;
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

    /// Recomputes the nametag after `team` (or the lack thereof) changes, applying
    /// `LivingEntity`+'s team-visibility check (whether this specific viewer should see the
    /// team-styled name at all) - unless `nametag_ignores_team_visibility()` opts out, or this
    /// entity isn't a living entity, in which case the name is always shown when a team exists.
    /// A `LivingEntity` (or `ArmorStandEntity`) that currently has passengers is never visible,
    /// regardless of team visibility - it's acting as a vehicle, and Java hides the mount's own
    /// nametag in that case.
    ///
    /// Ported from: Java's `Entity.updateNametag(Team)` / `LivingEntity.updateNametag(Team)` /
    /// `ArmorStandEntity.updateNametag(Team)`, folded into one method since Rust uses
    /// composition rather than inheritance for entity types. The passengers check was added by
    /// commit 3e9112967 ("Fix: hide living entity name when it is a vehicle (#6290)").
    fn update_nametag(
        &self,
        team: Option<&crate::scoreboard::Team>,
        ctx: &NametagContext,
    ) {
        let no_passengers = self.base().passengers().is_empty();
        let visible = if self.nametag_ignores_team_visibility() {
            // ArmorStandEntity.updateNametag: super.updateNametag(team, passengers.isEmpty()).
            no_passengers
        } else if self.is_living_entity() {
            // LivingEntity.updateNametag: updateNametag(team, passengers.isEmpty() && (team ==
            // null || team.isVisibleFor(...))).
            no_passengers
                && match team {
                    None => true,
                    Some(t) => t.is_visible_for(ctx.viewer_identifier.unwrap_or(""), ctx.scoreboard),
                }
        } else {
            // Base (non-living) Entity.updateNametag(Team) always passes visible=true.
            true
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
            let new_nametag =
                team.display_name(&self.display_name(true, ctx.locale).unwrap_or_default());
            self.apply_nametag(Some(new_nametag), false, ctx);
            return;
        }
        // The name might need to be reset: no more team!
        let fallback = self.display_name(self.base().custom_name_visible(), ctx.locale);
        self.apply_nametag(fallback, false, ctx);
    }

    /// Called when the entity is spawned
    fn spawn(&self) {
        self.base().set_valid(true);
    }

    /// Called when the entity is despawned
    fn despawn(&self) {
        self.base().set_valid(false);
    }

    /// Update position with relative deltas (Java's position packet format)
    ///
    /// Returns the new position after applying deltas
    fn update_position(&self, delta_x: f64, delta_y: f64, delta_z: f64, on_ground: bool) -> Vec3f {
        let current = self.base().position();
        let new_pos = Vec3f::new(
            current.x + delta_x as f32,
            current.y + delta_y as f32,
            current.z + delta_z as f32,
        );
        self.base().set_position(new_pos);
        self.base().set_on_ground(on_ground);
        new_pos
    }

    /// Update rotation
    fn update_rotation(&self, yaw: f32, pitch: f32, on_ground: bool) {
        self.base().set_yaw(yaw);
        self.base().set_pitch(pitch);
        self.base().set_on_ground(on_ground);
    }

    /// Update position and rotation
    fn update_position_and_rotation(
        &self,
        delta_x: f64,
        delta_y: f64,
        delta_z: f64,
        yaw: f32,
        pitch: f32,
        on_ground: bool,
    ) -> Vec3f {
        let new_pos = self.update_position(delta_x, delta_y, delta_z, on_ground);
        self.base().set_yaw(yaw);
        self.base().set_pitch(pitch);
        new_pos
    }

    /// Teleport the entity to an absolute position
    ///
    /// This updates the internal state and sends a MoveEntityAbsolute packet
    /// to teleport the entity on the Bedrock client.
    fn teleport(
        &self,
        session: &crate::session::GeyserSession,
        position: vek::Vec3<f32>,
        yaw: f32,
        pitch: f32,
        on_ground: bool,
    ) {
        use bedrock_protocol_rs::packet::MoveEntityAbsolutePacket;
        use bedrock_protocol_rs::types::Vector3f;

        // Update internal state
        self.base()
            .set_position(Vec3f::new(position.x, position.y, position.z));
        self.base().set_yaw(yaw);
        self.base().set_pitch(pitch);
        self.base().set_on_ground(on_ground);

        // Create MoveEntityAbsolutePacket with teleport flag
        // rotation is (pitch, yaw, head_yaw) in degrees - the packet handles byte conversion
        let packet = MoveEntityAbsolutePacket {
            runtime_entity_id: self.geyser_id(),
            position: Vector3f::new(position.x, position.y, position.z),
            rotation: Vector3f::new(pitch, yaw, yaw), // (pitch, yaw, head_yaw)
            on_ground,
            teleported: true,
            force_move: false,
            force_completion: false,
        };

        session.send_packet(&packet);
    }

    /// Whether this entity should use attack animation instead of arm swing
    ///
    /// Ported from: org/geysermc/geyser/entity/type/LivingEntity.useArmSwingAttack()
    /// Returns true for entities like Iron Golem, Warden, etc. that use
    /// EntityEventType::AttackStart instead of AnimatePacket::SwingArm
    fn use_arm_swing_attack(&self) -> bool {
        // Default to false - specific entity implementations override this
        false
    }

    /// This entity as a player other than the one of the session, if it is one
    fn as_player(self: std::sync::Arc<Self>) -> Option<std::sync::Arc<crate::entity::PlayerEntity>> {
        None
    }

    // Equipment methods for living entities
    // Default implementations do nothing for non-living entities

    /// Set an equipment slot item
    ///
    /// Returns true if the entity supports equipment and the slot was set.
    fn set_equipment_slot(
        &self,
        _slot: crate::entity::EquipmentSlot,
        _item: crate::inventory::GeyserItemStack,
    ) -> bool {
        // Default: entity doesn't support equipment
        false
    }

    /// Returns the item currently cached in a living entity equipment slot.
    /// Generic entities without equipment return the canonical empty stack.
    fn equipment_item(
        &self,
        _slot: crate::entity::EquipmentSlot,
    ) -> crate::inventory::GeyserItemStack {
        crate::inventory::GeyserItemStack::EMPTY
    }

    /// Update armor on Bedrock client.
    ///
    /// Only does something for living entities. The session parameter is
    /// intentionally unused in this default implementation - LivingEntity
    /// overrides this to send MobArmorEquipmentPacket via session.
    fn update_armor(&self, _: &crate::session::GeyserSession) {
        // Default: no-op for non-living entities
    }

    /// Update main hand on Bedrock client.
    ///
    /// Only does something for living entities. The session parameter is
    /// intentionally unused in this default implementation - LivingEntity
    /// overrides this to send MobEquipmentPacket via session.
    fn update_main_hand(&self, _: &crate::session::GeyserSession) {
        // Default: no-op for non-living entities
    }

    /// Update off hand on Bedrock client.
    ///
    /// Only does something for living entities. The session parameter is
    /// intentionally unused in this default implementation - LivingEntity
    /// overrides this to send MobEquipmentPacket via session.
    fn update_off_hand(&self, _: &crate::session::GeyserSession) {
        // Default: no-op for non-living entities
    }

    /// Check if this entity is a living entity (supports equipment, health, etc.)
    fn is_living_entity(&self) -> bool {
        false
    }

    /// Get the current health of this entity
    ///
    /// Returns 0.0 for non-living entities.
    fn health(&self) -> f32 {
        0.0
    }

    /// Sets how much air is left, in ticks
    fn set_air_supply(&self, amount: i32) {
        self.base().set_air_supply(amount);
    }

    /// Get the max health of this entity
    ///
    /// Returns 0.0 for non-living entities.
    fn max_health(&self) -> f32 {
        0.0
    }

    /// Set the max health of this entity.
    ///
    /// Does nothing for non-living entities. The max_health parameter is
    /// intentionally unused in this default implementation - LivingEntity
    /// overrides this to store and use for health bar display.
    fn set_max_health(&self, _: f32) {
        // Default: no-op for non-living entities
    }

    /// Set the health of this entity. Returns true if the stored value actually
    /// changed. Matches Java's `LivingEntity.setHealth()` semantics for types that
    /// track health (see the `LivingEntity`, `MobEntity`, `SessionPlayerEntity`,
    /// and `PlayerEntity` overrides); the default here (false, no-op) is correct
    /// for entity types that don't track health at all.
    ///
    /// Note: `JavaSetEntityDataTranslator` currently sends `UpdateAttributesPacket`
    /// unconditionally whenever health metadata arrives for a living entity
    /// (matching Java's own unconditional-send behavior), not gated on this return
    /// value - so a caller intentionally discarding the bool is not a bug.
    fn set_health(&self, _health: f32) -> bool {
        false
    }

    /// Set whether an arrow/trident projectile has come to rest in a block. While
    /// true, the projectile's client-side physics simulation (see `tick()`) is
    /// paused so it doesn't visually drift out of the block it struck.
    ///
    /// Default is a no-op - only arrow/trident-like entities track this state.
    /// The in_ground parameter is intentionally unused in this default
    /// implementation.
    ///
    /// Ported from: `AbstractArrowEntity.setInGround(BooleanEntityMetadata)`
    /// (upstream commit 184fd1931, "Simulate arrow / trident entity movement (#6249)").
    fn set_projectile_in_ground(&self, _in_ground: bool) {
        // Default: no-op for non-projectile entities
    }

    /// Get the current fuse tick time (Minecraft ticks remaining until whatever the fuse
    /// triggers), or `-1` if not set / not applicable.
    ///
    /// Default is `-1` - only Sulfur Cube tracks this (`EntityDataTypes.FUSE_TIME`). The value
    /// parameter is intentionally unused in this default implementation.
    ///
    /// Ported from: `SulfurCubeEntity.fuseTickTime`.
    fn fuse_tick_time(&self) -> i32 {
        -1
    }

    /// Set the fuse tick time. Default is a no-op - only Sulfur Cube tracks this. The
    /// `fuse_tick_time` parameter is intentionally unused in this default implementation.
    ///
    /// Ported from: the assignment in `SulfurCubeEntity.setMaxFuse()`.
    fn set_fuse_tick_time(&self, _fuse_tick_time: i32) {
        // Default: no-op for entities without a fuse timer
    }

    fn boat(&self) -> Option<&super::boat::Boat> {
        None
    }

    /// Set whether this firework rocket was shot at an angle from a crossbow or dispenser, in
    /// which case it does not self-accelerate. Default is a no-op - only firework rockets track
    /// this. The `shot_at_angle` parameter is intentionally unused in this default
    /// implementation.
    ///
    /// Ported from: `FireworkEntity.setShotAtAngle(BooleanEntityMetadata)`.
    fn set_shot_at_angle(&self, _shot_at_angle: bool) {
        // Default: no-op for entities other than firework rockets
    }

    /// Set the stack a dropped item shows. The first call spawns the entity on Bedrock.
    ///
    /// Ported from: `ItemEntity.setItem(EntityMetadata)`.
    fn set_dropped_item(
        &self,
        _session: &crate::session::GeyserSession,
        _item: crate::translator::item::BedrockItemData,
    ) {
        // Default: no-op for entities other than dropped items
    }

    /// Whether the entity is known but not on the Bedrock side yet, so that no updates may be
    /// sent for it.
    ///
    /// Ported from: `!Entity.isValid()`.
    fn is_awaiting_spawn(&self) -> bool {
        false
    }

    /// Whether the client knows the entity.
    fn is_spawned(&self) -> bool {
        self.base().is_valid() && !self.is_awaiting_spawn()
    }

    /// Set whether this firework rocket currently has an elytra-boost target (any entity, not
    /// necessarily the local session player) - gates the self-propelling flight simulation in
    /// `tick()`. Default is a no-op - only firework rockets track this. The `attached_to_entity`
    /// parameter is intentionally unused in this default implementation.
    ///
    /// Ported from: `FireworkEntity.attachedToEntity`'s assignment in `setPlayerGliding()`.
    fn set_attached_to_entity(&self, _attached_to_entity: bool) {
        // Default: no-op for entities other than firework rockets
    }

    /// Get this Panda's main gene ordinal (`PandaEntity.Gene`, see
    /// `crate::translator::protocol::java::add_entity::PandaGene`). Default is `0` (Normal) -
    /// only Pandas track this.
    ///
    /// Ported from: `PandaEntity.mainGene`.
    fn main_gene(&self) -> i32 {
        0
    }

    /// Set this Panda's main gene ordinal and refresh its VARIANT appearance. Default is a
    /// no-op - only Pandas track this. The `main_gene` parameter is intentionally unused in this
    /// default implementation.
    ///
    /// Ported from: `PandaEntity.setMainGene(ByteEntityMetadata)`.
    fn set_main_gene(&self, _main_gene: i32) {
        // Default: no-op for entities other than Pandas
    }

    /// Get this Panda's hidden (recessive-carrier) gene ordinal. Default is `0` (Normal) - only
    /// Pandas track this.
    ///
    /// Ported from: `PandaEntity.hiddenGene`.
    fn hidden_gene(&self) -> i32 {
        0
    }

    /// Set this Panda's hidden gene ordinal and refresh its VARIANT appearance. Default is a
    /// no-op - only Pandas track this. The `hidden_gene` parameter is intentionally unused in
    /// this default implementation.
    ///
    /// Ported from: `PandaEntity.setHiddenGene(ByteEntityMetadata)`.
    fn set_hidden_gene(&self, _hidden_gene: i32) {
        // Default: no-op for entities other than Pandas
    }

    // ==================== Tickable Entity Support ====================
    //
    // Ported from: org/geysermc/geyser/entity/type/Tickable.java
    // Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/core/src/main/java/org/geysermc/geyser/entity/type/Tickable.java

    /// Whether this entity requires per-tick updates
    ///
    /// Entities that need physics simulation (items, projectiles) or
    /// periodic updates should override this to return true.
    fn is_tickable(&self) -> bool {
        false
    }

    /// Called every tick regardless of frozen state.
    ///
    /// Used for updating things that are always client-side updated on Java,
    /// regardless of if the server is frozen or not.
    /// Only called if `is_tickable()` returns true.
    ///
    /// The session parameter is intentionally unused in this default
    /// implementation - tickable entity subclasses (ThrowableItemEntity, etc.)
    /// override this to send position updates via session.
    fn draw_tick(&self, _: &crate::session::GeyserSession) {
        // Default no-op for non-tickable entities
    }

    /// Called each game tick when the game is not frozen.
    ///
    /// Only called if `is_tickable()` returns true.
    ///
    /// The session parameter is intentionally unused in this default
    /// implementation - tickable entity subclasses (ItemEntity, TNTEntity, etc.)
    /// override this to send physics updates via session.
    fn tick(&self, _: &crate::session::GeyserSession) {
        // Default no-op for non-tickable entities
    }

    // ==================== Interactive Tags ====================

    /// Update the interactive tag displayed to the Bedrock client when looking at this entity
    ///
    /// This is called when the client sends a MOUSEOVER interact action.
    /// Ported from: Java's Entity.updateInteractiveTag()
    fn update_interactive_tag(&self, session: &crate::session::GeyserSession) {
        use crate::util::InteractiveTag;
        use geyserite_protocol_java::packets::serverbound::Hand;

        let mut tag = InteractiveTag::None;

        // Try both hands to find an applicable interaction
        for hand in [Hand::MainHand, Hand::OffHand] {
            tag = self.test_interaction(session, hand);
            if tag != InteractiveTag::None {
                break;
            }
        }

        // Set the INTERACT_TEXT on the player entity 
        session.player_entity().set_interact_text(tag.value());
        session.update_player_metadata();
    }

    /// Test what interaction tag should be shown for the given hand
    ///
    /// Should mirror the logic of `interact()` without any side effects.
    /// Entity subclasses override this to provide their specific interactions.
    ///
    /// Ported from: Java's Entity.testInteraction(Hand)
    fn test_interaction(
        &self,
        _session: &crate::session::GeyserSession,
        _hand: geyserite_protocol_java::packets::serverbound::Hand,
    ) -> crate::util::InteractiveTag {
        // Default: no special interaction
        // Living entities override this for leash/feed/tame/etc.
        crate::util::InteractiveTag::None
    }

    /// Simulate interacting at a specific point on this entity.
    ///
    /// Java only gives this distinct behavior to armor stands; the base entity
    /// result is `PASS`.
    fn interact_at(
        &self,
        _session: &crate::session::GeyserSession,
        _hand: geyserite_protocol_java::packets::serverbound::Hand,
    ) -> crate::util::InteractionResult {
        crate::util::InteractionResult::Pass
    }

    /// Whether this live entity implementation has ported enough of its Java
    /// interaction hierarchy to safely drive the main/off-hand stop decision.
    fn handles_interaction_results(&self) -> bool {
        false
    }

    /// Simulate the Java-side interaction result used to decide whether the
    /// translator should try the player's off hand.
    ///
    /// The live Rust spawn path uses generic cached entities, so entity-specific
    /// behavior is dispatched by [`Self::java_entity_type`]. The Mooshroom branch
    /// ports the complete priority ordering relevant to `MooshroomEntity.mobInteract`:
    /// dead mobs pass, named name tags and spawn eggs consume before the species
    /// interaction, and bowl/shears/suspicious-effect-holder successes stop the
    /// two-hand loop.
    fn interact(
        &self,
        session: &crate::session::GeyserSession,
        hand: geyserite_protocol_java::packets::serverbound::Hand,
    ) -> crate::util::InteractionResult {
        super::interaction::interact(self, session, hand)
    }

    /// Check if this entity is alive (can be interacted with)
    ///
    /// For living entities, this checks health > 0.
    /// For non-living entities, default to true if valid.
    fn is_alive(&self) -> bool {
        self.is_valid()
    }

    // ==================== Movement Methods (Lerping Support) ====================
    // Added in upstream commit 192c7551f for entity position lerping.
    // Default implementations call the Raw variants directly.
    // LivingEntity overrides these to add lerping logic.

    /// Whether this entity should use position lerping for smooth movement
    ///
    /// Based on Java's LivingEntity.shouldLerp() from upstream commit 9aa51fbf9.
    /// Returns true by default for living entities.
    /// Override to return false for entities that handle lerping client-side
    /// (like players/AvatarEntity, Shulkers, and client-controlled vehicles).
    ///
    /// For client-controlled vehicles, the Java implementation checks
    /// `if (this instanceof ClientVehicle)` and returns `!clientVehicle.isClientControlled()`.
    /// In Rust, vehicle entities should override this method to check their control state.
    fn should_lerp(&self) -> bool {
        true
    }

    /// Check if this entity is a client-controlled vehicle
    ///
    /// Based on Java's `(this instanceof ClientVehicle clientVehicle && clientVehicle.isClientControlled())`.
    ///
    /// Returns true if this entity is a vehicle that is currently being controlled
    /// by the local player. Used to skip lerping and server-driven movement updates
    /// since the client is sending movement updates directly.
    ///
    /// Default: false. Vehicle entities should override this to check
    /// if the local player is the controlling passenger.
    fn is_client_controlled_vehicle(&self) -> bool {
        false
    }

    /// Move relative to current position
    ///
    /// Based on Java's Entity.moveRelative() from upstream commit 192c7551f.
    /// Default implementation calls moveRelativeRaw directly.
    /// LivingEntity overrides this to add lerping logic.
    fn move_relative(
        &self,
        delta_x: f64,
        delta_y: f64,
        delta_z: f64,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        on_ground: bool,
        _session: &crate::session::GeyserSession,
    ) {
        self.base()
            .move_relative_raw(delta_x, delta_y, delta_z, yaw, pitch, head_yaw, on_ground);
    }

    /// Move to absolute position
    ///
    /// Based on Java's Entity.moveAbsolute() from upstream commit 192c7551f.
    /// Default implementation calls moveAbsoluteRaw directly.
    /// LivingEntity overrides this to add lerping logic.
    fn move_absolute(
        &self,
        position: Vec3f,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        on_ground: bool,
        teleported: bool,
        _session: &crate::session::GeyserSession,
    ) {
        self.base()
            .move_absolute_raw(position, yaw, pitch, head_yaw, on_ground, teleported);
    }
}

/// Refreshes `entity`'s nametag after its passenger list changes. The base `Entity.setPassengers`
/// (a plain field setter) never touches the nametag; only `LivingEntity`'s override does, since
/// `updateNametag` now factors in whether the entity currently has passengers (a living entity
/// acting as a vehicle has its own nametag hidden). No-ops for entity types that don't
/// participate in that behavior (`nametag_hides_for_passengers()`).
///
/// Ported from: Java's `LivingEntity.setPassengers(List<Entity>)`, added by commit 3e9112967
/// ("Fix: hide living entity name when it is a vehicle (#6290)"). Called from
/// `JavaSetPassengersTranslator` after updating the vehicle's passenger list.
pub fn refresh_nametag_after_passengers_change(
    session: &crate::session::GeyserSession,
    entity: &dyn Entity,
) {
    if !entity.nametag_hides_for_passengers() {
        return;
    }
    let owned_ctx = OwnedNametagContext::for_session(session);
    let scoreboard = session.scoreboard();
    let team = entity.team_identifier().and_then(|identifier| scoreboard.team_for(&identifier));
    entity.update_nametag(team.map(|team| team.as_ref()), &owned_ctx.as_context(&scoreboard));
}

/// Sends the entity data that changed since the last packet, if the client knows the entity.
///
/// Ported from: Java's `Entity.updateBedrockMetadata()`.
pub fn send_dirty_entity_data(session: &crate::session::GeyserSession, entity: &dyn Entity) {
    use bedrock_protocol_rs::packet::{EntityProperties, SetEntityDataPacket};

    if !entity.is_spawned() {
        return;
    }
    let mut metadata = entity.base().take_changed_entity_data();
    // The camera is inside of an entity that is spectated in first person, so it stays hidden
    if metadata.flags != 0
        && session.spectate_mode() == crate::entity::spectate::SpectateMode::FirstPerson
        && session.spectated_entity().is_some_and(|spectated| spectated.geyser_id() == entity.geyser_id())
    {
        metadata.flags = entity.spectate_hidden_flags();
    }
    let (int_properties, float_properties) = entity.base().drain_registered_entity_properties();
    if !metadata.entries.is_empty()
        || metadata.flags != 0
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
    use crate::entity::JavaEntityType;
    use crate::scoreboard::Scoreboard;
    use crate::session::GeyserSession;
    use geyserite_protocol_java::packets::clientbound::NameTagVisibility;

    /// A minimal `Entity` implementation for exercising the nametag system in isolation,
    /// analogous to a generic mob entity (not a player, not an armor stand).
    struct TestEntity {
        base: EntityBase,
        living: AtomicBool,
        ignores_team_visibility: AtomicBool,
        hides_for_passengers_override: AtomicBool,
        team_id: RwLock<Option<String>>,
    }

    impl TestEntity {
        fn new(geyser_id: u64) -> Self {
            Self {
                base: EntityBase::new(geyser_id),
                living: AtomicBool::new(false),
                ignores_team_visibility: AtomicBool::new(false),
                hides_for_passengers_override: AtomicBool::new(false),
                team_id: RwLock::new(Some("entity-1".to_string())),
            }
        }

        fn living(self) -> Self {
            self.living.store(true, Ordering::Relaxed);
            self
        }

        fn ignoring_team_visibility(self) -> Self {
            self.ignores_team_visibility.store(true, Ordering::Relaxed);
            self
        }

        /// Simulates `ArmorStandEntity::nametag_hides_for_passengers()`'s override to `true`
        /// despite `is_living_entity()` being `false` in this port.
        fn hides_for_passengers(self) -> Self {
            self.hides_for_passengers_override
                .store(true, Ordering::Relaxed);
            self
        }
    }

    impl Entity for TestEntity {
        fn base(&self) -> &EntityBase {
            &self.base
        }

        fn java_entity_type(&self) -> Option<JavaEntityType> {
            Some(JavaEntityType::Bat)
        }

        fn is_living_entity(&self) -> bool {
            self.living.load(Ordering::Relaxed)
        }

        fn team_identifier(&self) -> Option<String> {
            self.team_id.read().clone()
        }

        fn nametag_ignores_team_visibility(&self) -> bool {
            self.ignores_team_visibility.load(Ordering::Relaxed)
        }

        fn nametag_hides_for_passengers(&self) -> bool {
            self.hides_for_passengers_override.load(Ordering::Relaxed) || self.is_living_entity()
        }
    }

    /// Teams with a prefix, a visibility and one or more members
    async fn scoreboard_with(teams: &[(&str, NameTagVisibility, &[&str])]) -> Scoreboard {
        let session = GeyserSession::for_test().await;
        let mut scoreboard = Scoreboard::default();
        for (name, (prefix, visibility, members)) in teams.iter().enumerate() {
            let members: Vec<_> = members.iter().map(|member| member.to_string()).collect();
            let prefix = format!("\"{prefix}\"");
            let name = name.to_string();
            scoreboard.register_new_team(&session, &name, &members, &prefix, "", Some(*visibility), None);
        }
        scoreboard
    }

    fn ctx<'a>(scoreboard: &'a Scoreboard, viewer: Option<&'a str>) -> NametagContext<'a> {
        NametagContext {
            locale: "en_US",
            scoreboard,
            viewer_identifier: viewer,
            spectated_geyser_id: None,
        }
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
        let scoreboard = scoreboard_with(&[("", NameTagVisibility::HideForOtherTeams, &["entity-1"]), ("", NameTagVisibility::Always, &["Viewer"])]).await;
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
        let entity = TestEntity::new(1).living().ignoring_team_visibility();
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
        entity.base().clear_metadata_dirty();

        // Setting the exact same name again should not re-mark metadata dirty.
        entity.set_custom_name(Some("Bob".to_string()), &ctx(&scoreboard, None));
        assert!(!entity.base().is_metadata_dirty());
    }

    // The following tests port GeyserMC/Geyser@3e9112967's
    // `NameVisibilityScoreboardTest.anyPassengersHidePlayerName` /
    // `anyPassengersHideArmorStandName` / `noPassengersShowsArmorStandName`: "hide living
    // entity name when it is a vehicle".

    #[test]
    fn living_entity_with_passengers_hides_nametag_even_with_no_team() {
        let entity = TestEntity::new(1).living();
        let scoreboard = Scoreboard::default();
        entity.base().set_passengers(vec![99]);

        entity.set_custom_name(Some("Bob".to_string()), &ctx(&scoreboard, None));

        assert_eq!(entity.base().nametag(), "");
    }

    #[tokio::test]
    async fn living_entity_with_passengers_hides_nametag_even_when_team_would_show_it() {
        let entity = TestEntity::new(1).living();
        let scoreboard = scoreboard_with(&[("", NameTagVisibility::Always, &["entity-1"])]).await;
        entity.base().set_passengers(vec![99]);

        entity.set_custom_name(Some("Bob".to_string()), &ctx(&scoreboard, Some("Viewer")));

        assert_eq!(entity.base().nametag(), "");
    }

    #[test]
    fn armor_stand_style_entity_with_passengers_hides_nametag() {
        // ArmorStandEntity.updateNametag ignores team visibility but still checks
        // passengers.isEmpty().
        let entity = TestEntity::new(1)
            .living()
            .ignoring_team_visibility()
            .hides_for_passengers();
        let scoreboard = Scoreboard::default();
        entity.base().set_passengers(vec![99]);

        entity.set_custom_name(Some("apples are gud".to_string()), &ctx(&scoreboard, None));

        assert_eq!(entity.base().nametag(), "");
    }

    #[test]
    fn armor_stand_style_entity_without_passengers_shows_nametag() {
        let entity = TestEntity::new(1)
            .living()
            .ignoring_team_visibility()
            .hides_for_passengers();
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
