//! Collision check result
//!
//! Ported from: org/geysermc/geyser/level/physics/CollisionResult.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/physics/CollisionResult.java

use crate::util::TriState;

/// Holds the result of a collision check
///
/// Ported from: org/geysermc/geyser/level/physics/CollisionResult.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/physics/CollisionResult.java
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionResult {
    /// The corrected movement X component
    pub corrected_x: f64,
    /// The corrected movement Y component
    pub corrected_y: f64,
    /// The corrected movement Z component
    pub corrected_z: f64,
    /// Whether the entity is on the ground (True, False, or NotSet)
    pub on_ground: TriState,
}

impl CollisionResult {
    /// Create a new collision result
    ///
    /// # Parameters
    /// - `corrected_x`: The corrected movement X component
    /// - `corrected_y`: The corrected movement Y component
    /// - `corrected_z`: The corrected movement Z component
    /// - `on_ground`: Whether the entity is on the ground
    pub fn new(corrected_x: f64, corrected_y: f64, corrected_z: f64, on_ground: TriState) -> Self {
        Self {
            corrected_x,
            corrected_y,
            corrected_z,
            on_ground,
        }
    }
}
