//! How far positions are moved
//!
//! No Java counterpart: Geyser always shows the client the real positions.

use geyserite_protocol_java::packets::clientbound::BlockPos;

use crate::entity::Vec3f;
use crate::level::physics::BoundingBox;

/// What is added to a position, always whole chunks and whole sections
///
/// Everything goes through these methods with a whole position, so nobody else has to know which axes are moved.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Shift {
    chunk_x: i32,
    section_y: i32,
    chunk_z: i32,
}

impl Shift {
    pub const NONE: Self = Self::of_chunks(0, 0);

    /// One that leaves the height as it is
    pub const fn of_chunks(chunk_x: i32, chunk_z: i32) -> Self {
        Self { chunk_x, section_y: 0, chunk_z }
    }

    pub const fn with_sections(self, section_y: i32) -> Self {
        Self { section_y, ..self }
    }

    pub fn chunks(self) -> (i32, i32) {
        (self.chunk_x, self.chunk_z)
    }

    /// How many sections up
    pub fn sections(self) -> i32 {
        self.section_y
    }

    pub fn is_none(self) -> bool {
        self == Self::NONE
    }

    /// The way back
    pub fn inverse(self) -> Self {
        Self::of_chunks(self.chunk_x.wrapping_neg(), self.chunk_z.wrapping_neg())
            .with_sections(self.section_y.wrapping_neg())
    }

    /// Both, one after the other
    pub fn then(self, other: Self) -> Self {
        Self::of_chunks(self.chunk_x.wrapping_add(other.chunk_x), self.chunk_z.wrapping_add(other.chunk_z))
            .with_sections(self.section_y.wrapping_add(other.section_y))
    }

    /// In blocks
    fn blocks(self) -> [i32; 3] {
        [self.chunk_x, self.section_y, self.chunk_z].map(|it| it.wrapping_mul(16))
    }

    // A server can send any number, so what doesn't fit wraps around instead of ending the session

    pub fn block(self, (x, y, z): (i32, i32, i32)) -> (i32, i32, i32) {
        let [by_x, by_y, by_z] = self.blocks();
        (x.wrapping_add(by_x), y.wrapping_add(by_y), z.wrapping_add(by_z))
    }

    pub fn chunk(self, (x, z): (i32, i32)) -> (i32, i32) {
        (x.wrapping_add(self.chunk_x), z.wrapping_add(self.chunk_z))
    }

    pub fn section(self, (x, y, z): (i32, i32, i32)) -> (i32, i32, i32) {
        let (x, z) = self.chunk((x, z));
        (x, self.height(y), z)
    }

    /// The same for the height of a section alone
    pub fn height(self, section_y: i32) -> i32 {
        section_y.wrapping_add(self.section_y)
    }

    pub fn point(self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let [by_x, by_y, by_z] = self.blocks().map(f64::from);
        [x + by_x, y + by_y, z + by_z]
    }

    /// For what the client has, which only has 32 bits for each number
    pub fn vec(self, position: Vec3f) -> Vec3f {
        let [x, y, z] = self.point(position.to_f64());
        Vec3f::new(x as f32, y as f32, z as f32)
    }

    pub fn move_block(self, position: &mut BlockPos) {
        (position.x, position.y, position.z) = self.block((position.x, position.y, position.z));
    }

    pub fn move_point(self, x: &mut f64, y: &mut f64, z: &mut f64) {
        [*x, *y, *z] = self.point([*x, *y, *z]);
    }

    pub fn move_box(self, bounding_box: &mut BoundingBox) {
        let [x, y, z] = self.blocks().map(f64::from);
        bounding_box.translate(x, y, z);
    }
}
