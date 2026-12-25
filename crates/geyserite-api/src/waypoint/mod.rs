//! Locator-bar waypoint API.
//!
//! Ported from: org/geysermc/geyser/api/waypoint/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/waypoint

mod custom_waypoint_style;
mod vanilla_waypoint_style;

pub use custom_waypoint_style::CustomWaypointStyle;
pub use vanilla_waypoint_style::VanillaWaypointStyle;
