//! Java bounding box for custom blocks
//!
//! Ported from: org/geysermc/geyser/api/block/custom/nonvanilla/JavaBoundingBox.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/nonvanilla/JavaBoundingBox.java

/// Represents a Java edition bounding box for custom blocks
///
/// This defines the collision and selection box for a custom block in Java Edition coordinates.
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
    /// Creates a new JavaBoundingBox
    ///
    /// # Arguments
    ///
    /// * `middle_x` - Middle X coordinate
    /// * `middle_y` - Middle Y coordinate
    /// * `middle_z` - Middle Z coordinate
    /// * `size_x` - Size in X direction
    /// * `size_y` - Size in Y direction
    /// * `size_z` - Size in Z direction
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

    /// Gets the minimum X coordinate
    pub fn min_x(&self) -> f64 {
        self.middle_x - (self.size_x / 2.0)
    }

    /// Gets the minimum Y coordinate
    pub fn min_y(&self) -> f64 {
        self.middle_y - (self.size_y / 2.0)
    }

    /// Gets the minimum Z coordinate
    pub fn min_z(&self) -> f64 {
        self.middle_z - (self.size_z / 2.0)
    }

    /// Gets the maximum X coordinate
    pub fn max_x(&self) -> f64 {
        self.middle_x + (self.size_x / 2.0)
    }

    /// Gets the maximum Y coordinate
    pub fn max_y(&self) -> f64 {
        self.middle_y + (self.size_y / 2.0)
    }

    /// Gets the maximum Z coordinate
    pub fn max_z(&self) -> f64 {
        self.middle_z + (self.size_z / 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_bounding_box() {
        let bbox = JavaBoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0);

        assert_eq!(bbox.middle_x, 0.5);
        assert_eq!(bbox.middle_y, 0.5);
        assert_eq!(bbox.middle_z, 0.5);
        assert_eq!(bbox.size_x, 1.0);
        assert_eq!(bbox.size_y, 1.0);
        assert_eq!(bbox.size_z, 1.0);
    }

    #[test]
    fn test_min_max_coordinates() {
        let bbox = JavaBoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0);

        assert_eq!(bbox.min_x(), 0.0);
        assert_eq!(bbox.min_y(), 0.0);
        assert_eq!(bbox.min_z(), 0.0);
        assert_eq!(bbox.max_x(), 1.0);
        assert_eq!(bbox.max_y(), 1.0);
        assert_eq!(bbox.max_z(), 1.0);
    }

    #[test]
    fn test_partial_block() {
        // Half-height slab centered at y=0.25, size=0.5
        let bbox = JavaBoundingBox::new(0.5, 0.25, 0.5, 1.0, 0.5, 1.0);

        assert_eq!(bbox.min_y(), 0.0);
        assert_eq!(bbox.max_y(), 0.5);
    }

    #[test]
    fn test_equality() {
        let bbox1 = JavaBoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0);
        let bbox2 = JavaBoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0);
        let bbox3 = JavaBoundingBox::new(0.5, 0.5, 0.5, 0.5, 1.0, 1.0);

        assert_eq!(bbox1, bbox2);
        assert_ne!(bbox1, bbox3);
    }

    #[test]
    fn test_clone() {
        let bbox1 = JavaBoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0);
        let bbox2 = bbox1;

        assert_eq!(bbox1, bbox2);
    }
}
