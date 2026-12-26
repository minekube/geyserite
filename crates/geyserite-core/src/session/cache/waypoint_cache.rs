//! Waypoint cache for tracked waypoint markers
//!
//! Ported from: org/geysermc/geyser/session/cache/waypoint/WaypointCache.java,
//!              org/geysermc/geyser/session/cache/waypoint/GeyserWaypoint.java,
//!              org/geysermc/geyser/session/cache/waypoint/CoordinatesWaypoint.java,
//!              org/geysermc/geyser/session/cache/waypoint/ChunkWaypoint.java,
//!              org/geysermc/geyser/session/cache/waypoint/AzimuthWaypoint.java,
//!              org/geysermc/geyser/session/cache/waypoint/TickingWaypoint.java,
//!              org/geysermc/geyser/session/cache/waypoint/WaypointUpdateFlags.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/waypoint/WaypointCache.java
//!
//! Manages the markers on the locator bar, which can follow any entity.

use std::collections::HashMap;
use std::num::NonZeroU64;
use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    LocatorBarAction, LocatorBarPacket, LocatorBarPayload, LocatorBarWaypoint,
    LocatorBarWorldPosition,
};
use bedrock_protocol_rs::types::Vector3f;
use geyserite_api::{
    CustomWaypointStyle, EventBus, Identifier, SessionDefineCustomWaypointsEvent,
    VanillaWaypointStyle,
};
use uuid::Uuid;

use crate::entity::Entity;
use crate::event::GeyserEventBus;
use crate::registry::Registries;
use crate::session::lifecycle::SessionConnection;
use crate::session::GeyserSession;
use crate::translator::protocol::java::tracked_waypoint::{
    color_to_argb, WaypointData, WaypointIdentity, WaypointPayload,
};

mod update_flags {
    pub const WORLD_POS: i32 = 1;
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
    const AZIMUTH_DISTANCE: f64 = i32::MAX as f32 as f64;
}

/// A single tracked waypoint's Bedrock-side send state.
///
/// Ported from: `GeyserWaypoint` - the abstract base every concrete waypoint
/// type (`CoordinatesWaypoint`/`ChunkWaypoint`/`AzimuthWaypoint`) extends.
///
/// On a server with a locator bar everybody has one of each other player, so it only has what can't be
/// told from the rest. `group` is the UUID of the waypoint for the client, see [`Key::group`].
struct GeyserWaypoint {
    /// Locator bar tint - resolved once via `getWaypointColor()` and never
    /// changed afterwards (matches Java: `color` has no setter).
    color: WaypointColor,
    /// The client moves the waypoint itself if it knows the entity. Ids of entities are never 0.
    entity_id: Option<NonZeroU64>,
    style: Arc<NamedStyle>,
    kind: WaypointKind,
    position: Vector3f,
    /// The dimension the player was in when the position was set
    dimension: i32,
    /// How far away the player was from it then, which chooses the texture and its size
    distance: f32,
    last_sent: Option<Vector3f>,
}

/// The style of a waypoint, which nearly always is the same for all of them
struct NamedStyle {
    style: Arc<dyn CustomWaypointStyle>,
    identifier: Identifier,
}

impl NamedStyle {
    /// Ported from: the rest of `GeyserWaypoint.setPosition(Vector3f)`
    fn texture_and_size(&self, distance: f32) -> (String, (f32, f32)) {
        let texture = self.style.texture_path(&self.identifier, distance);
        let mut size = self.style.texture_size(&self.identifier, distance);
        if size.0 < 0.0 || size.1 < 0.0 {
            tracing::warn!("Custom waypoint style returned a negative texture size");
            size = (0.0, 0.0);
        }
        (format!("textures/{texture}"), size)
    }
}

impl GeyserWaypoint {
    /// Without a position, which comes with [`Self::track`]
    ///
    /// Ported from: `GeyserWaypoint(GeyserSession, UUID, CustomWaypointStyle,
    /// Identifier, Color, Optional<Entity>)`.
    fn new(style: Arc<NamedStyle>, entity_id: Option<NonZeroU64>, color: WaypointColor, kind: WaypointKind) -> Self {
        Self {
            color,
            entity_id,
            style,
            kind,
            position: Vector3f::ZERO,
            dimension: 0,
            distance: 0.0,
            last_sent: None,
        }
    }

    /// Ported from: `GeyserWaypoint.track(WaypointData data)`.
    fn track(&mut self, session: &GeyserSession, group: Uuid, payload: WaypointPayload) {
        self.apply_payload(session, payload);
        self.send_track_packets(session, group, true);
    }

    /// Ported from: `GeyserWaypoint.update(WaypointData data)`.
    fn update(&mut self, session: &GeyserSession, group: Uuid, payload: WaypointPayload) {
        self.apply_payload(session, payload);
        self.send_location_packet(session, group);
    }

    /// Ported from: `GeyserWaypoint.untrack()`.
    fn untrack(&mut self, session: &GeyserSession, group: Uuid) {
        self.send_track_packets(session, group, false);
        self.last_sent = None;
    }

    /// Ported from: `GeyserWaypoint.setEntity(Entity entity)`.
    fn set_entity(&mut self, session: &GeyserSession, group: Uuid, entity: Option<&dyn Entity>) {
        self.untrack(session, group);
        self.entity_id = entity.and_then(|entity| NonZeroU64::new(entity.geyser_id()));
        self.send_track_packets(session, group, true);
    }

    /// Ported from: `AzimuthWaypoint.tick()` (the only `TickingWaypoint`
    /// implementation) - re-centers the marker on the player's current
    /// position and resends if it moved enough.
    fn tick(&mut self, session: &GeyserSession, group: Uuid) {
        if let WaypointKind::Azimuth { angle } = self.kind {
            self.set_position(session, azimuth_position(session, angle));
            self.send_location_packet(session, group);
        }
    }

    /// Ported from: `CoordinatesWaypoint`/`ChunkWaypoint`/`AzimuthWaypoint`'s
    /// `setData(WaypointData data)` overrides, which each log a warning and
    /// no-op if handed data of the wrong concrete type.
    fn apply_payload(&mut self, session: &GeyserSession, payload: WaypointPayload) {
        if !self.kind.matches(payload) {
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

        let player_position = session.player_entity().position();
        let dx = player_position.x - position.x;
        let dy = player_position.y - position.y;
        let dz = player_position.z - position.z;
        self.distance = (dx * dx + dy * dy + dz * dz).sqrt();
    }

    /// Ported from: `GeyserWaypoint.sendLocationPacket()`.
    fn send_location_packet(&mut self, session: &GeyserSession, group: Uuid) {
        let moved_enough = match self.last_sent {
            Some(last) => distance_squared(self.position, last) > 1.0,
            None => true,
        };
        if moved_enough {
            let flags = update_flags::WORLD_POS | update_flags::TEXTURE_PATH | update_flags::ICON_SIZE;
            self.send_locator_packet(session, group, LocatorBarAction::Update, flags);
            self.last_sent = Some(self.position);
        }
    }

    /// Ported from: `GeyserWaypoint.sendTrackPackets(boolean add)`.
    fn send_track_packets(&self, session: &GeyserSession, group: Uuid, add: bool) {
        let (action, flags) =
            if add { (LocatorBarAction::Add, update_flags::ALL) } else { (LocatorBarAction::Remove, 0) };
        self.send_locator_packet(session, group, action, flags);
    }

    fn send_locator_packet(
        &self,
        session: &GeyserSession,
        group: Uuid,
        action_flag: LocatorBarAction,
        update_flag: i32,
    ) {
        let (texture_path, icon_size) = self.style.texture_and_size(self.distance);
        let packet = LocatorBarPacket {
            waypoints: vec![LocatorBarPayload {
                group_handle: group,
                waypoint: LocatorBarWaypoint {
                    update_flag,
                    visible: Some(true),
                    world_position: Some(LocatorBarWorldPosition {
                        position: (self.position.x, self.position.y, self.position.z),
                        dimension: self.dimension,
                    }),
                    texture_id: None,
                    texture_path: Some(texture_path),
                    icon_size: Some(icon_size),
                    color: Some(self.color.to_argb()),
                    client_position_authority: Some(self.entity_id.is_some()),
                    entity_unique_id: self.entity_id.map(|id| id.get() as i64),
                },
                action_flag,
            }],
        };
        session.send_packet(&packet);
    }

}

fn distance_squared(a: Vector3f, b: Vector3f) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    let dz = a.z - b.z;
    dx * dx + dy * dy + dz * dz
}

/// What Java knows a waypoint by, which is the text of its id. Nearly all of them are UUIDs, and a text that
/// is exactly what a UUID looks like is the same key.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Key {
    Uuid(Uuid),
    Text(Box<str>),
}

impl Key {
    fn new(identity: &WaypointIdentity) -> Self {
        match identity {
            WaypointIdentity::Uuid(uuid) => Self::Uuid(*uuid),
            WaypointIdentity::Id(id) => match Uuid::parse_str(id) {
                Ok(uuid) if uuid.to_string() == *id => Self::Uuid(uuid),
                _ => Self::Text(id.as_str().into()),
            },
        }
    }

    /// Bedrock needs a UUID, but servers may use any text as the id
    fn group(&self) -> Option<Uuid> {
        match self {
            Self::Uuid(uuid) => Some(*uuid),
            Self::Text(id) => Uuid::parse_str(id).ok(),
        }
    }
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
    waypoints: HashMap<Key, GeyserWaypoint>,
    /// The styles of these waypoints
    used_styles: HashMap<Identifier, Arc<NamedStyle>>,
    waypoint_styles: HashMap<Identifier, Arc<dyn CustomWaypointStyle>>,
    vanilla_default: Arc<dyn CustomWaypointStyle>,
}

impl WaypointCache {
    /// Create a new waypoint cache
    pub fn new() -> Self {
        Self {
            waypoints: HashMap::new(),
            used_styles: HashMap::new(),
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
        let mut cache = session.waypoint_cache();
        cache.waypoint_styles = event.into_styles();
        // Waypoints that are there already keep theirs
        cache.used_styles.clear();
    }

    /// The style with this name, which the vanilla one stands in for if nobody defined it
    fn style(&mut self, identifier: Identifier) -> Arc<NamedStyle> {
        let used = self.used_styles.entry(identifier).or_insert_with_key(|identifier| {
            let style = self.waypoint_styles.get(identifier).unwrap_or(&self.vanilla_default);
            Arc::new(NamedStyle { style: style.clone(), identifier: identifier.clone() })
        });
        used.clone()
    }

    /// Handle a tracked waypoint packet
    ///
    /// Ported from: `WaypointCache.handlePacket(ClientboundTrackedWaypointPacket)`
    pub fn handle_packet(
        &mut self,
        session: &GeyserSession,
        operation: WaypointOperation,
        waypoint: WaypointData,
    ) {
        match operation {
            WaypointOperation::Track => self.track(session, waypoint),
            WaypointOperation::Untrack => self.untrack(session, &Key::new(&waypoint.identity)),
            WaypointOperation::Update => self.update(session, &waypoint),
        }
    }

    /// Ported from: `WaypointCache.track(TrackedWaypoint waypoint)`.
    fn track(&mut self, session: &GeyserSession, waypoint: WaypointData) {
        let key = Key::new(&waypoint.identity);
        self.untrack(session, &key);

        let uuid = waypoint.identity.uuid();
        let player = session.player_entity().base();
        let entity = match uuid {
            // The own player isn't one of the entities
            Some(uuid) if uuid == player.uuid() => NonZeroU64::new(player.geyser_id()),
            Some(uuid) => {
                let entity = session.entity_cache().read().get_entity_by_uuid(&uuid);
                entity.and_then(|entity| NonZeroU64::new(entity.geyser_id()))
            }
            None => None,
        };

        // Java can't show these either
        let Some(group) = key.group() else {
            tracing::error!("The id of a waypoint isn't a UUID (identifier=redacted)");
            return;
        };

        // An empty waypoint isn't on the locator bar
        let Some(payload) = waypoint.payload else { return };
        let Some(kind) = kind_for_payload(payload) else { return };
        let color = resolve_waypoint_color(&waypoint);
        let style_identifier = Identifier::parse(&waypoint.icon.style).unwrap_or_else(|_| {
            tracing::warn!("Invalid waypoint style identifier (identifier=redacted)");
            Identifier::minecraft("default").expect("the vanilla identifier is valid")
        });
        let mut tracked = GeyserWaypoint::new(self.style(style_identifier), entity, color, kind);
        tracked.track(session, group, payload);
        self.waypoints.insert(key, tracked);
    }

    /// Ported from: `WaypointCache.update(TrackedWaypoint waypoint)`.
    fn update(&mut self, session: &GeyserSession, waypoint: &WaypointData) {
        let key = Key::new(&waypoint.identity);
        let tracked = self.waypoints.get_mut(&key);
        if let (Some(tracked), Some(group), Some(payload)) = (tracked, key.group(), waypoint.payload) {
            tracked.update(session, group, payload);
        }
    }

    /// Ported from: `WaypointCache.untrack(TrackedWaypoint waypoint)`.
    fn untrack(&mut self, session: &GeyserSession, key: &Key) {
        let (Some(mut tracked), Some(group)) = (self.waypoints.remove(key), key.group()) else { return };
        tracked.untrack(session, group);
        // Only we and the waypoint have it, so nobody else uses it. A server can name any number of styles.
        if Arc::strong_count(&tracked.style) == 2 {
            self.used_styles.remove(&tracked.style.identifier);
        }
    }

    /// Ported from: `WaypointCache.addEntity(Entity entity)`.
    pub fn add_entity(&mut self, session: &GeyserSession, entity: &dyn Entity) {
        if entity.uuid().is_nil() {
            return;
        }
        if let Some(tracked) = self.waypoints.get_mut(&Key::Uuid(entity.uuid())) {
            tracked.set_entity(session, entity.uuid(), Some(entity));
        }
    }

    /// Ported from: `WaypointCache.removeEntity(Entity entity)`.
    pub fn remove_entity(&mut self, session: &GeyserSession, uuid: Uuid) {
        if uuid.is_nil() {
            return;
        }
        if let Some(tracked) = self.waypoints.get_mut(&Key::Uuid(uuid)) {
            tracked.set_entity(session, uuid, None);
        }
    }

    /// Check if any waypoints are being tracked
    pub fn is_empty(&self) -> bool {
        self.waypoints.is_empty()
    }

    /// Clear all waypoints
    pub fn clear(&mut self) {
        self.waypoints = HashMap::new();
        self.used_styles.clear();
    }

    /// Tick the waypoint cache (for animations, updates, etc.)
    ///
    /// Ported from: `WaypointCache.tick()`.
    pub fn tick(&mut self, session: &GeyserSession) {
        for (key, tracked) in &mut self.waypoints {
            if let Some(group) = key.group() {
                tracked.tick(session, group);
            }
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
    fn string_waypoint_id_becomes_locator_group_uuid() {
        let uuid = Uuid::new_v4();
        let waypoint = WaypointData {
            identity: WaypointIdentity::Id(uuid.to_string()),
            icon: Default::default(),
            payload: Some(WaypointPayload::Vec3i { x: 0, y: 0, z: 0 }),
        };
        assert_eq!(Key::new(&waypoint.identity).group(), Some(uuid));
    }

    #[tokio::test]
    async fn ids_that_only_mean_the_same_uuid_are_different_waypoints() {
        let session = GeyserSession::for_test().await;
        let uuid = Uuid::from_u128(0xABC);
        let mut cache = WaypointCache::new();
        let mut handle = |operation, identity| {
            let payload = Some(WaypointPayload::Vec3i { x: 0, y: 0, z: 0 });
            cache.handle_packet(&session, operation, WaypointData { identity, icon: Default::default(), payload });
            let sent = session.take_sent::<LocatorBarPacket>();
            assert!(sent.iter().all(|packet| packet.waypoints[0].group_handle == uuid));
            (cache.waypoints.len(), sent.len())
        };
        let upper_case = || WaypointIdentity::Id(uuid.to_string().to_uppercase());
        assert_eq!(handle(WaypointOperation::Track, WaypointIdentity::Uuid(uuid)), (1, 1));
        // The same text, so it replaces the one from before
        assert_eq!(handle(WaypointOperation::Track, WaypointIdentity::Id(uuid.to_string())), (1, 2));
        assert_eq!(handle(WaypointOperation::Track, upper_case()), (2, 1));
        assert_eq!(handle(WaypointOperation::Untrack, WaypointIdentity::Uuid(uuid)), (1, 1));
        assert_eq!(handle(WaypointOperation::Untrack, upper_case()), (0, 1));
    }

    #[tokio::test]
    async fn styles_are_only_kept_while_a_waypoint_has_them() {
        let session = GeyserSession::for_test().await;
        let mut cache = WaypointCache::new();
        let mut handle = |operation, id, style: &str| {
            let icon = crate::translator::protocol::java::tracked_waypoint::WaypointIcon {
                style: style.to_string(),
                ..Default::default()
            };
            let identity = WaypointIdentity::Uuid(Uuid::from_u128(id));
            let payload = Some(WaypointPayload::Azimuth { angle: 1.0 });
            cache.handle_packet(&session, operation, WaypointData { identity, icon, payload });
            cache.used_styles.len()
        };
        for index in 0..10 {
            assert_eq!(handle(WaypointOperation::Track, 1, &format!("test:style{index}")), 1);
        }
        assert_eq!(handle(WaypointOperation::Track, 2, "test:style9"), 1);
        assert_eq!(handle(WaypointOperation::Untrack, 1, ""), 1);
        assert_eq!(handle(WaypointOperation::Untrack, 2, ""), 0);
    }

    /// There is one for each other player on the server
    #[test]
    fn a_waypoint_is_small() {
        assert!(size_of::<(Key, GeyserWaypoint)>() <= 88, "{}", size_of::<(Key, GeyserWaypoint)>());
    }

    /// Every version we support has the packet of the locator bar
    #[tokio::test]
    async fn waypoints_follow_an_entity_and_go_away() {
        let session = GeyserSession::shared_for_test().await;
        let uuid = Uuid::from_u128(5);
        let waypoint = || WaypointData {
            identity: WaypointIdentity::Uuid(uuid),
            icon: Default::default(),
            payload: Some(WaypointPayload::Vec3i { x: 1, y: 2, z: 3 }),
        };
        let sent = || {
            let packets = session.take_sent::<LocatorBarPacket>();
            let sent = packets.iter().flat_map(|packet| &packet.waypoints).map(|it| {
                assert_eq!(it.group_handle, uuid);
                (it.action_flag, it.waypoint.update_flag, it.waypoint.entity_unique_id)
            });
            sent.collect::<Vec<_>>()
        };
        for version in crate::network::SUPPORTED_PROTOCOLS {
            session.upstream().write().set_protocol_version(version.protocol);
            session.handle_waypoint(WaypointOperation::Track, waypoint());
            assert_eq!(sent(), [(LocatorBarAction::Add, update_flags::ALL, None)]);
            session.handle_waypoint(WaypointOperation::Update, waypoint());
            assert_eq!(sent(), [(LocatorBarAction::Update, 0b001101, None)]);
            session.handle_waypoint(WaypointOperation::Untrack, waypoint());
            assert_eq!(sent(), [(LocatorBarAction::Remove, 0, None)]);
        }
        assert!(session.waypoint_cache().is_empty());
    }

    #[test]
    fn native_update_flags_match_cloudburst_layout() {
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
