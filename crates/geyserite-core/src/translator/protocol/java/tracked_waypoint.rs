//! Java tracked waypoint translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaTrackedWaypointTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaTrackedWaypointTranslator.java
//!
//! Handles tracked waypoint updates (map markers, etc.).

use crate::session::cache::{
    Waypoint, WaypointColor, WaypointOperation, WaypointType as CacheWaypointType,
};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Waypoint data
#[derive(Debug, Clone)]
pub struct WaypointData {
    /// Waypoint ID
    pub id: String,
    /// X position
    pub x: f64,
    /// Y position
    pub y: f64,
    /// Z position
    pub z: f64,
    /// Waypoint type
    pub waypoint_type: WaypointType,
    /// Optional player UUID
    pub uuid: Option<uuid::Uuid>,
    /// Optional color (ARGB format from Java's Icon)
    pub color: Option<u32>,
}

/// Waypoint types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaypointType {
    /// Player waypoint
    Player,
    /// Coordinates waypoint
    Coordinates,
    /// Azimuth waypoint
    Azimuth,
    /// Chunk waypoint
    Chunk,
    /// Empty (hidden) waypoint
    Empty,
}

impl WaypointType {
    fn to_cache_type(&self) -> CacheWaypointType {
        match self {
            Self::Player => CacheWaypointType::Player,
            Self::Coordinates => CacheWaypointType::Coordinates,
            Self::Azimuth => CacheWaypointType::Azimuth,
            Self::Chunk => CacheWaypointType::Chunk,
            Self::Empty => CacheWaypointType::Empty,
        }
    }
}

/// Java tracked waypoint packet
#[derive(Debug, Clone)]
pub struct ClientboundTrackedWaypointPacket {
    /// Operation type
    pub operation: WaypointOperation,
    /// Waypoint data
    pub waypoint: Option<WaypointData>,
}

/// Translator for Java tracked waypoint packets
pub struct JavaTrackedWaypointTranslator;

impl PacketTranslator<ClientboundTrackedWaypointPacket> for JavaTrackedWaypointTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundTrackedWaypointPacket) {
        if let Some(ref wp) = packet.waypoint {
            tracing::debug!(
                "Tracked waypoint '{}' ({:?}) at ({}, {}, {})",
                wp.id,
                packet.operation,
                wp.x,
                wp.y,
                wp.z
            );
        } else {
            tracing::debug!("Waypoint operation {:?} with no data", packet.operation);
        }

        // Convert packet waypoint to cache waypoint
        let cache_waypoint = packet.waypoint.map(|wp| {
            // Convert optional ARGB color to WaypointColor
            let color = wp.color.map(|argb| {
                WaypointColor {
                    r: ((argb >> 16) & 0xFF) as u8,
                    g: ((argb >> 8) & 0xFF) as u8,
                    b: (argb & 0xFF) as u8,
                }
            }).unwrap_or_default();

            Waypoint {
                id: wp.id,
                uuid: wp.uuid,
                waypoint_type: wp.waypoint_type.to_cache_type(),
                x: wp.x,
                y: wp.y,
                z: wp.z,
                color,
            }
        });

        // Handle waypoint through the waypoint cache
        session.handle_waypoint(packet.operation, cache_waypoint);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundTrackedWaypointPacket {
            operation: WaypointOperation::Track,
            waypoint: Some(WaypointData {
                id: "test".to_string(),
                x: 0.0,
                y: 64.0,
                z: 0.0,
                waypoint_type: WaypointType::Player,
                uuid: None,
                color: Some(0xFFFF0000), // Red
            }),
        };
        assert!(packet.waypoint.is_some());
    }

    #[test]
    fn test_remove_waypoint() {
        let packet = ClientboundTrackedWaypointPacket {
            operation: WaypointOperation::Untrack,
            waypoint: None,
        };
        assert!(packet.waypoint.is_none());
    }
}
