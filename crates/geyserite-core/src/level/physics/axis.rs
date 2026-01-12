//! Axis enum for 3D coordinates
//!
//! Ported from: org/geysermc/geyser/level/physics/Axis.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/physics/Axis.java
//!
//! Represents one of the three spatial axes.

use bedrock_protocol_rs::types::Vector3d;

/// Represents one of the three spatial axes (X, Y, Z)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Axis {
    /// The X axis (east-west)
    X,
    /// The Y axis (up-down)
    Y,
    /// The Z axis (north-south)
    Z,
}

impl Axis {
    /// All axis values in order
    pub const VALUES: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

    /// Get the component of a vector in this axis (Java API compatibility)
    pub fn choose_vector(&self, vector: &Vector3d) -> f64 {
        match self {
            Axis::X => vector.x,
            Axis::Y => vector.y,
            Axis::Z => vector.z,
        }
    }

    /// Get the component of a vector in this axis
    pub fn choose(&self, x: f64, y: f64, z: f64) -> f64 {
        match self {
            Axis::X => x,
            Axis::Y => y,
            Axis::Z => z,
        }
    }

    /// Get the component of an integer vector in this axis
    pub fn choose_i32(&self, x: i32, y: i32, z: i32) -> i32 {
        match self {
            Axis::X => x,
            Axis::Y => y,
            Axis::Z => z,
        }
    }

    /// Get the component of a float vector in this axis
    pub fn choose_f32(&self, x: f32, y: f32, z: f32) -> f32 {
        match self {
            Axis::X => x,
            Axis::Y => y,
            Axis::Z => z,
        }
    }

    /// Get the axis from an index (0=X, 1=Y, 2=Z)
    pub fn from_index(index: usize) -> Option<Self> {
        Self::VALUES.get(index).copied()
    }

    /// Get the index of this axis (X=0, Y=1, Z=2)
    pub fn index(&self) -> usize {
        match self {
            Axis::X => 0,
            Axis::Y => 1,
            Axis::Z => 2,
        }
    }

    /// Get the axis perpendicular to this one on the horizontal plane
    /// (only meaningful for X and Z)
    pub fn perpendicular(&self) -> Option<Self> {
        match self {
            Axis::X => Some(Axis::Z),
            Axis::Z => Some(Axis::X),
            Axis::Y => None,
        }
    }
}

impl std::fmt::Display for Axis {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Axis::X => write!(f, "x"),
            Axis::Y => write!(f, "y"),
            Axis::Z => write!(f, "z"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_choose() {
        assert!((Axis::X.choose(1.0, 2.0, 3.0) - 1.0).abs() < f64::EPSILON);
        assert!((Axis::Y.choose(1.0, 2.0, 3.0) - 2.0).abs() < f64::EPSILON);
        assert!((Axis::Z.choose(1.0, 2.0, 3.0) - 3.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_from_index() {
        assert_eq!(Axis::from_index(0), Some(Axis::X));
        assert_eq!(Axis::from_index(1), Some(Axis::Y));
        assert_eq!(Axis::from_index(2), Some(Axis::Z));
        assert_eq!(Axis::from_index(3), None);
    }

    #[test]
    fn test_perpendicular() {
        assert_eq!(Axis::X.perpendicular(), Some(Axis::Z));
        assert_eq!(Axis::Z.perpendicular(), Some(Axis::X));
        assert_eq!(Axis::Y.perpendicular(), None);
    }
}
