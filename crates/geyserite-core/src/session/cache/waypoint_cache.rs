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
//! Manages waypoint markers that appear on the Bedrock locator bar. A waypoint
//! either rides along with an existing tracked player entity, or - for
//! non-player waypoints (map markers, chunk/azimuth markers, or a player
//! waypoint received before that player is listed) - is emulated with a
//! synthetic `PlayerListPacket` entry plus `PlayerLocationPacket` updates
//! (`GeyserWaypoint` in upstream). This includes the fix from
//! GeyserMC/Geyser@a44113a99 ("Fix: Waypoints for non-player entities
//! (#6123)"): the synthetic entry sends `SkinProvider.EMPTY_SERIALIZED_SKIN`
//! (see `crate::skin::provider::empty_serialized_skin`) so Bedrock doesn't
//! reject it for lacking a skin.

use std::collections::HashMap;

use bedrock_protocol_rs::packet::{
    PlayerListAction, PlayerListEntry, PlayerListPacket, PlayerLocationPacket,
};
use bedrock_protocol_rs::types::Vector3f;
use uuid::Uuid;

use crate::entity::PlayerEntity;
use crate::session::GeyserSession;
use crate::translator::protocol::java::tracked_waypoint::{color_to_argb, WaypointData, WaypointPayload};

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
                | (WaypointKind::Azimuth { .. }, WaypointPayload::Azimuth { .. })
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
    const AZIMUTH_DISTANCE: f32 = 1000.0;
}

/// A single tracked waypoint's Bedrock-side send state.
///
/// Ported from: `GeyserWaypoint` - the abstract base every concrete waypoint
/// type (`CoordinatesWaypoint`/`ChunkWaypoint`/`AzimuthWaypoint`) extends.
struct GeyserWaypoint {
    /// Locator bar tint - resolved once via `getWaypointColor()` and never
    /// changed afterwards (matches Java: `color` has no setter).
    color: WaypointColor,
    /// The Bedrock entity this waypoint currently rides on: either the real
    /// player's UUID/geyser id (`send_list_packets = false`), or a synthetic
    /// one backed by a fake `PlayerListPacket` entry (`send_list_packets =
    /// true`).
    entity_uuid: Uuid,
    entity_id: i64,
    send_list_packets: bool,
    kind: WaypointKind,
    position: Vector3f,
    last_sent: Option<Vector3f>,
}

impl GeyserWaypoint {
    /// Ported from: `GeyserWaypoint(GeyserSession, Optional<PlayerEntity>, Color)`.
    fn new(
        session: &GeyserSession,
        player: Option<&PlayerEntity>,
        color: WaypointColor,
        kind: WaypointKind,
    ) -> Self {
        let (entity_uuid, entity_id, send_list_packets) = match player {
            Some(player) => (player.uuid(), player.geyser_id() as i64, false),
            None => (
                Uuid::new_v4(),
                session.entity_cache().read().next_entity_id() as i64,
                true,
            ),
        };

        Self {
            color,
            entity_uuid,
            entity_id,
            send_list_packets,
            kind,
            position: Vector3f::ZERO,
            last_sent: None,
        }
    }

    /// Ported from: `GeyserWaypoint.track(WaypointData data)`.
    fn track(&mut self, session: &GeyserSession, waypoint_id: &str, payload: WaypointPayload) {
        self.send_list_packet(session, PlayerListAction::Add(vec![self.build_entry()]));
        self.apply_payload(session, waypoint_id, payload);
        self.send_location_packet(session, false);
    }

    /// Ported from: `GeyserWaypoint.update(WaypointData data)`.
    fn update(&mut self, session: &GeyserSession, waypoint_id: &str, payload: WaypointPayload) {
        self.apply_payload(session, waypoint_id, payload);
        self.send_location_packet(session, false);
    }

    /// Ported from: `GeyserWaypoint.untrack()`.
    fn untrack(&self, session: &GeyserSession) {
        let packet = PlayerLocationPacket::hide(self.entity_id);
        session.send_packet(&packet);
        self.send_list_packet(session, PlayerListAction::Remove(vec![self.entity_uuid]));
    }

    /// Ported from: `GeyserWaypoint.setPlayer(PlayerEntity entity)`.
    fn set_player(&mut self, session: &GeyserSession, entity: Option<&PlayerEntity>) {
        if self.send_list_packets {
            let Some(entity) = entity else {
                return;
            };
            // We're already emulating the waypoint with player list packets -
            // stop doing that and switch to the real entity.
            self.untrack(session);
            self.entity_id = entity.geyser_id() as i64;
            self.entity_uuid = entity.uuid();
            self.send_list_packets = false;
            self.send_location_packet(session, true);
        } else if entity.is_none() {
            // Previously had an attached player, and now that player is gone.
            self.entity_id = session.entity_cache().read().next_entity_id() as i64;
            self.entity_uuid = Uuid::new_v4();
            self.send_list_packets = true;
            self.send_list_packet(session, PlayerListAction::Add(vec![self.build_entry()]));
            self.send_location_packet(session, true);
        }
    }

    /// Ported from: `AzimuthWaypoint.tick()` (the only `TickingWaypoint`
    /// implementation) - re-centers the marker on the player's current
    /// position and resends if it moved enough.
    fn tick(&mut self, session: &GeyserSession) {
        if let WaypointKind::Azimuth { angle } = self.kind {
            self.position = azimuth_position(session, angle);
            self.send_location_packet(session, false);
        }
    }

    /// Ported from: `CoordinatesWaypoint`/`ChunkWaypoint`/`AzimuthWaypoint`'s
    /// `setData(WaypointData data)` overrides, which each log a warning and
    /// no-op if handed data of the wrong concrete type.
    fn apply_payload(&mut self, session: &GeyserSession, waypoint_id: &str, payload: WaypointPayload) {
        if !self.kind.matches(payload) {
            tracing::warn!(
                "Received incorrect waypoint data {:?} for {} waypoint '{}'",
                payload,
                self.kind.name(),
                waypoint_id
            );
            return;
        }

        match payload {
            WaypointPayload::Vec3i { x, y, z } => {
                self.position = Vector3f::new(x as f32, y as f32, z as f32);
            }
            WaypointPayload::Chunk { chunk_x, chunk_z } => {
                let player_y = session.player_entity().position().y;
                self.position = Vector3f::new(
                    chunk_x as f32 * 16.0 + 8.0,
                    player_y,
                    chunk_z as f32 * 16.0 + 8.0,
                );
            }
            WaypointPayload::Azimuth { angle } => {
                self.kind = WaypointKind::Azimuth { angle };
                self.position = azimuth_position(session, angle);
            }
        }
    }

    /// Ported from: `GeyserWaypoint.sendLocationPacket(boolean force)`.
    fn send_location_packet(&mut self, session: &GeyserSession, force: bool) {
        let moved_enough = match self.last_sent {
            Some(last) => distance_squared(self.position, last) > 1.0,
            None => true,
        };
        if force || moved_enough {
            let packet = PlayerLocationPacket::coordinates(self.entity_id, self.position);
            session.send_packet(&packet);
            self.last_sent = Some(self.position);
        }
    }

    /// Ported from: `GeyserWaypoint.sendListPackets(PlayerListPacket.Action action)`.
    fn send_list_packet(&self, session: &GeyserSession, action: PlayerListAction) {
        if !self.send_list_packets {
            return;
        }
        let packet = PlayerListPacket { action };
        session.send_packet(&packet);
    }

    /// Builds the synthetic `PlayerListPacket.Entry` for this waypoint.
    ///
    /// Ported from: `GeyserWaypoint.sendListPackets()`'s entry construction -
    /// "Not sending a skin causes a player list entry to be invalid, leading
    /// to waypoints not showing" (GeyserMC/Geyser@a44113a99).
    fn build_entry(&self) -> PlayerListEntry {
        PlayerListEntry {
            uuid: self.entity_uuid,
            entity_id: self.entity_id,
            name: String::new(),
            xuid: String::new(),
            platform_chat_id: String::new(),
            build_platform: 0,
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

/// Ported from: `AzimuthWaypoint.updatePosition()` - "Unintuitively, the
/// delta x corresponds to the sin of the angle, and delta z to the cos".
fn azimuth_position(session: &GeyserSession, angle: f32) -> Vector3f {
    let player_position = session.player_entity().position();
    let dx = -(angle.sin() * WaypointKind::AZIMUTH_DISTANCE);
    let dz = angle.cos() * WaypointKind::AZIMUTH_DISTANCE;
    Vector3f::new(player_position.x + dx, player_position.y, player_position.z + dz)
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
    (((hilo >> 32) as i32)) ^ (hilo as i32)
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
}

impl WaypointCache {
    /// Create a new waypoint cache
    pub fn new() -> Self {
        Self {
            waypoints: HashMap::new(),
            waypoint_colors: HashMap::new(),
        }
    }

    /// Handle a tracked waypoint packet
    ///
    /// Ported from: `WaypointCache.handlePacket(ClientboundTrackedWaypointPacket)`
    /// (the locatorBar game rule send is handled by the caller,
    /// `GeyserSession::handle_waypoint`, matching upstream).
    pub fn handle_packet(&mut self, session: &GeyserSession, operation: WaypointOperation, waypoint: WaypointData) {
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
        let player = uuid.and_then(|id| session.entity_cache().read().get_player_entity(&id));

        match waypoint.payload {
            None => {
                // Java type EMPTY -> `GeyserWaypoint.create()` returns null.
                // If linked to a player, tell Bedrock to hide them so it
                // doesn't fall back to auto-showing players in render
                // distance (which Java doesn't do).
                if let Some(player) = player {
                    let packet = PlayerLocationPacket::hide(player.geyser_id() as i64);
                    session.send_packet(&packet);
                }
            }
            Some(payload) => {
                let Some(kind) = kind_for_payload(payload) else {
                    return;
                };
                let color = resolve_waypoint_color(&waypoint);
                let mut tracked = GeyserWaypoint::new(session, player.as_deref(), color, kind);

                if let Some(uuid) = uuid {
                    self.waypoint_colors.insert(uuid, color);
                }
                if let Some(ref player) = player {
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
        if let (Some(tracked), Some(payload)) = (self.waypoints.get_mut(&waypoint_id), waypoint.payload) {
            tracked.update(session, &waypoint_id, payload);
        }
    }

    /// Ported from: `WaypointCache.untrack(TrackedWaypoint waypoint)`.
    fn untrack(&mut self, session: &GeyserSession, waypoint: &WaypointData) {
        let waypoint_id = waypoint.identity.cache_key();
        if let Some(tracked) = self.waypoints.remove(&waypoint_id) {
            tracked.untrack(session);
        }
        if let Some(uuid) = waypoint.identity.uuid() {
            self.waypoint_colors.remove(&uuid);
        }
    }

    /// Ported from: `WaypointCache.updatePlayerEntry(PlayerEntity player)`.
    fn update_player_entry(&self, session: &GeyserSession, player: &PlayerEntity) {
        if !player.is_listed() {
            return;
        }

        let remove_packet = PlayerListPacket {
            action: PlayerListAction::Remove(vec![player.uuid()]),
        };
        session.send_packet(&remove_packet);

        let color = self.get_color(&player.uuid()).unwrap_or_default().to_argb();
        let entry = crate::skin::SkinManager::build_cached_entry(
            session,
            player.uuid(),
            &player.username().unwrap_or_default(),
            player.geyser_id(),
            player.textures_property().as_deref(),
            color,
        );
        let add_packet = PlayerListPacket {
            action: PlayerListAction::Add(vec![crate::translator::protocol::java::player_info_update::convert_to_protocol_entry(&entry)]),
        };
        session.send_packet(&add_packet);
    }

    /// Get waypoint color for a player UUID
    pub fn get_color(&self, uuid: &Uuid) -> Option<WaypointColor> {
        self.waypoint_colors.get(uuid).copied()
    }

    /// Handle a player becoming listed (visible in tab list)
    ///
    /// Ported from: `WaypointCache.listPlayer(PlayerEntity player)`.
    pub fn list_player(&mut self, session: &GeyserSession, player: &PlayerEntity) {
        let key = player.uuid().to_string();
        if let Some(tracked) = self.waypoints.get_mut(&key) {
            tracked.set_player(session, Some(player));
        } else {
            // Bedrock auto-shows players in render distance on the locator
            // bar; Java doesn't, so explicitly hide them.
            let packet = PlayerLocationPacket::hide(player.geyser_id() as i64);
            session.send_packet(&packet);
        }
    }

    /// Handle a player becoming unlisted (removed from tab list)
    ///
    /// Ported from: `WaypointCache.unlistPlayer(PlayerEntity player)`.
    pub fn unlist_player(&mut self, session: &GeyserSession, player: &PlayerEntity) {
        let key = player.uuid().to_string();
        if let Some(tracked) = self.waypoints.get_mut(&key) {
            tracked.set_player(session, None);
        }
    }

    /// Check if any waypoints are being tracked
    pub fn is_empty(&self) -> bool {
        self.waypoints.is_empty()
    }

    /// Get the number of tracked waypoints
    pub fn len(&self) -> usize {
        self.waypoints.len()
    }

    /// Clear all waypoints
    ///
    /// Note: Use `GeyserSession::clear_waypoints()` to also send the locatorBar game rule update
    pub fn clear(&mut self) {
        self.waypoints.clear();
        self.waypoint_colors.clear();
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
    use super::*;
    use crate::translator::protocol::java::tracked_waypoint::WaypointIdentity;

    #[test]
    fn test_waypoint_color_argb_opaque() {
        let color = WaypointColor { r: 10, g: 20, b: 30 };
        assert_eq!(color.to_argb(), 0xFF0A141E);
    }

    #[test]
    fn test_waypoint_color_default_white() {
        assert_eq!(WaypointColor::default(), WaypointColor { r: 255, g: 255, b: 255 });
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
                color: Some(0x00FF00),
            },
            payload: Some(WaypointPayload::Vec3i { x: 0, y: 0, z: 0 }),
        };
        assert_eq!(resolve_waypoint_color(&waypoint), WaypointColor { r: 0, g: 255, b: 0 });
    }

    #[test]
    fn test_distance_squared() {
        let a = Vector3f::new(0.0, 0.0, 0.0);
        let b = Vector3f::new(3.0, 4.0, 0.0);
        assert_eq!(distance_squared(a, b), 25.0);
    }

    #[test]
    fn test_kind_for_payload() {
        assert_eq!(
            kind_for_payload(WaypointPayload::Vec3i { x: 0, y: 0, z: 0 }),
            Some(WaypointKind::Coordinates)
        );
        assert_eq!(
            kind_for_payload(WaypointPayload::Chunk { chunk_x: 0, chunk_z: 0 }),
            Some(WaypointKind::Chunk)
        );
        assert_eq!(
            kind_for_payload(WaypointPayload::Azimuth { angle: 1.0 }),
            Some(WaypointKind::Azimuth { angle: 1.0 })
        );
    }
}
