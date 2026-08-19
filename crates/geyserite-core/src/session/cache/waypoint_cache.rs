//! Waypoint cache for tracked waypoint markers
//!
//! Ported from: org/geysermc/geyser/session/cache/waypoint/WaypointCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/waypoint/WaypointCache.java
//!
//! Manages waypoint markers that appear on the locator bar.
//!
//! TODO: Blocked on PlayerListPacket/PlayerLocationPacket sending for waypoints.
//! `track`/`update`/`untrack` here only maintain the in-memory cache - the actual
//! Bedrock packets Java's GeyserWaypoint sends (PlayerListPacket to create a
//! synthetic player-list entry, PlayerLocationPacket to move it) are not yet
//! wired up. Because of this, GeyserMC/Geyser@a44113a99 ("Fix: Waypoints for
//! non-player entities (#6123)", which makes non-player waypoints send a
//! placeholder skin via `SkinProvider.EMPTY_SERIALIZED_SKIN` so Bedrock doesn't
//! reject the synthetic player-list entry) has no Rust equivalent to apply to -
//! there's no player-list entry being sent yet for this to fix. Port that base
//! packet-sending wiring first, then apply the a44113a99 delta on top of it.

use std::collections::HashMap;

use uuid::Uuid;

/// Waypoint operation type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaypointOperation {
    /// Start tracking a waypoint
    Track,
    /// Stop tracking a waypoint
    Untrack,
    /// Update an existing waypoint
    Update,
}

/// Waypoint type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaypointType {
    /// Player position waypoint
    Player,
    /// Fixed coordinates waypoint
    Coordinates,
    /// Compass/azimuth waypoint
    Azimuth,
    /// Chunk position waypoint
    Chunk,
    /// Empty (hidden) waypoint
    Empty,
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

/// A tracked waypoint
#[derive(Debug, Clone)]
pub struct Waypoint {
    /// Waypoint ID (string key or UUID string)
    pub id: String,
    /// Optional UUID (for player-linked waypoints)
    pub uuid: Option<Uuid>,
    /// Waypoint type
    pub waypoint_type: WaypointType,
    /// Position X
    pub x: f64,
    /// Position Y
    pub y: f64,
    /// Position Z
    pub z: f64,
    /// Waypoint color
    pub color: WaypointColor,
}

/// Cache for tracked waypoints
///
/// Based on Java's WaypointCache which stores waypoints by ID
/// and tracks player-waypoint associations for the locator bar.
pub struct WaypointCache {
    /// Waypoints by ID
    waypoints: HashMap<String, Waypoint>,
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
    pub fn handle_packet(&mut self, operation: WaypointOperation, waypoint: Option<Waypoint>) {
        match operation {
            WaypointOperation::Track => {
                if let Some(wp) = waypoint {
                    self.track(wp);
                }
            }
            WaypointOperation::Untrack => {
                if let Some(wp) = waypoint {
                    self.untrack(&wp.id, wp.uuid);
                }
            }
            WaypointOperation::Update => {
                if let Some(wp) = waypoint {
                    self.update(wp);
                }
            }
        }
    }

    /// Track a new waypoint
    fn track(&mut self, waypoint: Waypoint) {
        // Remove existing waypoint with same ID first
        self.waypoints.remove(&waypoint.id);

        // Store color by UUID if present
        if let Some(uuid) = waypoint.uuid {
            self.waypoint_colors.insert(uuid, waypoint.color);
        }

        tracing::debug!(
            "Tracking waypoint '{}' at ({}, {}, {})",
            waypoint.id,
            waypoint.x,
            waypoint.y,
            waypoint.z
        );

        self.waypoints.insert(waypoint.id.clone(), waypoint);
        // Note: locatorBar game rule update is sent by GeyserSession::handle_waypoint()
    }

    /// Update an existing waypoint
    ///
    /// Based on Java's GeyserWaypoint.update(WaypointData data) which sends
    /// a PlayerLocationPacket to update the waypoint position on Bedrock.
    ///
    /// # Note
    /// Java Geyser has specialized waypoint types (ChunkWaypoint, AzimuthWaypoint,
    /// TickingWaypoint) with custom update logic. Currently we use simple position
    /// updates which works for the common case.
    fn update(&mut self, waypoint: Waypoint) {
        if let Some(existing) = self.waypoints.get_mut(&waypoint.id) {
            tracing::debug!(
                "Updating waypoint '{}' to ({}, {}, {})",
                waypoint.id,
                waypoint.x,
                waypoint.y,
                waypoint.z
            );

            existing.x = waypoint.x;
            existing.y = waypoint.y;
            existing.z = waypoint.z;
            existing.waypoint_type = waypoint.waypoint_type;
            existing.color = waypoint.color;

            // GeyserWaypoint.update() sends PlayerLocationPacket to update position:
            // PlayerLocationPacket {
            //     type: Type::POSITION_TRACK,
            //     targetEntityId: waypoint.player_id (or fake player id),
            //     position: Vec3::new(x, y, z),
            // }
        }
    }

    /// Stop tracking a waypoint
    fn untrack(&mut self, id: &str, uuid: Option<Uuid>) {
        tracing::debug!("Untracking waypoint '{}'", id);

        self.waypoints.remove(id);
        if let Some(uuid) = uuid {
            self.waypoint_colors.remove(&uuid);
        }
        // Note: locatorBar game rule update is sent by GeyserSession::handle_waypoint()
    }

    /// Get a waypoint by ID
    pub fn get(&self, id: &str) -> Option<&Waypoint> {
        self.waypoints.get(id)
    }

    /// Get waypoint color for a player UUID
    pub fn get_color(&self, uuid: &Uuid) -> Option<WaypointColor> {
        self.waypoint_colors.get(uuid).copied()
    }

    /// Check if a player has an associated waypoint
    ///
    /// Based on Java's check for whether a player UUID has a tracked waypoint.
    pub fn has_waypoint_for_player(&self, player_uuid: &Uuid) -> bool {
        self.waypoints.contains_key(&player_uuid.to_string())
    }

    /// Handle a player becoming listed (visible in tab list)
    ///
    /// Based on Java's WaypointCache.listPlayer() method.
    /// Returns true if a HIDE packet should be sent for this player.
    ///
    /// When a player doesn't have a waypoint but becomes visible in the tab list,
    /// we need to tell Bedrock to hide them on the locator bar. Otherwise, Bedrock
    /// will auto-show players in render distance on the locator bar, which doesn't
    /// match Java's behavior.
    pub fn should_hide_on_list(&self, player_uuid: &Uuid) -> bool {
        // If the player doesn't have a waypoint, they should be hidden
        !self.has_waypoint_for_player(player_uuid)
    }

    /// Handle a player becoming unlisted (removed from tab list or visibility)
    ///
    /// Based on Java's WaypointCache.unlistPlayer() method.
    /// If the player has a waypoint, we may need to send a fake player packet.
    /// For now, just check if they have a waypoint (the full implementation
    /// would switch to using a fake player packet for the waypoint).
    pub fn has_waypoint_on_unlist(&self, player_uuid: &Uuid) -> bool {
        self.has_waypoint_for_player(player_uuid)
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
    /// Based on Java's WaypointCache.tick() which iterates over all waypoints
    /// and calls tick() on those implementing TickingWaypoint (like AzimuthWaypoint).
    ///
    /// Java Geyser's TickingWaypoint trait and AzimuthWaypoint implementation:
    /// AzimuthWaypoint.tick() calculates the direction from player position to
    /// a target angle and sends PlayerLocationPacket updates.
    pub fn tick(&mut self) {
        // TickingWaypoint trait - iterate over waypoints and tick:
        // for waypoint in self.waypoints.values_mut() {
        //     if let Some(ticking) = waypoint.as_ticking_mut() {
        //         ticking.tick();
        //     }
        // }
    }
}

impl Default for WaypointCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_waypoint_cache() {
        let mut cache = WaypointCache::new();

        assert!(cache.is_empty());

        let waypoint = Waypoint {
            id: "test".to_string(),
            uuid: None,
            waypoint_type: WaypointType::Coordinates,
            x: 0.0,
            y: 64.0,
            z: 0.0,
            color: WaypointColor::default(),
        };

        cache.handle_packet(WaypointOperation::Track, Some(waypoint));
        assert!(!cache.is_empty());
        assert_eq!(cache.len(), 1);

        cache.handle_packet(
            WaypointOperation::Untrack,
            Some(Waypoint {
                id: "test".to_string(),
                uuid: None,
                waypoint_type: WaypointType::Coordinates,
                x: 0.0,
                y: 0.0,
                z: 0.0,
                color: WaypointColor::default(),
            }),
        );
        assert!(cache.is_empty());
    }

    #[test]
    fn test_player_waypoint() {
        let mut cache = WaypointCache::new();

        let player_uuid = Uuid::new_v4();
        let waypoint = Waypoint {
            id: player_uuid.to_string(),
            uuid: Some(player_uuid),
            waypoint_type: WaypointType::Player,
            x: 100.0,
            y: 64.0,
            z: 200.0,
            color: WaypointColor { r: 255, g: 0, b: 0 },
        };

        cache.handle_packet(WaypointOperation::Track, Some(waypoint));

        // Color should be stored for the player
        let color = cache.get_color(&player_uuid);
        assert!(color.is_some());
        assert_eq!(color.unwrap().r, 255);
    }
}
