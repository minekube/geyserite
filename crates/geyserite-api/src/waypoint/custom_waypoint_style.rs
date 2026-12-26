//! Custom locator-bar waypoint styles.
//!
//! Ported from: org.geysermc.geyser.api.waypoint.CustomWaypointStyle.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/waypoint/CustomWaypointStyle.java

use crate::Identifier;

/// Supplies the Bedrock texture and icon size for a Java waypoint style.
///
/// Paths must not include the `textures/` prefix. Both methods are evaluated
/// whenever the client is told where the waypoint is, because Java styles may vary by
/// distance.
pub trait CustomWaypointStyle: Send + Sync {
    /// Returns the resource-pack texture path for this style and distance.
    fn texture_path(&self, style: &Identifier, distance: f32) -> String;

    /// Returns the horizontal and vertical texture scale.
    fn texture_size(&self, style: &Identifier, distance: f32) -> (f32, f32);
}
