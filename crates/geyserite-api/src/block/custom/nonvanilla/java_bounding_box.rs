//! Java bounding box for custom blocks
//!
//! Ported from: org/geysermc/geyser/api/block/custom/nonvanilla/JavaBoundingBox.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/nonvanilla/JavaBoundingBox.java

/// Bounding box for custom blocks in Java Edition
///
/// Ported from: org/geysermc/geyser/api/block/custom/nonvanilla/JavaBoundingBox.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/nonvanilla/JavaBoundingBox.java
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JavaBoundingBox {
    /// Middle X coordinate
    pub middle_x: f64,
    /// Middle Y coordinate
    pub middle_y: f64,
    /// Middle Z coordinate
    pub middle_z: f64,
    /// Size in X direction
    pub size_x: f64,
    /// Size in Y direction
    pub size_y: f64,
    /// Size in Z direction
    pub size_z: f64,
}

impl JavaBoundingBox {
    /// Create a new Java bounding box
    ///
    /// # Parameters
    /// - `middle_x`: Middle X coordinate
    /// - `middle_y`: Middle Y coordinate
    /// - `middle_z`: Middle Z coordinate
    /// - `size_x`: Size in X direction
    /// - `size_y`: Size in Y direction
    /// - `size_z`: Size in Z direction
    pub fn new(
        middle_x: f64,
        middle_y: f64,
        middle_z: f64,
        size_x: f64,
        size_y: f64,
        size_z: f64,
    ) -> Self {
        Self {
            middle_x,
            middle_y,
            middle_z,
            size_x,
            size_y,
            size_z,
        }
    }
}
