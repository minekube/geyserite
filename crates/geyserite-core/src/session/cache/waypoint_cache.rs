//! Waypoint cache for tracked waypoint markers
//!
//! Ported from: org/geysermc/geyser/session/cache/waypoint/WaypointCache.java,
//!              org/geysermc/geyser/session/cache/waypoint/GeyserWaypoint.java,
//!              org/geysermc/geyser/session/cache/waypoint/CoordinatesWaypoint.java,
//!              org/geysermc/geyser/session/cache/waypoint/ChunkWaypoint.java,
//!              org/geysermc/geyser/session/cache/waypoint/AzimuthWaypoint.java,
//!              org/geysermc/geyser/session/cache/waypoint/TickingWaypoint.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/waypoint/WaypointCache.java
//!
//! Manages waypoint markers that appear on the Bedrock locator bar. Protocol
//! 944 and newer use native `LocatorBarPacket` updates and can attach to any
//! entity. Protocol 924 retains the legacy player/fake-player emulation using
//! `PlayerListPacket` and `PlayerLocationPacket`. The legacy path includes the fix from
//! GeyserMC/Geyser@a44113a99 ("Fix: Waypoints for non-player entities
//! (#6123)"): the synthetic entry sends `SkinProvider.EMPTY_SERIALIZED_SKIN`
//! (see `crate::skin::provider::empty_serialized_skin`) so Bedrock doesn't
//! reject it for lacking a skin.

use std::collections::HashMap;
use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    LocatorBarAction, LocatorBarPacket, LocatorBarPayload, LocatorBarWaypoint,
    LocatorBarWorldPosition, PlayerListAction, PlayerListEntry, PlayerListPacket,
    PlayerLocationPacket,
};
use bedrock_protocol_rs::types::Vector3f;
use geyserite_api::{
    CustomWaypointStyle, EventBus, Identifier, SessionDefineCustomWaypointsEvent,
    VanillaWaypointStyle,
};
use uuid::Uuid;

use crate::entity::{Entity, JavaEntityType, PlayerEntity, PlayerListing};
use crate::event::GeyserEventBus;
use crate::registry::Registries;
use crate::session::lifecycle::SessionConnection;
use crate::session::GeyserSession;
use crate::skin::manager::build_colored_entry;
use crate::util::player_list_utils::batch_send_player_list_add;
use crate::skin::Avatar;
use crate::translator::protocol::java::tracked_waypoint::{
    color_to_argb, WaypointData, WaypointPayload,
};

const PROTOCOL_26_10: i32 = 944;
const PROTOCOL_26_20: i32 = 975;

mod update_flags {
    pub const WORLD_POS: i32 = 1;
    pub const TEXTURE_ID: i32 = 1 << 2;
    pub const TEXTURE_PATH: i32 = 1 << 2;
    pub const ICON_SIZE: i32 = 1 << 3;
    pub const ALL: i32 = 0b11_1111;
}

/// Waypoint operation type
///
/// Ported from: `WaypointOperation` (MCProtocolLib).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaypointOperation {
    /// Start tracking a waypoint
    Track,
    /// Stop tracking a waypoint
    Untrack,
    /// Update an existing waypoint
    Update,
}

/// Color for waypoint markers
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaypointColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Default for WaypointColor {
    fn default() -> Self {
        // Default white
        Self {
            r: 255,
            g: 255,
            b: 255,
        }
    }
}

impl WaypointColor {
    /// Convert to a fully-opaque ARGB value, as sent on the wire for
    /// `PlayerListPacket.Entry.color` (`Color.getRGB()` - always alpha=0xFF
    /// since Java constructs these colors via `new Color(rgb)` /
    /// `new Color(r, g, b)`, both of which default to fully opaque).
    pub fn to_argb(self) -> u32 {
        color_to_argb(self)
    }

    fn from_rgb_i32(rgb: i32) -> Self {
        let rgb = rgb as u32;
        Self {
            r: ((rgb >> 16) & 0xFF) as u8,
            g: ((rgb >> 8) & 0xFF) as u8,
            b: (rgb & 0xFF) as u8,
        }
    }
}

/// The kind of waypoint marker, and any state needed to keep recomputing its
/// Bedrock-space position.
///
/// Ported from: `CoordinatesWaypoint`, `ChunkWaypoint`, `AzimuthWaypoint`
/// (each wraps a `GeyserWaypoint` with type-specific `setData`/`tick` logic).
#[derive(Debug, Clone, Copy, PartialEq)]
enum WaypointKind {
    /// Exact world coordinates - ported from `CoordinatesWaypoint`.
    Coordinates,
    /// Chunk-column marker (appears at the chunk's horizontal center, at the
    /// local player's current Y) - ported from `ChunkWaypoint`.
    Chunk,
    /// Bearing-based marker that keeps re-centering as the local player
    /// moves - ported from `AzimuthWaypoint` (implements `TickingWaypoint`).
    Azimuth { angle: f32 },
}

impl WaypointKind {
    fn matches(&self, payload: WaypointPayload) -> bool {
        matches!(
            (self, payload),
            (WaypointKind::Coordinates, WaypointPayload::Vec3i { .. })
                | (WaypointKind::Chunk, WaypointPayload::Chunk { .. })
                | (
                    WaypointKind::Azimuth { .. },
                    WaypointPayload::Azimuth { .. }
                )
        )
    }

    fn name(&self) -> &'static str {
        match self {
            WaypointKind::Coordinates => "coordinates",
            WaypointKind::Chunk => "chunk",
            WaypointKind::Azimuth { .. } => "azimuth",
        }
    }

    /// `AzimuthWaypoint.WAYPOINT_DISTANCE` - the fixed distance (in blocks)
    /// azimuth waypoints are placed at from the player, so they read
    /// accurately on the locator bar and don't jitter as the player moves.
    const AZIMUTH_DISTANCE: f64 = i32::MAX as f64;
}

/// A single tracked waypoint's Bedrock-side send state.
///
/// Ported from: `GeyserWaypoint` - the abstract base every concrete waypoint
/// type (`CoordinatesWaypoint`/`ChunkWaypoint`/`AzimuthWaypoint`) extends.
struct GeyserWaypoint {
    /// Locator bar tint - resolved once via `getWaypointColor()` and never
    /// changed afterwards (matches Java: `color` has no setter).
    color: WaypointColor,
    /// The locator-bar group UUID. Java string waypoint IDs are UUID strings
    /// and are parsed into this value by `GeyserWaypoint.create` upstream.
    group_uuid: Uuid,
    entity_id: Option<i64>,
    client_position_authority: bool,
    send_list_packets: bool,
    uses_26_10_waypoint_packet: bool,
    uses_26_20_waypoint_packet: bool,
    style: Arc<dyn CustomWaypointStyle>,
    style_identifier: Identifier,
    kind: WaypointKind,
    position: Vector3f,
    /// The dimension the player was in when the position was set
    dimension: i32,
    texture_id: Option<i32>,
    texture_path: Option<String>,
    icon_size: Option<(f32, f32)>,
    last_sent: Option<Vector3f>,
}

impl GeyserWaypoint {
    /// Ported from: `GeyserWaypoint(GeyserSession, UUID, CustomWaypointStyle,
    /// Identifier, Color, Optional<Entity>)`.
    fn new(
        session: &GeyserSession,
        group_uuid: Uuid,
        style: Arc<dyn CustomWaypointStyle>,
        style_identifier: Identifier,
        entity: Option<&dyn Entity>,
        color: WaypointColor,
        kind: WaypointKind,
    ) -> Self {
        let uses_26_10_waypoint_packet = uses_26_10_waypoint_packet(session);
        let uses_26_20_waypoint_packet = uses_26_20_waypoint_packet(session);
        let mut waypoint = Self {
            color,
            group_uuid,
            entity_id: None,
            client_position_authority: false,
            send_list_packets: false,
            uses_26_10_waypoint_packet,
            uses_26_20_waypoint_packet,
            style,
            style_identifier,
            kind,
            position: Vector3f::ZERO,
            dimension: 0,
            texture_id: None,
            texture_path: None,
            icon_size: None,
            last_sent: None,
        };
        waypoint.initialise_from_entity(session, entity);
        waypoint.set_position(session, Vector3f::ZERO);
        waypoint
    }

    fn initialise_from_entity(&mut self, session: &GeyserSession, entity: Option<&dyn Entity>) {
        self.client_position_authority = entity.is_some();
        self.entity_id = entity.map(|entity| entity.geyser_id() as i64).or_else(|| {
            (!self.uses_26_10_waypoint_packet)
                .then(|| session.entity_cache().read().next_entity_id() as i64)
        });
        self.send_list_packets = !self.uses_26_10_waypoint_packet && entity.is_none();
    }

    /// Ported from: `GeyserWaypoint.track(WaypointData data)`.
    fn track(&mut self, session: &GeyserSession, waypoint_id: &str, payload: WaypointPayload) {
        self.apply_payload(session, waypoint_id, payload);
        self.send_track_packets(session, true);
        if !self.uses_26_10_waypoint_packet {
            self.send_location_packet(session, false);
        }
    }

    /// Ported from: `GeyserWaypoint.update(WaypointData data)`.
    fn update(&mut self, session: &GeyserSession, waypoint_id: &str, payload: WaypointPayload) {
        self.apply_payload(session, waypoint_id, payload);
        self.send_location_packet(session, false);
    }

    /// Ported from: `GeyserWaypoint.untrack()`.
    fn untrack(&mut self, session: &GeyserSession) {
        if !self.uses_26_10_waypoint_packet {
            let packet = PlayerLocationPacket::hide(
                self.entity_id
                    .expect("legacy waypoints always have an entity ID"),
            );
            session.send_packet(&packet);
        }
        self.send_track_packets(session, false);
        self.last_sent = None;
    }

    /// Ported from: `GeyserWaypoint.setEntity(Entity entity)`.
    fn set_entity(&mut self, session: &GeyserSession, entity: Option<&dyn Entity>) {
        if self.uses_26_10_waypoint_packet {
            self.untrack(session);
            self.initialise_from_entity(session, entity);
            self.send_track_packets(session, true);
            return;
        }

        if self.send_list_packets {
            let Some(entity) = entity else {
                return;
            };
            // We're already emulating the waypoint with player list packets -
            // stop doing that and switch to the real entity.
            self.untrack(session);
            self.initialise_from_entity(session, Some(entity));
            self.send_location_packet(session, true);
        } else if entity.is_none() {
            // Previously had an attached player, and now that player is gone.
            self.initialise_from_entity(session, None);
            self.send_track_packets(session, true);
            self.send_location_packet(session, true);
        }
    }

    /// Ported from: `AzimuthWaypoint.tick()` (the only `TickingWaypoint`
    /// implementation) - re-centers the marker on the player's current
    /// position and resends if it moved enough.
    fn tick(&mut self, session: &GeyserSession) {
        if let WaypointKind::Azimuth { angle } = self.kind {
            self.set_position(session, azimuth_position(session, angle));
            self.send_location_packet(session, false);
        }
    }

    /// Ported from: `CoordinatesWaypoint`/`ChunkWaypoint`/`AzimuthWaypoint`'s
    /// `setData(WaypointData data)` overrides, which each log a warning and
    /// no-op if handed data of the wrong concrete type.
    fn apply_payload(
        &mut self,
        session: &GeyserSession,
        waypoint_id: &str,
        payload: WaypointPayload,
    ) {
        if !self.kind.matches(payload) {
            let _ = waypoint_id;
            tracing::warn!(
                "Received incorrect waypoint data for {} waypoint (identifier=redacted)",
                self.kind.name(),
            );
            return;
        }

        match payload {
            WaypointPayload::Vec3i { x, y, z } => {
                self.set_position(session, Vector3f::new(x as f32, y as f32, z as f32));
            }
            WaypointPayload::Chunk { chunk_x, chunk_z } => {
                let player_y = session.player_entity().position().y;
                self.set_position(
                    session,
                    Vector3f::new(
                        chunk_x as f32 * 16.0 + 8.0,
                        player_y,
                        chunk_z as f32 * 16.0 + 8.0,
                    ),
                );
            }
            WaypointPayload::Azimuth { angle } => {
                self.kind = WaypointKind::Azimuth { angle };
                self.set_position(session, azimuth_position(session, angle));
            }
        }
    }

    /// Ported from: `GeyserWaypoint.setPosition(Vector3f)`.
    fn set_position(&mut self, session: &GeyserSession, position: Vector3f) {
        self.position = position;
        self.dimension = session.bedrock_dimension();
        if !self.uses_26_10_waypoint_packet {
            return;
        }

        let player_position = session.player_entity().position();
        let dx = player_position.x - position.x;
        let dy = player_position.y - position.y;
        let dz = player_position.z - position.z;
        let distance_squared = dx * dx + dy * dy + dz * dz;
        if self.uses_26_20_waypoint_packet {
            let distance = distance_squared.sqrt();
            let texture = self.style.texture_path(&self.style_identifier, distance);
            let icon_size = self.style.texture_size(&self.style_identifier, distance);
            self.texture_path = Some(format!("textures/{texture}"));
            self.icon_size = Some(if icon_size.0 < 0.0 || icon_size.1 < 0.0 {
                tracing::warn!("Custom waypoint style returned a negative texture size");
                (0.0, 0.0)
            } else {
                icon_size
            });
            self.texture_id = None;
        } else {
            self.texture_id = Some(legacy_waypoint_texture(distance_squared));
            self.texture_path = None;
            self.icon_size = None;
        }
    }

    /// Ported from: `GeyserWaypoint.sendLocationPacket(boolean force)`.
    fn send_location_packet(&mut self, session: &GeyserSession, force: bool) {
        let moved_enough = match self.last_sent {
            Some(last) => distance_squared(self.position, last) > 1.0,
            None => true,
        };
        if force || moved_enough {
            if self.uses_26_10_waypoint_packet {
                let flags = update_flags::WORLD_POS
                    | if self.uses_26_20_waypoint_packet {
                        update_flags::TEXTURE_PATH | update_flags::ICON_SIZE
                    } else {
                        update_flags::TEXTURE_ID
                    };
                self.send_locator_packet(session, LocatorBarAction::Update, flags);
            } else {
                let packet = PlayerLocationPacket::coordinates(
                    self.entity_id
                        .expect("legacy waypoints always have an entity ID"),
                    self.position,
                );
                session.send_packet(&packet);
            }
            self.last_sent = Some(self.position);
        }
    }

    /// Ported from: `GeyserWaypoint.sendTrackPackets(boolean add)`.
    fn send_track_packets(&self, session: &GeyserSession, add: bool) {
        if self.uses_26_10_waypoint_packet {
            self.send_locator_packet(
                session,
                if add {
                    LocatorBarAction::Add
                } else {
                    LocatorBarAction::Remove
                },
                if add { update_flags::ALL } else { 0 },
            );
        } else if self.send_list_packets {
            let action = if add {
                PlayerListAction::Add(vec![self.build_entry()])
            } else {
                PlayerListAction::Remove(vec![self.group_uuid])
            };
            session.send_packet(&PlayerListPacket { action });
        }
    }

    fn send_locator_packet(
        &self,
        session: &GeyserSession,
        action_flag: LocatorBarAction,
        update_flag: i32,
    ) {
        let packet = LocatorBarPacket {
            waypoints: vec![LocatorBarPayload {
                group_handle: self.group_uuid,
                waypoint: LocatorBarWaypoint {
                    update_flag,
                    visible: Some(true),
                    world_position: Some(LocatorBarWorldPosition {
                        position: (self.position.x, self.position.y, self.position.z),
                        dimension: self.dimension,
                    }),
                    texture_id: self.texture_id,
                    texture_path: self.texture_path.clone(),
                    icon_size: self.icon_size,
                    color: Some(self.color.to_argb()),
                    client_position_authority: Some(self.client_position_authority),
                    entity_unique_id: self.entity_id,
                },
                action_flag,
            }],
        };
        session.send_packet(&packet);
    }

    /// Builds the synthetic `PlayerListPacket.Entry` for this waypoint.
    ///
    /// Ported from: `GeyserWaypoint.sendListPackets()`'s entry construction -
    /// "Not sending a skin causes a player list entry to be invalid, leading
    /// to waypoints not showing" (GeyserMC/Geyser@a44113a99).
    fn build_entry(&self) -> PlayerListEntry {
        PlayerListEntry {
            uuid: self.group_uuid,
            entity_id: self
                .entity_id
                .expect("legacy waypoints always have an entity ID"),
            name: String::new(),
            xuid: String::new(),
            platform_chat_id: String::new(),
            build_platform: bedrock_protocol_rs::packet::BUILD_PLATFORM_UNKNOWN,
            skin: crate::skin::provider::empty_serialized_skin(),
            teacher: false,
            host: false,
            sub_client: false,
            color: self.color.to_argb(),
            trusted_skin: true,
        }
    }
}

fn distance_squared(a: Vector3f, b: Vector3f) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    let dz = a.z - b.z;
    dx * dx + dy * dy + dz * dz
}

/// Ported from: `GeyserWaypoint.uses26_10WaypointPacket`.
pub fn uses_26_10_waypoint_packet(session: &GeyserSession) -> bool {
    session.protocol_version() >= PROTOCOL_26_10
}

/// Ported from: `GeyserWaypoint.uses26_20WaypointPacket`.
fn uses_26_20_waypoint_packet(session: &GeyserSession) -> bool {
    session.protocol_version() >= PROTOCOL_26_20
}

/// Ported from: `GeyserWaypoint.getLegacyWaypointTexture`.
fn legacy_waypoint_texture(distance_squared: f32) -> i32 {
    const NEAR_SQUARED: f32 = 16_384.0;
    const FAR_SQUARED: f32 = 110_224.0;
    if distance_squared < NEAR_SQUARED {
        2
    } else if distance_squared >= FAR_SQUARED {
        5
    } else {
        3 + (((distance_squared - NEAR_SQUARED) / (FAR_SQUARED - NEAR_SQUARED)) * 2.0).floor()
            as i32
    }
}

/// Bedrock needs a UUID, but servers may use any text as the id
fn waypoint_group_uuid(waypoint: &WaypointData) -> Option<Uuid> {
    waypoint.identity.uuid().or_else(|| Uuid::parse_str(&waypoint.identity.cache_key()).ok())
}

/// Ported from: `AzimuthWaypoint.updatePosition()` - "Unintuitively, the
/// delta x corresponds to the sin of the angle, and delta z to the cos".
fn azimuth_position(session: &GeyserSession, angle: f32) -> Vector3f {
    let player_position = session.player_entity().position();
    // Unintuitively, the delta x corresponds to the sine of the angle, and delta z to the cosine
    let angle = f64::from(angle);
    let dx = -(angle.sin() * WaypointKind::AZIMUTH_DISTANCE) as f32;
    let dz = (angle.cos() * WaypointKind::AZIMUTH_DISTANCE) as f32;
    Vector3f::new(
        player_position.x + dx,
        player_position.y,
        player_position.z + dz,
    )
}

/// Ported from: `GeyserWaypoint.getWaypointColor(TrackedWaypoint waypoint)` -
/// uses the server-specified icon color if present, else falls back to a
/// deterministic color derived from the waypoint's UUID or string id (Java's
/// `Object.hashCode()` semantics, masked to RGB - `new Color(i & 0xFFFFFF)`
/// is always fully opaque).
fn resolve_waypoint_color(waypoint: &WaypointData) -> WaypointColor {
    if let Some(argb) = waypoint.icon.color {
        return WaypointColor::from_rgb_i32(argb as i32);
    }
    if let Some(uuid) = waypoint.identity.uuid() {
        return WaypointColor::from_rgb_i32(java_uuid_hash_code(&uuid));
    }
    WaypointColor::from_rgb_i32(java_string_hash_code(&waypoint.identity.cache_key()))
}

/// Ported from: `java.util.UUID.hashCode()`.
fn java_uuid_hash_code(uuid: &Uuid) -> i32 {
    let (msb, lsb) = uuid.as_u64_pair();
    let hilo = (msb ^ lsb) as i64;
    ((hilo >> 32) as i32) ^ (hilo as i32)
}

/// Ported from: `java.lang.String.hashCode()` (iterates UTF-16 code units,
/// i.e. Java `char`s - matched here via `str::encode_utf16`).
fn java_string_hash_code(s: &str) -> i32 {
    let mut h: i32 = 0;
    for c in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(c as i32);
    }
    h
}

/// Cache for tracked waypoints
///
/// Based on Java's WaypointCache which stores waypoints by ID
/// and tracks player-waypoint associations for the locator bar.
pub struct WaypointCache {
    /// Waypoints by cache key (`WaypointIdentity::cache_key()`)
    waypoints: HashMap<String, GeyserWaypoint>,
    /// Colors by player UUID (for player-linked waypoints)
    waypoint_colors: HashMap<Uuid, WaypointColor>,
    waypoint_styles: HashMap<Identifier, Arc<dyn CustomWaypointStyle>>,
    vanilla_default: Arc<dyn CustomWaypointStyle>,
}

impl WaypointCache {
    /// Create a new waypoint cache
    pub fn new() -> Self {
        Self {
            waypoints: HashMap::new(),
            waypoint_colors: HashMap::new(),
            waypoint_styles: HashMap::new(),
            vanilla_default: Arc::new(VanillaWaypointStyle::vanilla_default()),
        }
    }

    /// Sets the styles of the mappings and those that extensions define for this player
    pub fn define_styles(session: &Arc<GeyserSession>, event_bus: &GeyserEventBus) {
        let connection = Box::new(SessionConnection::new(session.clone()));
        let mut event =
            SessionDefineCustomWaypointsEvent::new(connection, Registries::waypoint_styles());
        // Extensions can use the session, so its cache must not be locked yet
        event_bus.fire(&mut event);
        session.waypoint_cache().waypoint_styles = event.into_styles();
    }

    /// Handle a tracked waypoint packet
    ///
    /// Ported from: `WaypointCache.handlePacket(ClientboundTrackedWaypointPacket)`
    /// (the locatorBar game rule send is handled by the caller,
    /// `GeyserSession::handle_waypoint`, matching upstream).
    pub fn handle_packet(
        &mut self,
        session: &GeyserSession,
        operation: WaypointOperation,
        waypoint: WaypointData,
    ) {
        match operation {
            WaypointOperation::Track => self.track(session, waypoint),
            WaypointOperation::Untrack => self.untrack(session, &waypoint),
            WaypointOperation::Update => self.update(session, &waypoint),
        }
    }

    /// Ported from: `WaypointCache.track(TrackedWaypoint waypoint)`.
    fn track(&mut self, session: &GeyserSession, waypoint: WaypointData) {
        self.untrack(session, &waypoint);

        let uuid = waypoint.identity.uuid();
        let uses_native_packet = uses_26_10_waypoint_packet(session);
        let entity: Option<Arc<dyn Entity>> =
            uuid.and_then(|id| session.entity_cache().read().get_entity_by_uuid(&id));
        let legacy_player = if uses_native_packet
            || !entity
                .as_ref()
                .is_some_and(|entity| entity.java_entity_type() == JavaEntityType::Player)
        {
            None
        } else {
            uuid.and_then(|id| session.entity_cache().read().get_player(&id))
        };

        // Java can't show these either
        let Some(group_uuid) = waypoint_group_uuid(&waypoint) else {
            tracing::error!("The id of a waypoint isn't a UUID (identifier=redacted)");
            return;
        };

        match waypoint.payload {
            None => {
                // Java type EMPTY -> `GeyserWaypoint.create()` returns null.
                // If linked to a player, tell Bedrock to hide them so it
                // doesn't fall back to auto-showing players in render
                // distance (which Java doesn't do).
                if let Some(player) = legacy_player {
                    let packet = PlayerLocationPacket::hide(player.geyser_id() as i64);
                    session.send_packet(&packet);
                }
            }
            Some(payload) => {
                let Some(kind) = kind_for_payload(payload) else {
                    return;
                };
                let color = resolve_waypoint_color(&waypoint);
                let style_identifier =
                    Identifier::parse(&waypoint.icon.style).unwrap_or_else(|error| {
                        let _ = error;
                        tracing::warn!("Invalid waypoint style identifier (identifier=redacted)");
                        Identifier::minecraft("default").expect("the vanilla identifier is valid")
                    });
                let style = self
                    .waypoint_styles
                    .get(&style_identifier)
                    .cloned()
                    .unwrap_or_else(|| self.vanilla_default.clone());
                let mut tracked = GeyserWaypoint::new(
                    session,
                    group_uuid,
                    style,
                    style_identifier,
                    entity.as_deref(),
                    color,
                    kind,
                );

                // Newer clients get the color with the waypoint
                if let Some(uuid) = uuid.filter(|_| !uses_native_packet) {
                    self.waypoint_colors.insert(uuid, color);
                }
                if let Some(ref player) = legacy_player {
                    self.update_player_entry(session, player);
                }

                let waypoint_id = waypoint.identity.cache_key();
                tracked.track(session, &waypoint_id, payload);
                self.waypoints.insert(waypoint_id, tracked);
            }
        }
    }

    /// Ported from: `WaypointCache.update(TrackedWaypoint waypoint)`.
    fn update(&mut self, session: &GeyserSession, waypoint: &WaypointData) {
        let waypoint_id = waypoint.identity.cache_key();
        if let (Some(tracked), Some(payload)) =
            (self.waypoints.get_mut(&waypoint_id), waypoint.payload)
        {
            tracked.update(session, &waypoint_id, payload);
        }
    }

    /// Ported from: `WaypointCache.untrack(TrackedWaypoint waypoint)`.
    fn untrack(&mut self, session: &GeyserSession, waypoint: &WaypointData) {
        let waypoint_id = waypoint.identity.cache_key();
        if let Some(mut tracked) = self.waypoints.remove(&waypoint_id) {
            tracked.untrack(session);
        }
        if let Some(uuid) = waypoint.identity.uuid() {
            self.waypoint_colors.remove(&uuid);
        }
    }

    /// Ported from: `WaypointCache.updatePlayerEntry(PlayerEntity player)`.
    fn update_player_entry(&self, session: &GeyserSession, player: &Arc<PlayerListing>) {
        if !player.is_listed() {
            return;
        }

        let remove_packet = PlayerListPacket {
            action: PlayerListAction::Remove(vec![player.uuid()]),
        };
        session.send_packet(&remove_packet);

        // Not through the session, because this cache is locked right now
        let color = self.get_color(&player.uuid()).unwrap_or_default().to_argb();
        let entry = build_colored_entry(session, &Avatar::listed(player), color);
        batch_send_player_list_add(session, vec![entry]);
    }

    /// Get waypoint color for a player UUID
    pub fn get_color(&self, uuid: &Uuid) -> Option<WaypointColor> {
        self.waypoint_colors.get(uuid).copied()
    }

    /// Ported from: `WaypointCache.addEntity(Entity entity)`.
    pub fn add_entity(&mut self, session: &GeyserSession, entity: &dyn Entity) {
        if entity.uuid().is_nil() {
            return;
        }
        let key = entity.uuid().to_string();
        if let Some(tracked) = self.waypoints.get_mut(&key) {
            tracked.set_entity(session, Some(entity));
        } else if !uses_26_10_waypoint_packet(session) {
            // Bedrock auto-shows players in render distance on the locator
            // bar; Java doesn't, so explicitly hide them.
            let packet = PlayerLocationPacket::hide(entity.geyser_id() as i64);
            session.send_packet(&packet);
        }
    }

    /// Ported from: `WaypointCache.removeEntity(Entity entity)`.
    pub fn remove_entity(&mut self, session: &GeyserSession, uuid: Uuid) {
        if uuid.is_nil() {
            return;
        }
        let key = uuid.to_string();
        if let Some(tracked) = self.waypoints.get_mut(&key) {
            tracked.set_entity(session, None);
        }
    }

    /// Legacy player-list hook retained for 26.0 clients.
    pub fn list_player(&mut self, session: &GeyserSession, player: &Arc<PlayerListing>) {
        if !uses_26_10_waypoint_packet(session) {
            // It only reads what an entity has from the start, if the player has none yet
            let entity = session.entity_cache().read().get_player_entity(&player.uuid());
            let entity = entity.unwrap_or_else(|| Arc::new(PlayerEntity::from_listing(player.clone())));
            self.add_entity(session, entity.as_ref());
        }
    }

    /// Legacy player-list removal hook retained for 26.0 clients.
    pub fn unlist_player(&mut self, session: &GeyserSession, player: &PlayerListing) {
        if !uses_26_10_waypoint_packet(session) {
            self.remove_entity(session, player.uuid());
        }
    }

    /// Check if any waypoints are being tracked
    pub fn is_empty(&self) -> bool {
        self.waypoints.is_empty()
    }

    /// Clear all waypoints
    ///
    /// Note: Use `GeyserSession::clear_waypoints()` to also send the locatorBar game rule update
    pub fn clear(&mut self) {
        self.waypoints.clear();
    }

    /// Tick the waypoint cache (for animations, updates, etc.)
    ///
    /// Ported from: `WaypointCache.tick()`.
    pub fn tick(&mut self, session: &GeyserSession) {
        for tracked in self.waypoints.values_mut() {
            tracked.tick(session);
        }
    }
}

impl Default for WaypointCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Ported from: `GeyserWaypoint.create()`'s `switch (waypoint.type())` -
/// maps a wire payload to the waypoint kind that will interpret it. Returns
/// `None` for a payload shape with no matching kind (unreachable given the
/// current `WaypointPayload` variants - kept as a match so a future variant
/// fails to compile here instead of silently misbehaving).
fn kind_for_payload(payload: WaypointPayload) -> Option<WaypointKind> {
    Some(match payload {
        WaypointPayload::Vec3i { .. } => WaypointKind::Coordinates,
        WaypointPayload::Chunk { .. } => WaypointKind::Chunk,
        WaypointPayload::Azimuth { angle } => WaypointKind::Azimuth { angle },
    })
}

#[cfg(test)]
mod tests {
    use geyserite_api::EventRegistrar;

    use super::*;
    use crate::translator::protocol::java::tracked_waypoint::WaypointIdentity;

    #[test]
    fn test_waypoint_color_argb_opaque() {
        let color = WaypointColor {
            r: 10,
            g: 20,
            b: 30,
        };
        assert_eq!(color.to_argb(), 0xFF0A141E);
    }

    #[test]
    fn test_waypoint_color_default_white() {
        assert_eq!(
            WaypointColor::default(),
            WaypointColor {
                r: 255,
                g: 255,
                b: 255
            }
        );
    }

    #[test]
    fn test_java_string_hash_code_matches_java() {
        // Cross-checked against `"test".hashCode()` in Java (= 3556498).
        assert_eq!(java_string_hash_code("test"), 3556498);
        assert_eq!(java_string_hash_code(""), 0);
    }

    #[test]
    fn test_java_uuid_hash_code_matches_java() {
        // Cross-checked against `UUID.fromString("00000000-0000-0000-0000-000000000001").hashCode()` in Java (= 1).
        let uuid = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        assert_eq!(java_uuid_hash_code(&uuid), 1);
    }

    #[test]
    fn test_resolve_color_prefers_icon_color() {
        let waypoint = WaypointData {
            identity: WaypointIdentity::Id("abc".to_string()),
            icon: crate::translator::protocol::java::tracked_waypoint::WaypointIcon {
                style: "minecraft:default".to_string(),
                color: Some(0x00FF00),
            },
            payload: Some(WaypointPayload::Vec3i { x: 0, y: 0, z: 0 }),
        };
        assert_eq!(
            resolve_waypoint_color(&waypoint),
            WaypointColor { r: 0, g: 255, b: 0 }
        );
    }

    #[tokio::test]
    async fn an_id_that_is_no_uuid_shows_nothing() {
        let session = GeyserSession::for_test().await;
        let waypoint = WaypointData {
            identity: WaypointIdentity::Id("home".to_string()),
            icon: Default::default(),
            payload: Some(WaypointPayload::Vec3i { x: 0, y: 0, z: 0 }),
        };
        let mut cache = WaypointCache::new();
        cache.handle_packet(&session, WaypointOperation::Track, waypoint);
        assert!(cache.is_empty());
        assert!(session.take_sent::<LocatorBarPacket>().is_empty());
    }

    #[tokio::test]
    async fn extensions_choose_the_style_of_waypoints() {
        struct Flag;
        impl CustomWaypointStyle for Flag {
            fn texture_path(&self, style: &Identifier, _distance: f32) -> String {
                format!("flags/{}", style.path())
            }

            fn texture_size(&self, _style: &Identifier, _distance: f32) -> (f32, f32) {
                (0.5, 0.25)
            }
        }

        let session = Arc::new(GeyserSession::for_test().await);
        let event_bus = GeyserEventBus::new();
        let connection = session.player_uuid();
        event_bus.subscribe(move |event: &mut SessionDefineCustomWaypointsEvent| {
            assert_eq!(event.connection().uuid(), connection);
            let id = Identifier::minecraft("default").unwrap();
            assert!(event.register(id.clone(), Arc::new(Flag)).is_ok());
            assert!(event.custom_waypoint_styles().contains_key(&id));
            let error = event.register(id, Arc::new(Flag)).unwrap_err();
            assert_eq!(
                error.to_string(),
                "Not registering waypoint style with identifier minecraft:default as it was already registered"
            );
        });
        WaypointCache::define_styles(&session, &event_bus);

        let mut textures = Vec::new();
        for (id, style) in [(1, "minecraft:default"), (2, "minecraft:bowtie")] {
            let mut waypoint = WaypointData {
                identity: WaypointIdentity::Uuid(Uuid::from_u128(id)),
                icon: Default::default(),
                payload: Some(WaypointPayload::Vec3i { x: 0, y: 0, z: 0 }),
            };
            waypoint.icon.style = style.to_string();
            session.handle_waypoint(WaypointOperation::Track, waypoint);
            for packet in session.take_sent::<LocatorBarPacket>() {
                let waypoint = &packet.waypoints[0].waypoint;
                textures.push((waypoint.texture_path.clone().unwrap(), waypoint.icon_size.unwrap()));
            }
        }
        // The other style wasn't defined, so it looks like in vanilla
        let vanilla = ("textures/ui/locator_bar_dot_0".to_string(), (1.0, 1.0));
        assert_eq!(textures, [("textures/flags/default".to_string(), (0.5, 0.25)), vanilla]);
    }

    #[test]
    fn test_distance_squared() {
        let a = Vector3f::new(0.0, 0.0, 0.0);
        let b = Vector3f::new(3.0, 4.0, 0.0);
        assert_eq!(distance_squared(a, b), 25.0);
    }

    #[test]
    fn legacy_texture_ids_match_26_10_boundary_bands() {
        assert_eq!(legacy_waypoint_texture(0.0), 2);
        assert_eq!(legacy_waypoint_texture(16_383.9), 2);
        assert_eq!(legacy_waypoint_texture(16_384.0), 3);
        assert_eq!(legacy_waypoint_texture(63_304.0), 4);
        assert_eq!(legacy_waypoint_texture(110_223.9), 4);
        assert_eq!(legacy_waypoint_texture(110_224.0), 5);
    }

    #[test]
    fn string_waypoint_id_becomes_locator_group_uuid() {
        let uuid = Uuid::new_v4();
        let waypoint = WaypointData {
            identity: WaypointIdentity::Id(uuid.to_string()),
            icon: Default::default(),
            payload: Some(WaypointPayload::Vec3i { x: 0, y: 0, z: 0 }),
        };
        assert_eq!(waypoint_group_uuid(&waypoint), Some(uuid));
    }

    #[tokio::test]
    async fn only_clients_before_26_10_need_the_player_list() {
        let session = GeyserSession::for_test().await;
        let uuid = Uuid::from_u128(5);
        let waypoint = || WaypointData {
            identity: WaypointIdentity::Uuid(uuid),
            icon: Default::default(),
            payload: Some(WaypointPayload::Vec3i { x: 1, y: 2, z: 3 }),
        };
        for (version, is_native) in [(924, false), (crate::network::DEFAULT_BEDROCK_PROTOCOL, true)] {
            session.upstream().write().set_protocol_version(version);
            session.handle_waypoint(WaypointOperation::Track, waypoint());
            assert_eq!(session.take_sent::<LocatorBarPacket>().len(), usize::from(is_native));
            assert_eq!(session.take_sent::<PlayerListPacket>().is_empty(), is_native);
            assert_eq!(session.take_sent::<PlayerLocationPacket>().is_empty(), is_native);
            assert_eq!(session.waypoint_color(&uuid).is_none(), is_native);
            session.handle_waypoint(WaypointOperation::Untrack, waypoint());
            session.sent_packets.lock().clear();
        }
    }

    #[test]
    fn native_update_flags_match_cloudburst_layout() {
        assert_eq!(update_flags::WORLD_POS | update_flags::TEXTURE_ID, 0b000101);
        assert_eq!(
            update_flags::WORLD_POS | update_flags::TEXTURE_PATH | update_flags::ICON_SIZE,
            0b001101
        );
        assert_eq!(update_flags::ALL, 0b111111);
    }

    #[test]
    fn test_kind_for_payload() {
        assert_eq!(
            kind_for_payload(WaypointPayload::Vec3i { x: 0, y: 0, z: 0 }),
            Some(WaypointKind::Coordinates)
        );
        assert_eq!(
            kind_for_payload(WaypointPayload::Chunk {
                chunk_x: 0,
                chunk_z: 0
            }),
            Some(WaypointKind::Chunk)
        );
        assert_eq!(
            kind_for_payload(WaypointPayload::Azimuth { angle: 1.0 }),
            Some(WaypointKind::Azimuth { angle: 1.0 })
        );
    }
}
