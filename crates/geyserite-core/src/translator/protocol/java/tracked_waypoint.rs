//! Java tracked waypoint translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaTrackedWaypointTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaTrackedWaypointTranslator.java
//!
//! Handles tracked waypoint updates (locator bar markers).
//!
//! The wire shape mirrors MCProtocolLib's `TrackedWaypoint`/`WaypointData` records
//! (`org/geysermc/mcprotocollib/protocol/data/game/level/waypoint/`): a waypoint is
//! identified by either a `UUID` (usually another tracked player) or a free-form
//! string `id`, never both, carries an optional icon color, and carries positional
//! `data` that is `None` only for the `EMPTY` type.
//!
//! Note: decoding `ClientboundTrackedWaypointPacket` off the wire in
//! `geyserite-protocol-java` (and dispatching it to `JavaTrackedWaypointTranslator`)
//! is not yet wired up - see `crates/geyserite-protocol-java/src/minecraft_codec.rs`
//! ("IDs 133-136: Skip"). This module/translator is therefore not reachable from a
//! live session yet; that decode/dispatch wiring is out of scope here (touching
//! `geyserite-protocol-java` is out of scope for this change) and is left as a
//! follow-up. What *is* ported here is the full cache + Bedrock packet-sending
//! behavior this translator hands off to (`GeyserSession::handle_waypoint`).

use uuid::Uuid;

use crate::session::cache::{WaypointColor, WaypointOperation};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Icon associated with a waypoint.
///
/// Ported from: `TrackedWaypoint.Icon` (style, color) in MCProtocolLib.
/// `style` (a resource key for the marker's icon) is intentionally omitted -
/// it is decorative only and unused by `GeyserWaypoint`/`WaypointCache` in
/// upstream (only `icon.color()` feeds into `getWaypointColor()`).
#[derive(Debug, Clone, Copy, Default)]
pub struct WaypointIcon {
    /// Optional RGB color override (alpha is always opaque on the wire).
    pub color: Option<u32>,
}

/// Raw positional payload for a waypoint.
///
/// Ported from: `Vec3iWaypointData`, `ChunkWaypointData`, `AzimuthWaypointData`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WaypointPayload {
    /// Exact world coordinates.
    Vec3i { x: i32, y: i32, z: i32 },
    /// A chunk column (marker appears at the chunk's horizontal center).
    Chunk { chunk_x: i32, chunk_z: i32 },
    /// A direction, in radians, from the local player (marker always appears
    /// at a fixed distance along that bearing and keeps re-centering as the
    /// player moves - see `WaypointCache::tick`).
    Azimuth { angle: f32 },
}

/// Identifies a waypoint: either a linked entity's UUID, or a free-form string id.
///
/// Ported from: `TrackedWaypoint(uuid, id, ...)` - the wire format encodes
/// exactly one of the two (a leading boolean selects which), never both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaypointIdentity {
    /// Linked to a specific entity (typically another tracked player).
    Uuid(Uuid),
    /// A server-assigned string id (e.g. for map-marker-style waypoints).
    Id(String),
}

impl WaypointIdentity {
    /// The cache lookup key for this identity.
    ///
    /// Ported from: `WaypointCache.waypointId()` -
    /// `Optional.ofNullable(waypoint.uuid()).map(UUID::toString).orElse(waypoint.id())`.
    pub fn cache_key(&self) -> String {
        match self {
            WaypointIdentity::Uuid(uuid) => uuid.to_string(),
            WaypointIdentity::Id(id) => id.clone(),
        }
    }

    /// The linked UUID, if this identity is UUID-based.
    pub fn uuid(&self) -> Option<Uuid> {
        match self {
            WaypointIdentity::Uuid(uuid) => Some(*uuid),
            WaypointIdentity::Id(_) => None,
        }
    }
}

/// A single tracked waypoint as decoded from the Java packet.
///
/// Ported from: `TrackedWaypoint(uuid, id, icon, type, data)`.
#[derive(Debug, Clone)]
pub struct WaypointData {
    /// Identity (UUID or string id).
    pub identity: WaypointIdentity,
    /// Icon color, if the server specified one.
    pub icon: WaypointIcon,
    /// Positional payload. `None` corresponds to Java's `EMPTY` type - the
    /// waypoint should not appear on the locator bar at all.
    pub payload: Option<WaypointPayload>,
}

/// Java tracked waypoint packet
///
/// Ported from: `ClientboundTrackedWaypointPacket` - the `waypoint` field is
/// always present regardless of operation (Java never sends a null waypoint,
/// even for `UNTRACK` - the identity is still needed to find the cache entry).
#[derive(Debug, Clone)]
pub struct ClientboundTrackedWaypointPacket {
    /// Operation type
    pub operation: WaypointOperation,
    /// Waypoint data
    pub waypoint: WaypointData,
}

/// Translator for Java tracked waypoint packets
pub struct JavaTrackedWaypointTranslator;

impl PacketTranslator<ClientboundTrackedWaypointPacket> for JavaTrackedWaypointTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundTrackedWaypointPacket) {
        tracing::debug!(
            "Tracked waypoint '{}' ({:?}, payload={:?})",
            packet.waypoint.identity.cache_key(),
            packet.operation,
            packet.waypoint.payload
        );

        // Ported from: JavaTrackedWaypointTranslator.translate() -
        // `session.getWaypointCache().handlePacket(packet)`.
        session.handle_waypoint(packet.operation, packet.waypoint);
    }
}

impl JavaTrackedWaypointTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaTrackedWaypointTranslator {
    fn default() -> Self {
        Self::new()
    }
}

/// Compute the ARGB value of a resolved waypoint color.
pub(crate) fn color_to_argb(color: WaypointColor) -> u32 {
    0xFF00_0000 | ((color.r as u32) << 16) | ((color.g as u32) << 8) | (color.b as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundTrackedWaypointPacket {
            operation: WaypointOperation::Track,
            waypoint: WaypointData {
                identity: WaypointIdentity::Id("test".to_string()),
                icon: WaypointIcon { color: Some(0xFF0000) },
                payload: Some(WaypointPayload::Vec3i { x: 0, y: 64, z: 0 }),
            },
        };
        assert!(packet.waypoint.payload.is_some());
    }

    #[test]
    fn test_empty_waypoint() {
        let packet = ClientboundTrackedWaypointPacket {
            operation: WaypointOperation::Untrack,
            waypoint: WaypointData {
                identity: WaypointIdentity::Id("test".to_string()),
                icon: WaypointIcon::default(),
                payload: None,
            },
        };
        assert!(packet.waypoint.payload.is_none());
    }

    #[test]
    fn test_identity_cache_key() {
        let uuid = Uuid::new_v4();
        assert_eq!(WaypointIdentity::Uuid(uuid).cache_key(), uuid.to_string());
        assert_eq!(WaypointIdentity::Id("abc".to_string()).cache_key(), "abc");
    }
}
