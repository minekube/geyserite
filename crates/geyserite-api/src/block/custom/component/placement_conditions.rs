//! Placement conditions for custom blocks
//!
//! Ported from: org/geysermc/geyser/api/block/custom/component/PlacementConditions.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/component/PlacementConditions.java

use indexmap::IndexMap;
use std::collections::HashSet;

/// Placement conditions for a custom block
///
/// Controls which faces and blocks the custom block can be placed on/against.
///
/// Ported from: org/geysermc/geyser/api/block/custom/component/PlacementConditions.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/component/PlacementConditions.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacementConditions {
    /// The faces that the block can be placed on
    pub allowed_faces: HashSet<Face>,
    /// The block filters that control what blocks the block can be placed on
    pub block_filters: IndexMap<String, BlockFilterType>,
}

impl PlacementConditions {
    /// Create new placement conditions
    ///
    /// # Parameters
    /// - `allowed_faces`: The faces that the block can be placed on
    /// - `block_filters`: The block filters controlling allowed placement blocks
    pub fn new(
        allowed_faces: HashSet<Face>,
        block_filters: IndexMap<String, BlockFilterType>,
    ) -> Self {
        Self {
            allowed_faces,
            block_filters,
        }
    }

    /// Get the allowed faces
    pub fn allowed_faces(&self) -> &HashSet<Face> {
        &self.allowed_faces
    }

    /// Get the block filters
    pub fn block_filters(&self) -> &IndexMap<String, BlockFilterType> {
        &self.block_filters
    }
}

/// Face of a block
///
/// Represents the six faces of a block (cardinal directions and vertical).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl std::str::FromStr for Face {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_uppercase().as_str() {
            "DOWN" => Ok(Face::Down),
            "UP" => Ok(Face::Up),
            "NORTH" => Ok(Face::North),
            "SOUTH" => Ok(Face::South),
            "WEST" => Ok(Face::West),
            "EAST" => Ok(Face::East),
            _ => Err(format!("Invalid face: {}", s)),
        }
    }
}

/// Type alias for compatibility
pub type PlacementConditionsFace = Face;

/// Type of block filter
///
/// Specifies whether to filter by block ID or by block tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockFilterType {
    /// Filter by specific block ID
    Block,
    /// Filter by block tag
    Tag,
}

/// Type alias for compatibility
pub type PlacementConditionsBlockFilterType = BlockFilterType;
