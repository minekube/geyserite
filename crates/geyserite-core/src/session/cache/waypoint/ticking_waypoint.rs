//! Ticking waypoint
//!
//! Ported from: org/geysermc/geyser/session/cache/waypoint/TickingWaypoint.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/waypoint/TickingWaypoint.java

use bedrockrs_shared::world::vector::Vector3;

/// Ticking waypoint
///
/// Ported from: org/geysermc/geyser/session/cache/waypoint/TickingWaypoint.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/waypoint/TickingWaypoint.java
#[derive(Debug, Clone)]
pub struct TickingWaypoint {
    pub position: Vector3<i32>,
    pub color: i32,
    pub name: String,
}

impl TickingWaypoint {
    pub fn new(position: Vector3<i32>, color: i32, name: String) -> Self {
        Self {
            position,
            color,
            name,
        }
    }
}
