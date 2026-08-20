//! Axis-aligned bounding box for collision detection
//!
//! Ported from: org/geysermc/geyser/level/physics/BoundingBox.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/physics/BoundingBox.java

use super::Axis;

/// Axis-aligned bounding box (AABB) for collision detection
///
/// Defined by center point and dimensions (width/height/depth).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox {
    /// X coordinate of the center
    middle_x: f64,
    /// Y coordinate of the center
    middle_y: f64,
    /// Z coordinate of the center
    middle_z: f64,
    /// Width (X size)
    size_x: f64,
    /// Height (Y size)
    size_y: f64,
    /// Depth (Z size)
    size_z: f64,
}

impl BoundingBox {
    /// Create a new bounding box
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

    /// Create a bounding box from min/max corners
    pub fn from_min_max(
        min_x: f64,
        min_y: f64,
        min_z: f64,
        max_x: f64,
        max_y: f64,
        max_z: f64,
    ) -> Self {
        Self {
            middle_x: (min_x + max_x) / 2.0,
            middle_y: (min_y + max_y) / 2.0,
            middle_z: (min_z + max_z) / 2.0,
            size_x: max_x - min_x,
            size_y: max_y - min_y,
            size_z: max_z - min_z,
        }
    }

    /// Create a player-sized bounding box
    pub fn player() -> Self {
        Self::new(0.0, 0.9, 0.0, 0.6, 1.8, 0.6)
    }

    /// Translate the bounding box
    pub fn translate(&mut self, dx: f64, dy: f64, dz: f64) {
        self.middle_x += dx;
        self.middle_y += dy;
        self.middle_z += dz;
    }

    /// Get the center point
    pub fn center(&self) -> (f64, f64, f64) {
        (self.middle_x, self.middle_y, self.middle_z)
    }

    /// Get the bottom center point
    pub fn bottom_center(&self) -> (f64, f64, f64) {
        (
            self.middle_x,
            self.middle_y - self.size_y / 2.0,
            self.middle_z,
        )
    }

    // Getters
    pub fn middle_x(&self) -> f64 {
        self.middle_x
    }
    pub fn middle_y(&self) -> f64 {
        self.middle_y
    }
    pub fn middle_z(&self) -> f64 {
        self.middle_z
    }
    pub fn size_x(&self) -> f64 {
        self.size_x
    }
    pub fn size_y(&self) -> f64 {
        self.size_y
    }
    pub fn size_z(&self) -> f64 {
        self.size_z
    }

    // Min/max getters
    pub fn min_x(&self) -> f64 {
        self.middle_x - self.size_x / 2.0
    }
    pub fn max_x(&self) -> f64 {
        self.middle_x + self.size_x / 2.0
    }
    pub fn min_y(&self) -> f64 {
        self.middle_y - self.size_y / 2.0
    }
    pub fn max_y(&self) -> f64 {
        self.middle_y + self.size_y / 2.0
    }
    pub fn min_z(&self) -> f64 {
        self.middle_z - self.size_z / 2.0
    }
    pub fn max_z(&self) -> f64 {
        self.middle_z + self.size_z / 2.0
    }

    /// Get the minimum value on the given axis
    pub fn get_min(&self, axis: Axis) -> f64 {
        match axis {
            Axis::X => self.min_x(),
            Axis::Y => self.min_y(),
            Axis::Z => self.min_z(),
        }
    }

    /// Get the maximum value on the given axis
    pub fn get_max(&self, axis: Axis) -> f64 {
        match axis {
            Axis::X => self.max_x(),
            Axis::Y => self.max_y(),
            Axis::Z => self.max_z(),
        }
    }

    /// Get the size along the given axis
    pub fn get_size(&self, axis: Axis) -> f64 {
        match axis {
            Axis::X => self.size_x,
            Axis::Y => self.size_y,
            Axis::Z => self.size_z,
        }
    }

    /// Check if this bounding box is empty (has zero or negative dimensions)
    pub fn is_empty(&self) -> bool {
        self.size_x <= 0.0 || self.size_y <= 0.0 || self.size_z <= 0.0
    }

    // Setters
    pub fn set_middle_x(&mut self, x: f64) {
        self.middle_x = x;
    }
    pub fn set_middle_y(&mut self, y: f64) {
        self.middle_y = y;
    }
    pub fn set_middle_z(&mut self, z: f64) {
        self.middle_z = z;
    }
    pub fn set_size_x(&mut self, x: f64) {
        self.size_x = x;
    }
    pub fn set_size_y(&mut self, y: f64) {
        self.size_y = y;
    }
    pub fn set_size_z(&mut self, z: f64) {
        self.size_z = z;
    }

    /// Check if this bounding box intersects another
    pub fn intersects(&self, other: &BoundingBox) -> bool {
        self.min_x() < other.max_x()
            && self.max_x() > other.min_x()
            && self.min_y() < other.max_y()
            && self.max_y() > other.min_y()
            && self.min_z() < other.max_z()
            && self.max_z() > other.min_z()
    }

    /// Check if a point is inside this bounding box
    pub fn contains(&self, x: f64, y: f64, z: f64) -> bool {
        x >= self.min_x()
            && x <= self.max_x()
            && y >= self.min_y()
            && y <= self.max_y()
            && z >= self.min_z()
            && z <= self.max_z()
    }

    /// Scale the bounding box dimensions by the given factors
    ///
    /// Ported from: BoundingBox.scale(double, double, double)
    pub fn scale(&mut self, x: f64, y: f64, z: f64) {
        self.size_x *= x;
        self.size_y *= y;
        self.size_z *= z;
    }

    /// Expand the bounding box by the given amounts on each axis
    pub fn expand_xyz(&mut self, x: f64, y: f64, z: f64) {
        self.size_x += x;
        self.size_y += y;
        self.size_z += z;
    }

    /// Expand the bounding box by the given amount on all sides
    pub fn expand(&mut self, amount: f64) {
        self.expand_xyz(amount, amount, amount);
    }

    /// Push the given player bounding box out of this bounding box in the given direction.
    ///
    /// Calculates the distance between the block face and the player box edge in the given
    /// direction, and translates the player box if the distance is within the tolerance.
    ///
    /// Ported from: BoundingBox.pushOutOfBoundingBox()
    pub fn push_out_of_bounding_box(
        &self,
        player_box: &mut BoundingBox,
        direction: super::Direction,
        max_push_tolerance: f64,
    ) {
        use super::Direction;
        let distance = match direction {
            Direction::North => self.min_z() - player_box.max_z(),
            Direction::South => self.max_z() - player_box.min_z(),
            Direction::East => self.max_x() - player_box.min_x(),
            Direction::West => self.min_x() - player_box.max_x(),
            Direction::Up => self.max_y() - player_box.min_y(),
            Direction::Down => self.min_y() - player_box.max_y(),
        };
        if distance.abs() < max_push_tolerance {
            match direction {
                Direction::North | Direction::South => player_box.translate(0.0, 0.0, distance),
                Direction::East | Direction::West => player_box.translate(distance, 0.0, 0.0),
                Direction::Up | Direction::Down => player_box.translate(0.0, distance, 0.0),
            }
        }
    }

    /// Check if this bounding box (offset by the given position) intersects with another
    ///
    /// Ported from: BoundingBox.checkIntersection(double, double, double, BoundingBox)
    pub fn check_intersection(
        &self,
        offset_x: f64,
        offset_y: f64,
        offset_z: f64,
        other: &BoundingBox,
    ) -> bool {
        ((self.middle_x + offset_x) - other.middle_x).abs() * 2.0 < (self.size_x + other.size_x)
            && ((self.middle_y + offset_y) - other.middle_y).abs() * 2.0
                < (self.size_y + other.size_y)
            && ((self.middle_z + offset_z) - other.middle_z).abs() * 2.0
                < (self.size_z + other.size_z)
    }

    /// Check if this bounding box (offset by integer position) intersects with another
    pub fn check_intersection_i(&self, x: i32, y: i32, z: i32, other: &BoundingBox) -> bool {
        self.check_intersection(x as f64, y as f64, z as f64, other)
    }

    /// Get a bounding box for a block at the given position
    pub fn for_block(x: i32, y: i32, z: i32) -> Self {
        Self::from_min_max(
            x as f64,
            y as f64,
            z as f64,
            (x + 1) as f64,
            (y + 1) as f64,
            (z + 1) as f64,
        )
    }

    /// Expand the bounding box with potentially different amounts in each direction.
    ///
    /// Positive values expand, negative values shrink.
    pub fn extend(&mut self, x: f64, y: f64, z: f64) {
        if x > 0.0 {
            self.size_x += x;
            self.middle_x += x / 2.0;
        } else if x < 0.0 {
            self.size_x -= x;
            self.middle_x += x / 2.0;
        }
        if y > 0.0 {
            self.size_y += y;
            self.middle_y += y / 2.0;
        } else if y < 0.0 {
            self.size_y -= y;
            self.middle_y += y / 2.0;
        }
        if z > 0.0 {
            self.size_z += z;
            self.middle_z += z / 2.0;
        } else if z < 0.0 {
            self.size_z -= z;
            self.middle_z += z / 2.0;
        }
    }

    /// Get the minimum corner as a 3-tuple
    pub fn min_corner(&self) -> (f64, f64, f64) {
        (self.min_x(), self.min_y(), self.min_z())
    }

    /// Get the maximum corner as a 3-tuple
    pub fn max_corner(&self) -> (f64, f64, f64) {
        (self.max_x(), self.max_y(), self.max_z())
    }

    /// Get the bottom center point (useful for entity position)
    pub fn get_bottom_center(&self) -> (f64, f64, f64) {
        self.bottom_center()
    }

    /// Calculate the X offset to avoid collision with another bounding box
    ///
    /// Returns the adjusted X movement that won't cause collision.
    pub fn collision_offset_x(&self, other: &BoundingBox, offset_x: f64) -> f64 {
        // Check if boxes overlap on Y and Z
        if other.max_y() <= self.min_y() || other.min_y() >= self.max_y() {
            return offset_x;
        }
        if other.max_z() <= self.min_z() || other.min_z() >= self.max_z() {
            return offset_x;
        }

        // Calculate collision offset
        if offset_x > 0.0 && other.max_x() <= self.min_x() {
            let delta = self.min_x() - other.max_x();
            if delta < offset_x {
                return delta;
            }
        } else if offset_x < 0.0 && other.min_x() >= self.max_x() {
            let delta = self.max_x() - other.min_x();
            if delta > offset_x {
                return delta;
            }
        }
        offset_x
    }

    /// Calculate the Y offset to avoid collision with another bounding box
    pub fn collision_offset_y(&self, other: &BoundingBox, offset_y: f64) -> f64 {
        // Check if boxes overlap on X and Z
        if other.max_x() <= self.min_x() || other.min_x() >= self.max_x() {
            return offset_y;
        }
        if other.max_z() <= self.min_z() || other.min_z() >= self.max_z() {
            return offset_y;
        }

        // Calculate collision offset
        if offset_y > 0.0 && other.max_y() <= self.min_y() {
            let delta = self.min_y() - other.max_y();
            if delta < offset_y {
                return delta;
            }
        } else if offset_y < 0.0 && other.min_y() >= self.max_y() {
            let delta = self.max_y() - other.min_y();
            if delta > offset_y {
                return delta;
            }
        }
        offset_y
    }

    /// Calculate the Z offset to avoid collision with another bounding box
    pub fn collision_offset_z(&self, other: &BoundingBox, offset_z: f64) -> f64 {
        // Check if boxes overlap on X and Y
        if other.max_x() <= self.min_x() || other.min_x() >= self.max_x() {
            return offset_z;
        }
        if other.max_y() <= self.min_y() || other.min_y() >= self.max_y() {
            return offset_z;
        }

        // Calculate collision offset
        if offset_z > 0.0 && other.max_z() <= self.min_z() {
            let delta = self.min_z() - other.max_z();
            if delta < offset_z {
                return delta;
            }
        } else if offset_z < 0.0 && other.min_z() >= self.max_z() {
            let delta = self.max_z() - other.min_z();
            if delta > offset_z {
                return delta;
            }
        }
        offset_z
    }
}

impl Default for BoundingBox {
    fn default() -> Self {
        Self::player()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_min_max() {
        let bb = BoundingBox::from_min_max(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        assert_eq!(bb.middle_x(), 0.5);
        assert_eq!(bb.middle_y(), 0.5);
        assert_eq!(bb.middle_z(), 0.5);
        assert_eq!(bb.size_x(), 1.0);
    }

    #[test]
    fn test_player_bounds() {
        let bb = BoundingBox::player();
        assert_eq!(bb.size_x(), 0.6);
        assert_eq!(bb.size_y(), 1.8);
        assert_eq!(bb.size_z(), 0.6);
    }

    #[test]
    fn test_intersects() {
        let bb1 = BoundingBox::from_min_max(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let bb2 = BoundingBox::from_min_max(0.5, 0.5, 0.5, 1.5, 1.5, 1.5);
        let bb3 = BoundingBox::from_min_max(2.0, 2.0, 2.0, 3.0, 3.0, 3.0);

        assert!(bb1.intersects(&bb2));
        assert!(!bb1.intersects(&bb3));
    }

    #[test]
    fn test_translate() {
        let mut bb = BoundingBox::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        bb.translate(1.0, 2.0, 3.0);
        assert_eq!(bb.center(), (1.0, 2.0, 3.0));
    }

    /// Ported from the (now-deleted) dead-duplicate `registry::loader::collision::BoundingBox`'s
    /// `test_bounding_box`: `contains()` had no coverage on the real, wired `BoundingBox` before
    /// this - `intersects()` already did (`test_intersects`, above).
    #[test]
    fn test_contains() {
        let bb = BoundingBox::from_min_max(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        assert!(bb.contains(0.5, 0.5, 0.5));
        assert!(!bb.contains(1.5, 0.5, 0.5));
    }

    #[test]
    fn test_for_block() {
        let bb = BoundingBox::for_block(5, 10, 15);
        assert_eq!(bb.min_x(), 5.0);
        assert_eq!(bb.min_y(), 10.0);
        assert_eq!(bb.min_z(), 15.0);
        assert_eq!(bb.max_x(), 6.0);
        assert_eq!(bb.max_y(), 11.0);
        assert_eq!(bb.max_z(), 16.0);
    }
}
