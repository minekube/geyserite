//! Collision registry loader
//!
//! Ported from: org/geysermc/geyser/registry/loader/CollisionRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/CollisionRegistryLoader.java

use std::collections::HashMap;

/// Bounding box for collision
///
/// Ported from: org/geysermc/geyser/level/physics/BoundingBox.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/physics/BoundingBox.java
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox {
    /// Minimum X
    pub min_x: f64,
    /// Minimum Y
    pub min_y: f64,
    /// Minimum Z
    pub min_z: f64,
    /// Maximum X
    pub max_x: f64,
    /// Maximum Y
    pub max_y: f64,
    /// Maximum Z
    pub max_z: f64,
}

impl BoundingBox {
    /// Create a new bounding box
    pub fn new(min_x: f64, min_y: f64, min_z: f64, max_x: f64, max_y: f64, max_z: f64) -> Self {
        Self {
            min_x,
            min_y,
            min_z,
            max_x,
            max_y,
            max_z,
        }
    }

    /// Create a full block bounding box
    pub fn full_block() -> Self {
        Self::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0)
    }

    /// Get the middle Y coordinate
    pub fn middle_y(&self) -> f64 {
        (self.min_y + self.max_y) / 2.0
    }

    /// Get the size in each dimension
    pub fn size(&self) -> (f64, f64, f64) {
        (
            self.max_x - self.min_x,
            self.max_y - self.min_y,
            self.max_z - self.min_z,
        )
    }

    /// Check if this box contains a point
    pub fn contains(&self, x: f64, y: f64, z: f64) -> bool {
        x >= self.min_x
            && x <= self.max_x
            && y >= self.min_y
            && y <= self.max_y
            && z >= self.min_z
            && z <= self.max_z
    }

    /// Check if this box intersects another
    pub fn intersects(&self, other: &BoundingBox) -> bool {
        self.min_x <= other.max_x
            && self.max_x >= other.min_x
            && self.min_y <= other.max_y
            && self.max_y >= other.min_y
            && self.min_z <= other.max_z
            && self.max_z >= other.min_z
    }
}

impl Default for BoundingBox {
    fn default() -> Self {
        Self::full_block()
    }
}

/// Block collision type
#[derive(Debug, Clone)]
pub enum BlockCollision {
    /// No collision (air, etc.)
    None,
    /// Full solid block
    Solid,
    /// Custom collision boxes
    Custom(Vec<BoundingBox>),
}

impl BlockCollision {
    /// Check if this collision is solid
    pub fn is_solid(&self) -> bool {
        matches!(self, BlockCollision::Solid)
    }

    /// Check if this collision is empty
    pub fn is_empty(&self) -> bool {
        matches!(self, BlockCollision::None)
    }

    /// Get the bounding boxes for this collision
    pub fn bounding_boxes(&self) -> Vec<BoundingBox> {
        match self {
            BlockCollision::None => vec![],
            BlockCollision::Solid => vec![BoundingBox::full_block()],
            BlockCollision::Custom(boxes) => boxes.clone(),
        }
    }
}

/// Collision info for remapper lookup
#[derive(Debug, Clone)]
pub struct CollisionInfo {
    /// Regex pattern to match block names
    pub pattern: String,
    /// Whether to pass default boxes
    pub pass_default_boxes: bool,
}

impl CollisionInfo {
    /// Create new collision info
    pub fn new(pattern: impl Into<String>, pass_default_boxes: bool) -> Self {
        Self {
            pattern: pattern.into(),
            pass_default_boxes,
        }
    }
}

/// Collision loading error
#[derive(Debug)]
pub enum CollisionLoadError {
    /// NBT parse error
    Parse(String),
    /// IO error
    Io(std::io::Error),
}

impl std::fmt::Display for CollisionLoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CollisionLoadError::Parse(msg) => write!(f, "Parse error: {}", msg),
            CollisionLoadError::Io(e) => write!(f, "IO error: {}", e),
        }
    }
}

impl std::error::Error for CollisionLoadError {}

impl From<std::io::Error> for CollisionLoadError {
    fn from(e: std::io::Error) -> Self {
        CollisionLoadError::Io(e)
    }
}

/// Load default collision data
pub fn load_default_collisions() -> Vec<BlockCollision> {
    // In a real implementation, this would load from embedded NBT resource
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bounding_box() {
        let bb = BoundingBox::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        assert!(bb.contains(0.5, 0.5, 0.5));
        assert!(!bb.contains(1.5, 0.5, 0.5));
        assert_eq!(bb.middle_y(), 0.5);
    }

    #[test]
    fn test_bounding_box_intersection() {
        let bb1 = BoundingBox::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let bb2 = BoundingBox::new(0.5, 0.5, 0.5, 1.5, 1.5, 1.5);
        let bb3 = BoundingBox::new(2.0, 2.0, 2.0, 3.0, 3.0, 3.0);

        assert!(bb1.intersects(&bb2));
        assert!(!bb1.intersects(&bb3));
    }

    #[test]
    fn test_block_collision() {
        let solid = BlockCollision::Solid;
        assert!(solid.is_solid());
        assert_eq!(solid.bounding_boxes().len(), 1);

        let none = BlockCollision::None;
        assert!(none.is_empty());
        assert_eq!(none.bounding_boxes().len(), 0);
    }
}
