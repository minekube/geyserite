//! Direction enum for block faces and entity orientation
//!
//! Ported from: org/geysermc/geyser/level/physics/Direction.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/physics/Direction.java

use super::Axis;

/// Direction enum representing the six cardinal directions
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Direction {
    /// All direction values
    pub const VALUES: [Direction; 6] = [
        Direction::Down,
        Direction::Up,
        Direction::North,
        Direction::South,
        Direction::West,
        Direction::East,
    ];

    /// Horizontal directions only
    pub const HORIZONTAL: [Direction; 4] = [
        Direction::North,
        Direction::East,
        Direction::South,
        Direction::West,
    ];

    /// Get the reversed direction index
    fn reversed_id(&self) -> usize {
        match self {
            Direction::Down => 1,
            Direction::Up => 0,
            Direction::North => 3,
            Direction::South => 2,
            Direction::West => 5,
            Direction::East => 4,
        }
    }

    /// Get the unit vector for this direction
    pub fn unit_vector(&self) -> (i32, i32, i32) {
        match self {
            Direction::Down => (0, -1, 0),
            Direction::Up => (0, 1, 0),
            Direction::North => (0, 0, -1),
            Direction::South => (0, 0, 1),
            Direction::West => (-1, 0, 0),
            Direction::East => (1, 0, 0),
        }
    }

    /// Get the axis this direction is along
    pub fn axis(&self) -> Axis {
        match self {
            Direction::Down | Direction::Up => Axis::Y,
            Direction::North | Direction::South => Axis::Z,
            Direction::West | Direction::East => Axis::X,
        }
    }

    /// Get the opposite direction
    pub fn reversed(&self) -> Direction {
        Direction::VALUES[self.reversed_id()]
    }

    /// Check if this direction is vertical (up or down)
    pub fn is_vertical(&self) -> bool {
        self.axis() == Axis::Y
    }

    /// Check if this direction is horizontal
    pub fn is_horizontal(&self) -> bool {
        matches!(self.axis(), Axis::X | Axis::Z)
    }

    /// Get direction from an untrusted ID with fallback to DOWN
    pub fn get_untrusted(id: i32) -> Direction {
        if id < 0 || id >= Self::VALUES.len() as i32 {
            tracing::warn!("Received invalid direction ID: {}", id);
            return Direction::Down;
        }
        Self::VALUES[id as usize]
    }
}
