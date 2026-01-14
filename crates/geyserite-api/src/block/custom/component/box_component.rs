//! Box component for selection and collision boxes
//!
//! Ported from: org/geysermc/geyser/api/block/custom/component/BoxComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/component/BoxComponent.java

/// Box component for selection and collision boxes of custom blocks
///
/// The box is defined by an origin point and a size in each dimension.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxComponent {
    /// The origin X of the box
    pub origin_x: f32,
    /// The origin Y of the box
    pub origin_y: f32,
    /// The origin Z of the box
    pub origin_z: f32,
    /// The size X of the box
    pub size_x: f32,
    /// The size Y of the box
    pub size_y: f32,
    /// The size Z of the box
    pub size_z: f32,
}

impl BoxComponent {
    /// Full box component (16x16x16 block)
    pub const FULL_BOX: Self = Self {
        origin_x: -8.0,
        origin_y: 0.0,
        origin_z: -8.0,
        size_x: 16.0,
        size_y: 16.0,
        size_z: 16.0,
    };

    /// Empty box component (no collision/selection)
    pub const EMPTY_BOX: Self = Self {
        origin_x: 0.0,
        origin_y: 0.0,
        origin_z: 0.0,
        size_x: 0.0,
        size_y: 0.0,
        size_z: 0.0,
    };

    /// Create a new box component
    pub fn new(
        origin_x: f32,
        origin_y: f32,
        origin_z: f32,
        size_x: f32,
        size_y: f32,
        size_z: f32,
    ) -> Self {
        Self {
            origin_x,
            origin_y,
            origin_z,
            size_x,
            size_y,
            size_z,
        }
    }

    /// Gets a full box component
    pub fn full_box() -> Self {
        Self::FULL_BOX
    }

    /// Gets an empty box component
    pub fn empty_box() -> Self {
        Self::EMPTY_BOX
    }

    /// Gets if the box component is empty
    pub fn is_empty(&self) -> bool {
        self.size_x == 0.0 && self.size_y == 0.0 && self.size_z == 0.0
    }
}

impl Default for BoxComponent {
    fn default() -> Self {
        Self::FULL_BOX
    }
}
