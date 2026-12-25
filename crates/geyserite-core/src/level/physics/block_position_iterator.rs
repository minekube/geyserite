//! Goes through all blocks of a box
//!
//! No Java counterpart: Geyser gets `BlockPositionIterator` from the library org.geysermc.erosion.
//! Link: https://github.com/GeyserMC/Erosion (library, commit cef626d)

use bedrock_protocol_rs::types::VarIntWrite;
use bytes::BufMut;

#[derive(Debug, Clone, PartialEq)]
pub struct BlockPositionIterator {
    min_x: i32,
    min_y: i32,
    min_z: i32,
    size_x: i32,
    size_z: i32,
    i: i32,
    max_i: i32,
}

impl BlockPositionIterator {
    /// All blocks from min to max, which are both part of the box
    pub fn from_min_max(
        min_x: i32,
        min_y: i32,
        min_z: i32,
        max_x: i32,
        max_y: i32,
        max_z: i32,
    ) -> Self {
        assert!(max_x >= min_x, "maxX is not greater than or equal to minX");
        assert!(max_y >= min_y, "maxY is not greater than or equal to minY");
        assert!(max_z >= min_z, "maxZ is not greater than or equal to minZ");

        let size_x = max_x - min_x + 1;
        let size_y = max_y - min_y + 1;
        let size_z = max_z - min_z + 1;
        Self { min_x, min_y, min_z, size_x, size_z, i: 0, max_i: size_x * size_y * size_z }
    }

    pub fn has_next(&self) -> bool {
        self.i < self.max_i
    }

    /// First goes along z, then x, then y
    pub fn next(&mut self) {
        self.i += 1;
    }

    pub fn reset(&mut self) {
        self.i = 0;
    }

    pub fn x(&self) -> i32 {
        self.i / self.size_z % self.size_x + self.min_x
    }

    pub fn y(&self) -> i32 {
        self.i / self.size_z / self.size_x + self.min_y
    }

    pub fn z(&self) -> i32 {
        self.i % self.size_z + self.min_z
    }

    /// How many blocks came before the current one
    pub fn iteration(&self) -> i32 {
        self.i
    }

    pub fn max_iterations(&self) -> i32 {
        self.max_i
    }

    /// In which iteration a position comes, or -1 if it isn't in the box
    pub fn get_index(&self, x: i32, y: i32, z: i32) -> i32 {
        let (offset_x, offset_y, offset_z) = (x - self.min_x, y - self.min_y, z - self.min_z);
        let layer = self.size_x * self.size_z;
        let is_inside = (0..self.size_x).contains(&offset_x)
            && (0..self.max_i / layer).contains(&offset_y)
            && (0..self.size_z).contains(&offset_z);
        if is_inside { offset_z + offset_x * self.size_z + offset_y * layer } else { -1 }
    }

    pub fn serialize(&self, buf: &mut impl BufMut) {
        for value in [self.min_x, self.min_y, self.min_z, self.size_x, self.size_z, self.max_i] {
            buf.write_var_int(value);
        }
    }

    /// The server reads it, so only the tests need this
    #[cfg(test)]
    pub(crate) fn deserialize(buf: &mut impl bytes::Buf) -> anyhow::Result<Self> {
        use bedrock_protocol_rs::types::VarIntRead;

        Ok(Self {
            min_x: buf.read_var_int()?,
            min_y: buf.read_var_int()?,
            min_z: buf.read_var_int()?,
            size_x: buf.read_var_int()?,
            size_z: buf.read_var_int()?,
            max_i: buf.read_var_int()?,
            i: 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_along_z_then_x_then_y() {
        let mut iter = BlockPositionIterator::from_min_max(-1, 64, 5, 0, 65, 6);
        let mut positions = vec![];
        while iter.has_next() {
            positions.push((iter.x(), iter.y(), iter.z()));
            assert_eq!(iter.get_index(iter.x(), iter.y(), iter.z()), iter.iteration());
            iter.next();
        }
        assert_eq!(positions.len() as i32, iter.max_iterations());
        assert_eq!(
            positions,
            [
                (-1, 64, 5), (-1, 64, 6), (0, 64, 5), (0, 64, 6),
                (-1, 65, 5), (-1, 65, 6), (0, 65, 5), (0, 65, 6),
            ]
        );
        iter.reset();
        assert_eq!((iter.x(), iter.y(), iter.z()), (-1, 64, 5));
    }

    #[test]
    fn positions_outside_have_no_index() {
        let iter = BlockPositionIterator::from_min_max(0, 0, 0, 2, 2, 2);
        assert_eq!(iter.get_index(1, 0, 0), 3);
        assert_eq!(iter.get_index(2, 2, 2), 26);
        for (x, y, z) in [(-1, 0, 0), (0, -1, 0), (0, 0, -1), (3, 0, 0), (0, 3, 0), (0, 0, 3)] {
            assert_eq!(iter.get_index(x, y, z), -1);
        }
    }
}
