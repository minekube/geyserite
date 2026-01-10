//! Collision result data
//!
//! Ported from: org/geysermc/geyser/level/physics/CollisionResult.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/physics/CollisionResult.java

use bedrock_protocol_rs::types::Vector3d;
use crate::util::TriState;

/// Holds the result of a collision check
#[derive(Debug, Clone)]
pub struct CollisionResult {
    /// The corrected movement vector after collision resolution
    pub corrected_movement: Vector3d,
    /// Whether the entity is on the ground (TRUE, FALSE, or NOT_SET)
    pub on_ground: TriState,
}

impl CollisionResult {
    /// Create a new collision result
    pub fn new(corrected_movement: Vector3d, on_ground: TriState) -> Self {
        Self {
            corrected_movement,
            on_ground,
        }
    }

    /// Create a collision result with no correction
    pub fn no_correction(on_ground: TriState) -> Self {
        Self {
            corrected_movement: Vector3d::zero(),
            on_ground,
        }
    }

    /// Check if the entity is on the ground
    pub fn is_on_ground(&self) -> bool {
        self.on_ground.to_bool().unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_collision_result() {
        let movement = Vector3d::new(1.0, -0.5, 0.0);
        let result = CollisionResult::new(movement, TriState::True);

        assert_eq!(result.corrected_movement.x, 1.0);
        assert_eq!(result.corrected_movement.y, -0.5);
        assert_eq!(result.corrected_movement.z, 0.0);
        assert!(result.is_on_ground());
    }

    #[test]
    fn test_no_correction() {
        let result = CollisionResult::no_correction(TriState::False);

        assert_eq!(result.corrected_movement.x, 0.0);
        assert_eq!(result.corrected_movement.y, 0.0);
        assert_eq!(result.corrected_movement.z, 0.0);
        assert!(!result.is_on_ground());
    }

    #[test]
    fn test_on_ground_not_set() {
        let result = CollisionResult::no_correction(TriState::NotSet);

        assert!(!result.is_on_ground()); // NotSet defaults to false
    }
}
