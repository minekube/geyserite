//! Session player entity - the player entity for the current session
//!
//! Ported from: org/geysermc/geyser/entity/type/player/SessionPlayerEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/player/SessionPlayerEntity.java
//!
//! This is the player entity that represents the Bedrock client's player
//! in the Java world. It has additional state for health, attributes, etc.

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;

use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use parking_lot::{Mutex, RwLock};

use super::base::{Entity, EntityBase, NametagContext, Vec3f};
use super::class::{EntityClass, PlayerClass, SessionPlayerClass};
use super::session_attributes::Attributes;
use super::{EntityDefinition, JavaEntityType, PlayerListing, ENTITY_DEFINITIONS};
use crate::session::GeyserSession;
use crate::skin::manager::request_and_handle_skin_and_cape;
use crate::skin::{Avatar, Textures};

/// The first one that `EntityCache.nextEntityId` gives in Java
pub const PLAYER_GEYSER_ID: u64 = 3;

/// Exact player offset sent by Bedrock, verified against Bedrock 26.23.
///
/// Ported from: `EntityDefinitions.PLAYER.offset()`.
pub const PLAYER_OFFSET: f32 = 1.62001;

/// The session player entity - represents the Bedrock client's player
pub struct SessionPlayerEntity {
    /// Base entity data
    base: EntityBase,

    /// The name on the Java server, or that of the Bedrock account before the player is there
    username: RwLock<String>,

    has_nametag: AtomicBool,

    class: SessionPlayerClass,

    /// The health and all other attributes, see `session_attributes.rs`
    pub(super) attributes: Mutex<Attributes>,

    /// The air of the player before the last change
    pub(super) last_air_supply: AtomicI32,

    /// The body of the player, see `session_player.rs`
    pub(super) body: super::session_player::Body,

    /// Java entity ID of the vehicle that was removed while carrying this player.
    /// Ported from `SessionPlayerEntity.removedPlayerVehicleId`.
    removed_player_vehicle_id: RwLock<Option<i32>>,

    /// If the player is colliding on the vertical axis according to the client.
    ///
    /// Ported from: SessionPlayerEntity.collidingVertically
    colliding_vertically: AtomicBool,

    /// The player's velocity at the end of the last tick.
    ///
    /// Ported from: SessionPlayerEntity.lastTickEndVelocity
    last_tick_end_velocity: RwLock<Vec3f>,

    /// Skin and cape the server gave this player.
    ///
    /// Ported from: AvatarEntity.textures
    textures: RwLock<Option<Arc<Textures>>>,
}

impl SessionPlayerEntity {
    pub fn textures(&self) -> Option<Arc<Textures>> {
        self.textures.read().clone()
    }

    /// Shows this player the skin the server gave it.
    ///
    /// Ported from: `AvatarEntity.setSkin`
    pub fn set_skin(&self, session: &GeyserSession, textures: Option<Textures>) {
        if self.textures().as_deref() == textures.as_ref() {
            return;
        }
        *self.textures.write() = textures.map(Arc::new);
        request_and_handle_skin_and_cape(session, Avatar::own(session));
    }

    /// Create a new session player entity
    ///
    /// The geyser_id is [`PLAYER_GEYSER_ID`] for the session player
    ///
    /// Ported from: SessionPlayerEntity.initializeMetadata() in Java Geyser
    /// Sets PUSH_TOWARDS_CLOSEST_SPACE flag in addition to base entity flags.
    pub fn new(geyser_id: u64) -> Self {
        let base = EntityBase::new(geyser_id);
        base.set_entity_data(entity_data_id::COLOR, EntityDataValue::Byte(0));
        base.set_entity_data(entity_data_id::STRUCTURAL_INTEGRITY, EntityDataValue::Int(1));
        // Java hides all layers of the skin until the server says something else
        base.set_entity_data(entity_data_id::MARK_VARIANT, EntityDataValue::Int(0xff));

        // The client gets these with the first change, like all other start values
        base.set_air_supply_max(base.air_supply_max());
        base.set_air_supply(base.air_supply().into());
        base.set_scale(base.scale());
        base.set_bounding_box_width(base.bounding_box_width());
        base.set_bounding_box_height(base.bounding_box_height());

        // Session player is always valid from creation
        // Ported from: SessionPlayerEntity constructor line 137: valid = true
        base.set_valid(true);

        // Set session player specific flags
        // Ported from: SessionPlayerEntity.initializeMetadata() line 145
        // This allows player to be slowly pushed towards the closest space when stuck
        // inside a block instead of instantly moved out.
        base.set_flag(crate::entity::EntityFlag::PushTowardsClosestSpace, true);
        base.set_flag(crate::entity::EntityFlag::Breathing, true);

        // Session player should hear their own sounds (don't set SILENT)
        // Ported from: SessionPlayerEntity.setClientSideSilent() which does nothing
        base.set_flag(crate::entity::EntityFlag::Silent, false);

        // Matches Java's `PlayerEntity.initializeMetadata()` (called via `super()` from
        // `SessionPlayerEntity`'s constructor chain): "Since 1.20.60, the nametag does not
        // show properly if this is not set".
        base.set_custom_name_visible_raw(true);
        base.set_nametag_always_show(true);

        base.set_offset(PLAYER_OFFSET);
        Self {
            last_air_supply: AtomicI32::new(base.air_supply_max().into()),
            username: RwLock::default(),
            has_nametag: AtomicBool::new(false),
            base,
            class: SessionPlayerClass::default(),
            attributes: Default::default(),
            body: Default::default(),
            removed_player_vehicle_id: RwLock::new(None),
            colliding_vertically: AtomicBool::new(false),
            last_tick_end_velocity: RwLock::new(Vec3f::zero()),
            textures: RwLock::new(None),
        }
    }

    /// Create with the geyser ID of the session player
    pub fn new_default() -> Self {
        Self::new(PLAYER_GEYSER_ID)
    }

    /// Get the Geyser entity ID
    pub fn geyser_id(&self) -> u64 {
        self.base.geyser_id()
    }

    /// Get the base entity data
    pub fn base(&self) -> &EntityBase {
        &self.base
    }

    pub fn username(&self) -> String {
        self.username.read().clone()
    }

    /// This doesn't show it yet. The client knows who it is.
    pub fn set_username(&self, username: String) {
        *self.username.write() = username;
    }

    /// Get the entity position (convenience method)
    pub fn position(&self) -> Vec3f {
        self.base.position()
    }

    /// Get the Java entity ID (convenience method)
    pub fn entity_id(&self) -> i32 {
        self.base.entity_id()
    }

    // Vehicle

    /// Get the Geyser ID of the vehicle this player is riding
    pub fn vehicle(&self) -> Option<u64> {
        self.base().vehicle()
    }

    pub fn removed_player_vehicle_id(&self) -> Option<i32> {
        *self.removed_player_vehicle_id.read()
    }

    pub fn set_removed_player_vehicle_id(&self, entity_id: Option<i32>) {
        *self.removed_player_vehicle_id.write() = entity_id;
    }

    /// Check if player is in a vehicle
    pub fn is_in_vehicle(&self) -> bool {
        self.vehicle().is_some()
    }

    // Collision tracking

    /// Check if the player is colliding vertically according to the client
    pub fn is_colliding_vertically(&self) -> bool {
        self.colliding_vertically.load(Ordering::Acquire)
    }

    /// Set whether the player is colliding vertically
    pub fn set_colliding_vertically(&self, colliding: bool) {
        self.colliding_vertically
            .store(colliding, Ordering::Release);
    }

    /// Get the player's velocity Y at the end of the last tick
    pub fn last_tick_end_velocity_y(&self) -> f64 {
        self.last_tick_end_velocity.read().y as f64
    }

    /// Get the player's velocity at the end of the last tick
    pub fn last_tick_end_velocity(&self) -> Vec3f {
        *self.last_tick_end_velocity.read()
    }

    /// Set the player's velocity at the end of the last tick
    pub fn set_last_tick_end_velocity(&self, velocity: Vec3f) {
        *self.last_tick_end_velocity.write() = velocity;
    }

    /// Set the interactive tag text displayed when another entity is targeted
    ///
    /// This is sent via entity metadata to the Bedrock client.
    pub fn set_interact_text(&self, text: &str) {
        use bedrock_protocol_rs::types::EntityDataValue;
        self.base
            .set_entity_data(entity_data_id::INTERACT_TEXT, EntityDataValue::String(text.to_string()));
    }

    /// Tells the client its size again, which it needs after a respawn since 1.19.40
    pub fn update_bounding_box(&self, session: &crate::session::GeyserSession) {
        self.base.set_bounding_box_width(self.base.bounding_box_width());
        self.base.set_bounding_box_height(self.base.bounding_box_height());
        self.update_bedrock_metadata(session);
    }
}

impl Entity for SessionPlayerEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn class(&self) -> &dyn EntityClass {
        &self.class
    }

    fn definition(&self) -> &'static EntityDefinition {
        player_definition()
    }

    fn bedrock_offset_from(&self, _offset: f32) -> f32 {
        self.offset()
    }

    // The same as for other players, see below

    fn team_identifier(&self) -> Option<String> {
        Some(self.username())
    }

    fn display_name(&self, _include_standard_name: bool, _locale: &str) -> Option<String> {
        Some(self.username())
    }

    fn nametag_null_fallback(&self, _locale: &str) -> Option<String> {
        Some(self.username())
    }

    fn is_first_nametag(&self) -> bool {
        !self.has_nametag.swap(true, Ordering::AcqRel)
    }

    fn set_custom_name(&self, _name: Option<String>, _ctx: &NametagContext) {}

    fn set_custom_name_visible(&self, _visible: bool, _ctx: &NametagContext) {}
}

fn player_definition() -> &'static EntityDefinition {
    ENTITY_DEFINITIONS.get(JavaEntityType::Player).expect("players are in the table")
}

/// Player entity - represents another player in the world
///
/// This is used for players other than the session's own player.
pub struct PlayerEntity {
    /// Base entity data
    base: EntityBase,

    /// Who it is, and whether they are in the player list
    listing: Arc<PlayerListing>,

    /// Cached score text displayed below the player's name
    ///
    /// Ported from: Java's AvatarEntity.cachedScore
    cached_score: RwLock<String>,

    /// Whether the score below name is visible
    ///
    /// Ported from: Java's AvatarEntity.scoreVisible
    score_visible: RwLock<bool>,

    class: PlayerClass,
}

impl PlayerEntity {
    /// Create a new player entity
    pub fn new(
        geyser_id: u64,
        uuid: uuid::Uuid,
        username: Option<String>,
        textures: Option<Arc<Textures>>,
    ) -> Self {
        Self::from_listing(Arc::new(PlayerListing::new(geyser_id, uuid, username, textures)))
    }

    /// The entity of a player who is in the player list
    pub fn from_listing(listing: Arc<PlayerListing>) -> Self {
        let base = EntityBase::new(listing.geyser_id());
        base.set_uuid(listing.uuid());
        base.set_offset(PLAYER_OFFSET);
        base.set_nametag(listing.username().unwrap_or_default().to_string());
        // Since 1.20.60 the name of a player is not shown right without these
        base.set_custom_name_visible_raw(true);
        base.set_nametag_always_show(true);
        Self {
            base,
            class: PlayerClass::default(),
            listing,
            cached_score: RwLock::new(String::new()),
            score_visible: RwLock::new(true),
        }
    }

    pub fn listing(&self) -> &Arc<PlayerListing> {
        &self.listing
    }

    /// Get the player's UUID
    pub fn uuid(&self) -> uuid::Uuid {
        self.listing.uuid()
    }

    /// Get the player's username
    pub fn username(&self) -> Option<String> {
        self.listing.username().map(str::to_string)
    }

    /// Check if this player is listed in the tab list
    pub fn is_listed(&self) -> bool {
        self.listing.is_listed()
    }

    /// Set whether this player is listed in the tab list
    pub fn set_listed(&self, listed: bool) {
        self.listing.set_listed(listed);
    }

    /// The same entity is used again when the player comes back, so nothing may stay behind.
    /// The text below the name stays: the scoreboard sends it only when it changes.
    ///
    /// Ported from: `PlayerEntity.resetMetadata`
    pub fn reset(&self) {
        self.base.reset_entity_data();
        self.base.set_nametag(self.username().unwrap_or_default());
        self.base.set_nametag_always_show(true);

        self.set_score_visible(true);
        let score = self.cached_score();
        if !score.is_empty() {
            self.base.set_entity_data(entity_data_id::SCORE, EntityDataValue::String(score));
        }
    }


    /// Spawn this player on the Bedrock client
    ///
    /// Ported from: PlayerEntity.sendPlayer()
    ///
    /// This spawns the player entity in the world if they exist in the entity cache.
    /// The player must have been added to the cache first via player list update.
    pub fn send_player(self: &Arc<Self>, session: &GeyserSession) {
        // A second body of the session's own player isn't in the cache of the other players
        let known = self.uuid() == session.player_entity().base().uuid()
            || session.entity_cache().read().get_player(&self.uuid()).is_some();
        if !known {
            tracing::warn!("Attempted to spawn player, but player could not be found in entity cache!");
            return;
        }

        session.spawn_entity(&(self.clone() as Arc<dyn Entity>));
    }

    /// Set position
    pub fn set_position(&self, position: Vec3f) {
        self.base.set_position(position);
    }

    /// Set rotation (yaw, pitch, head_yaw)
    pub fn set_rotation(&self, yaw: f32, pitch: f32, head_yaw: f32) {
        self.base.set_rotation(yaw, pitch, head_yaw);
    }

    /// Set motion
    pub fn set_motion(&self, motion: Vec3f) {
        self.base.set_motion(motion);
    }

    /// Set Java entity ID
    pub fn set_entity_id(&self, entity_id: i32) {
        self.base.set_entity_id(entity_id);
    }

    /// Get the Geyser runtime ID
    pub fn geyser_id(&self) -> u64 {
        self.base.geyser_id()
    }

    /// Set the text displayed below the player's name (scoreboard score)
    ///
    /// Ported from: Java's AvatarEntity.setBelowNameText(String text)
    /// Sets the score text displayed below the player's name tag. If text is None, it's
    /// treated as empty. Only pushes `EntityDataTypes.SCORE` to the client when the score is
    /// currently visible *and* the value actually changed - matching Java exactly.
    pub fn set_below_name_text(&self, text: Option<&str>) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let text = text.unwrap_or("").to_string();
        let changed = *self.cached_score.read() != text;
        *self.cached_score.write() = text.clone();
        if *self.score_visible.read() && changed {
            self.base
                .set_entity_data(entity_data_id::SCORE, EntityDataValue::String(text));
        }
    }

    /// Get the cached score text
    pub fn cached_score(&self) -> String {
        self.cached_score.read().clone()
    }

    /// The next text is sent even if it's the same
    #[cfg(test)]
    pub(crate) fn forget_below_name_text(&self) {
        *self.cached_score.write() = "forgotten".to_string();
    }

    /// Check if the score below the name is visible
    ///
    /// Ported from: Java's AvatarEntity.isScoreVisible()
    pub fn is_score_visible(&self) -> bool {
        *self.score_visible.read()
    }

    /// Set whether the score below the name is visible
    ///
    /// Ported from: Java's AvatarEntity.setScoreVisible(boolean)
    pub fn set_score_visible(&self, visible: bool) {
        *self.score_visible.write() = visible;
    }

    /// Show or hide the below-name score in lockstep with the nametag's visibility.
    ///
    /// Ported from: Java's `AvatarEntity.scoreVisibility(boolean)`. Called from the `Entity`
    /// trait's `score_visibility()` override below, itself invoked by `apply_nametag()`
    /// whenever the entity's nametag changes from empty to non-empty or vice versa.
    fn apply_score_visibility(&self, show: bool) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let visibility_changed = *self.score_visible.read() != show;
        *self.score_visible.write() = show;
        if !visibility_changed {
            return;
        }
        // If the player has no cachedScore, we never have to change the score:
        // hide = set to "" (does nothing), show = change from "" (does nothing).
        let cached = self.cached_score.read().clone();
        if cached.is_empty() {
            return;
        }
        let value = if show { cached } else { String::new() };
        self.base
            .set_entity_data(entity_data_id::SCORE, EntityDataValue::String(value));
    }

}

impl Entity for PlayerEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn class(&self) -> &dyn EntityClass {
        &self.class
    }

    fn definition(&self) -> &'static EntityDefinition {
        player_definition()
    }

    fn as_player(&self) -> Option<&PlayerEntity> {
        Some(self)
    }

    fn as_player_arc(self: Arc<Self>) -> Option<Arc<PlayerEntity>> {
        Some(self)
    }

    /// Override team_identifier for players to return the username
    ///
    /// Ported from: Java's PlayerEntity.teamIdentifier() which returns getUsername().
    /// For players, the team identifier is the player's username, not their UUID.
    fn team_identifier(&self) -> Option<String> {
        self.username()
    }

    /// Matches Java: `AvatarEntity.getDisplayName(boolean)` - `this instanceof
    /// PlayerEntity` always returns the username, regardless of `include_standard_name` (a
    /// player's displayed name is never their custom name or entity type fallback). Both
    /// parameters are intentionally unused here - `include_standard_name` and `locale` only
    /// matter for the base `Entity::display_name()` fallback (translated mob-type names),
    /// which players never fall back to.
    fn display_name(&self, _include_standard_name: bool, _locale: &str) -> Option<String> {
        self.username()
    }

    /// Matches Java: `PlayerEntity.setNametag()` - "nametag = null means reset, so reset
    /// it back to username". The `locale` parameter is intentionally unused here - it only
    /// matters for the base `Entity::nametag_null_fallback()`, which players never fall back to.
    fn nametag_null_fallback(&self, _locale: &str) -> Option<String> {
        self.username()
    }

    /// Matches Java: intentionally empty. `AvatarEntity.setCustomName()` only forwards to
    /// `super.setCustomName()` `if (!(this instanceof PlayerEntity))` - for a `PlayerEntity`
    /// it "doesn't do anything for players", since a player's nametag is always their
    /// username (see `display_name()` above), never a settable custom name.
    fn set_custom_name(&self, _name: Option<String>, _ctx: &NametagContext) {}

    /// Matches Java: intentionally empty. `AvatarEntity.setCustomNameVisible()` only forwards
    /// to `super.setCustomNameVisible()` `if (!(this instanceof PlayerEntity))` - "doesn't do
    /// anything for players", for the same reason as `set_custom_name()` above.
    fn set_custom_name_visible(&self, _visible: bool, _ctx: &NametagContext) {}

    /// Ported from: Java's `AvatarEntity.scoreVisibility(boolean)`.
    fn score_visibility(&self, show: bool) {
        PlayerEntity::apply_score_visibility(self, show);
    }

}

/// Builds the `MovePlayerPacket` for another player or a placed head. Split out as a pure function (no `&GeyserSession` dependency) so the
/// mode/teleportation-cause selection logic - the part most likely to regress - is directly
/// unit-testable; see `move_player_packet_tests` below.
///
/// Ported from: the `MovePlayerPacket` construction shared by Java's
/// `AvatarEntity.moveAbsoluteRaw`/`moveRelativeRaw`. `this instanceof SessionPlayerEntity`
/// is always `false` for callers of this function (only `PlayerEntity` calls it), so the
/// mode simplifies to `teleported ? TELEPORT : NORMAL`.
pub(crate) fn build_move_player_packet(
    geyser_id: u64,
    position: Vec3f,
    pitch: f32,
    yaw: f32,
    head_yaw: f32,
    on_ground: bool,
    teleported: bool,
) -> bedrock_protocol_rs::packet::MovePlayerPacket {
    use bedrock_protocol_rs::packet::{MoveMode, MovePlayerPacket, TeleportationCause};
    use bedrock_protocol_rs::types::Vector3f;

    MovePlayerPacket {
        runtime_entity_id: geyser_id,
        position: Vector3f::new(position.x, position.y, position.z),
        rotation: Vector3f::new(pitch, yaw, head_yaw),
        mode: if teleported {
            MoveMode::Teleport
        } else {
            MoveMode::Normal
        },
        on_ground,
        riding_runtime_entity_id: 0,
        teleportation_cause: if teleported {
            TeleportationCause::Behavior
        } else {
            TeleportationCause::Unknown
        },
        entity_type: 0,
        tick: 0,
    }
}

#[cfg(test)]
mod move_player_packet_tests {
    use bedrock_protocol_rs::packet::{MoveMode, TeleportationCause};

    use super::*;

    /// A teleporting absolute move must use `MoveMode::Teleport` with
    /// `TeleportationCause::Behavior`, matching Java's `moveAbsoluteRaw`:
    /// `this instanceof SessionPlayerEntity || teleported ? TELEPORT : NORMAL`
    /// (always the `teleported` branch here, since `PlayerEntity` is never
    /// `SessionPlayerEntity`).
    #[test]
    fn test_move_player_packet_absolute_teleport() {
        let packet = build_move_player_packet(
            42,
            Vec3f::new(1.0, 65.0, -2.0),
            10.0,
            90.0,
            90.0,
            true,
            true,
        );
        assert_eq!(packet.runtime_entity_id, 42);
        assert_eq!(packet.position.x, 1.0);
        assert_eq!(packet.position.y, 65.0);
        assert_eq!(packet.position.z, -2.0);
        // rotation is (pitch, yaw, head_yaw)
        assert_eq!(packet.rotation.x, 10.0);
        assert_eq!(packet.rotation.y, 90.0);
        assert_eq!(packet.rotation.z, 90.0);
        assert_eq!(packet.mode, MoveMode::Teleport);
        assert_eq!(packet.teleportation_cause, TeleportationCause::Behavior);
        assert!(packet.on_ground);
    }

    /// A non-teleporting absolute move must use `MoveMode::Normal` /
    /// `TeleportationCause::Unknown` (Java only sets `TELEPORT` mode/`BEHAVIOR` cause when
    /// the move is actually a teleport).
    #[test]
    fn test_move_player_packet_absolute_normal() {
        let packet =
            build_move_player_packet(42, Vec3f::new(0.0, 64.0, 0.0), 0.0, 0.0, 0.0, false, false);
        assert_eq!(packet.mode, MoveMode::Normal);
        assert_eq!(packet.teleportation_cause, TeleportationCause::Unknown);
        assert!(!packet.on_ground);
    }

    /// Relative moves are never teleports, matching Java's `moveRelativeRaw` (which always
    /// uses `MovePlayerPacket.Mode.NORMAL` for a `PlayerEntity` - `this instanceof
    /// SessionPlayerEntity` is always false here).
    #[test]
    fn test_move_player_packet_relative_is_never_teleport() {
        let packet = build_move_player_packet(
            7,
            Vec3f::new(5.0, 70.0, 5.0),
            0.0,
            180.0,
            180.0,
            true,
            false,
        );
        assert_eq!(packet.mode, MoveMode::Normal);
        assert_eq!(packet.teleportation_cause, TeleportationCause::Unknown);
    }
}

#[cfg(test)]
mod player_nametag_tests {
    //! Ported from: Java's `AvatarEntity`/`PlayerEntity` overrides added/touched by
    //! GeyserMC/Geyser@ca842a226 - a player's own nametag is always their username, never a
    //! custom name or the entity type fallback, and custom name metadata is a no-op for them.

    use super::*;
    use crate::entity::base::{Entity, NametagContext};
    use crate::scoreboard::Scoreboard;

    fn ctx(scoreboard: &Scoreboard) -> NametagContext<'_> {
        NametagContext {
            locale: "en_US",
            scoreboard,
            viewer_identifier: None,
            spectated_geyser_id: None,
        }
    }

    #[test]
    fn new_player_entity_starts_with_username_as_nametag() {
        // Matches Java's AvatarEntity constructor (`this.nametag = username`).
        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);
        assert_eq!(player.base().nametag(), "Alex");
        // Matches Java's PlayerEntity constructor (customNameVisible = true, added by
        // ca842a226 - "the nametag does not show properly if this is not set").
        assert!(player.base().custom_name_visible());
        // Matches Java's `PlayerEntity.initializeMetadata()` (called from `Entity`'s
        // constructor): "Since 1.20.60, the nametag does not show properly if this is not
        // set". See commit 3e9112967's refactor of this line into `setNametagAlwaysShow(true)`.
        assert!(player.base().is_nametag_always_show());
    }


    #[test]
    fn session_player_entity_sets_nametag_always_show() {
        let player = super::SessionPlayerEntity::new(1);
        assert!(player.base().custom_name_visible());
        assert!(player.base().is_nametag_always_show());
    }

    #[test]
    fn set_custom_name_is_a_no_op_for_players() {
        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);
        let scoreboard = Scoreboard::default();

        let as_dyn: &dyn Entity = &player;
        as_dyn.set_custom_name(Some("Fake Name".to_string()), &ctx(&scoreboard));

        assert_eq!(player.base().nametag(), "Alex");
        assert_eq!(player.base().custom_name(), None);
    }

    #[test]
    fn set_custom_name_visible_is_a_no_op_for_players() {
        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);
        let scoreboard = Scoreboard::default();

        let as_dyn: &dyn Entity = &player;
        as_dyn.set_custom_name_visible(false, &ctx(&scoreboard));

        // Still true - the no-op override never runs the base logic that would flip it.
        assert!(player.base().custom_name_visible());
    }

    #[test]
    fn display_name_always_returns_username_regardless_of_args() {
        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);
        let as_dyn: &dyn Entity = &player;

        assert_eq!(as_dyn.display_name(true, "en_US"), Some("Alex".to_string()));
        assert_eq!(
            as_dyn.display_name(false, "en_US"),
            Some("Alex".to_string())
        );
    }

    #[test]
    fn team_reset_falls_back_to_username_not_empty_string() {
        // Matches Java's PlayerEntity.setNametag(): "nametag = null means reset, so reset it
        // back to username" - unlike a generic entity, whose nametag falls back to "".
        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);
        let scoreboard = Scoreboard::default();
        let as_dyn: &dyn Entity = &player;

        as_dyn.update_nametag(None, &ctx(&scoreboard));

        assert_eq!(player.base().nametag(), "Alex");
    }

    #[test]
    fn score_visibility_toggles_below_name_text() {
        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);
        player.set_below_name_text(Some("42 kills"));
        assert!(player.is_score_visible(), "visible by default");

        let as_dyn: &dyn Entity = &player;
        as_dyn.score_visibility(false);
        assert!(!player.is_score_visible());

        as_dyn.score_visibility(true);
        assert!(player.is_score_visible());
    }

    #[test]
    fn below_name_text_pushes_empty_string_while_hidden() {
        use bedrock_protocol_rs::types::EntityDataValue;

        let player = PlayerEntity::new(1, uuid::Uuid::nil(), Some("Alex".to_string()), None);
        player.set_below_name_text(Some("10"));
        assert_eq!(player.cached_score(), "10");
        assert_eq!(
            player
                .base()
                .take_entity_data()
                .entries
                .get(&entity_data_id::SCORE)
                .cloned(),
            Some(EntityDataValue::String("10".to_string()))
        );

        // Hide the score: cachedScore is preserved, but the entity data value sent to the
        // client is cleared (matches Java's AvatarEntity.scoreVisibility: "hide = set to \"\"").
        let as_dyn: &dyn Entity = &player;
        as_dyn.score_visibility(false);
        assert_eq!(
            player.cached_score(),
            "10",
            "cached score is preserved while hidden"
        );
        assert_eq!(
            player
                .base()
                .take_entity_data()
                .entries
                .get(&entity_data_id::SCORE)
                .cloned(),
            Some(EntityDataValue::String(String::new()))
        );

        // Showing it again restores the cached text.
        as_dyn.score_visibility(true);
        assert_eq!(
            player
                .base()
                .take_entity_data()
                .entries
                .get(&entity_data_id::SCORE)
                .cloned(),
            Some(EntityDataValue::String("10".to_string()))
        );
    }
}
