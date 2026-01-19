//! Block position iterator for iterating over a 3D region of blocks
//!
//! Ported from: org/geysermc/erosion/util/BlockPositionIterator.java
//! Link: https://github.com/GeyserMC/Erosion (external library used by Geyser)

/// Iterator over block positions in a 3D bounding box region.
///
/// Used for iterating over all blocks within min/max coordinates.
#[derive(Debug, Clone)]
pub struct BlockPositionIterator {
    min_x: i32,
    min_y: i32,
    min_z: i32,
    max_x: i32,
    max_y: i32,
    max_z: i32,
    size_x: i32,
    size_y: i32,
    size_z: i32,
    current_x: i32,
    current_y: i32,
    current_z: i32,
    finished: bool,
}

impl BlockPositionIterator {
    /// Create a new iterator from min and max coordinates (inclusive).
    pub fn from_min_max(
        min_x: i32,
        min_y: i32,
        min_z: i32,
        max_x: i32,
        max_y: i32,
        max_z: i32,
    ) -> Self {
        let size_x = max_x - min_x + 1;
        let size_y = max_y - min_y + 1;
        let size_z = max_z - min_z + 1;

        Self {
            min_x,
            min_y,
            min_z,
            max_x,
            max_y,
            max_z,
            size_x,
            size_y,
            size_z,
            current_x: min_x,
            current_y: min_y,
            current_z: min_z,
            finished: size_x <= 0 || size_y <= 0 || size_z <= 0,
        }
    }

    /// Reset the iterator to the beginning.
    pub fn reset(&mut self) {
        self.current_x = self.min_x;
        self.current_y = self.min_y;
        self.current_z = self.min_z;
        self.finished = self.size_x <= 0 || self.size_y <= 0 || self.size_z <= 0;
    }

    /// Check if there are more positions to iterate.
    pub fn has_next(&self) -> bool {
        !self.finished
    }

    /// Move to the next position.
    pub fn next(&mut self) {
        if self.finished {
            return;
        }

        self.current_z += 1;
        if self.current_z > self.max_z {
            self.current_z = self.min_z;
            self.current_x += 1;
            if self.current_x > self.max_x {
                self.current_x = self.min_x;
                self.current_y += 1;
                if self.current_y > self.max_y {
                    self.finished = true;
                }
            }
        }
    }

    /// Get the current X coordinate.
    #[inline]
    pub fn x(&self) -> i32 {
        self.current_x
    }

    /// Get the current Y coordinate.
    #[inline]
    pub fn y(&self) -> i32 {
        self.current_y
    }

    /// Get the current Z coordinate.
    #[inline]
    pub fn z(&self) -> i32 {
        self.current_z
    }

    /// Get the minimum X coordinate.
    #[inline]
    pub fn min_x(&self) -> i32 {
        self.min_x
    }

    /// Get the minimum Y coordinate.
    #[inline]
    pub fn min_y(&self) -> i32 {
        self.min_y
    }

    /// Get the minimum Z coordinate.
    #[inline]
    pub fn min_z(&self) -> i32 {
        self.min_z
    }

    /// Get the maximum X coordinate.
    #[inline]
    pub fn max_x(&self) -> i32 {
        self.max_x
    }

    /// Get the maximum Y coordinate.
    #[inline]
    pub fn max_y(&self) -> i32 {
        self.max_y
    }

    /// Get the maximum Z coordinate.
    #[inline]
    pub fn max_z(&self) -> i32 {
        self.max_z
    }

    /// Get the size in X dimension.
    #[inline]
    pub fn size_x(&self) -> i32 {
        self.size_x
    }

    /// Get the size in Y dimension.
    #[inline]
    pub fn size_y(&self) -> i32 {
        self.size_y
    }

    /// Get the size in Z dimension.
    #[inline]
    pub fn size_z(&self) -> i32 {
        self.size_z
    }

    /// Get the total number of positions.
    #[inline]
    pub fn total_positions(&self) -> i32 {
        self.size_x * self.size_y * self.size_z
    }

    /// Get the index for a position, or -1 if out of bounds.
    ///
    /// The index is calculated as: (y - minY) * sizeX * sizeZ + (x - minX) * sizeZ + (z - minZ)
    pub fn get_index(&self, x: i32, y: i32, z: i32) -> i32 {
        if x < self.min_x
            || x > self.max_x
            || y < self.min_y
            || y > self.max_y
            || z < self.min_z
            || z > self.max_z
        {
            return -1;
        }

        let local_y = y - self.min_y;
        let local_x = x - self.min_x;
        let local_z = z - self.min_z;

        local_y * self.size_x * self.size_z + local_x * self.size_z + local_z
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_iterator_basic() {
        let mut iter = BlockPositionIterator::from_min_max(0, 0, 0, 1, 1, 1);

        assert!(iter.has_next());
        assert_eq!((iter.x(), iter.y(), iter.z()), (0, 0, 0));

        iter.next();
        assert!(iter.has_next());
        assert_eq!((iter.x(), iter.y(), iter.z()), (0, 0, 1));

        iter.next();
        assert!(iter.has_next());
        assert_eq!((iter.x(), iter.y(), iter.z()), (1, 0, 0));

        // Count iterations from current position (position 3 of 8)
        // The loop runs 6 times for positions 3-8, plus the final next() call
        // that sets finished=true, giving count=7
        let mut count = 1;
        while iter.has_next() {
            iter.next();
            count += 1;
        }
        assert_eq!(count, 7); // 6 positions + 1 for end detection
    }

    #[test]
    fn test_get_index() {
        let iter = BlockPositionIterator::from_min_max(0, 0, 0, 2, 2, 2);

        assert_eq!(iter.get_index(0, 0, 0), 0);
        assert_eq!(iter.get_index(0, 0, 1), 1);
        assert_eq!(iter.get_index(0, 0, 2), 2);
        assert_eq!(iter.get_index(1, 0, 0), 3);
        assert_eq!(iter.get_index(-1, 0, 0), -1); // out of bounds
    }

    #[test]
    fn test_reset() {
        let mut iter = BlockPositionIterator::from_min_max(0, 0, 0, 1, 0, 0);

        iter.next();
        assert_eq!(iter.x(), 1);

        iter.reset();
        assert_eq!(iter.x(), 0);
    }
}
