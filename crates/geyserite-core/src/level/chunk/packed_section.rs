//! The blocks of a section in very few bytes
//!
//! Most blocks are the same as one next to them, so what is stored are mainly the answers to "is it
//! the same?", with the arithmetic coder of LZMA: every question has a probability of its own that
//! follows the answers, and a likely answer takes much less than a bit. This is half of what zlib
//! needs for the chunks of a real world, and faster.
//!
//! No Java counterpart: Java keeps the blocks as the server has sent them.

use super::BLOCK_STORAGE_SIZE as BLOCKS;

const ROW: usize = 16;
const ROWS: usize = BLOCKS / ROW;

/// The blocks with one more on the low sides, so that all of them have neighbors. Those are 0.
type Grid = [u16; WIDTH * WIDTH * WIDTH];
const WIDTH: usize = 17;
const WEST: usize = 1;
const NORTH: usize = WIDTH;
const BELOW: usize = WIDTH * WIDTH;

/// Packs numbers in Java's order. All of them have to be lower than `count`, which is at least 2.
pub fn pack(ids: &[u16; BLOCKS], count: usize) -> Vec<u8> {
    let mut encoder = Encoder { low: 0, range: u32::MAX, last: 0, waiting: 0, data: Vec::new() };
    code(&mut encoder, Some(ids), count);
    encoder.finish()
}

/// Gets what was given to [`pack`]
pub fn unpack(data: &[u8], count: usize) -> [u16; BLOCKS] {
    let mut decoder = Decoder { code: 0, range: u32::MAX, data: data.iter() };
    (0..4).for_each(|_| decoder.next_byte());
    let grid = code(&mut decoder, None, count);
    let mut ids = [0; BLOCKS];
    for (row, ids) in ids.as_chunks_mut::<ROW>().0.iter_mut().enumerate() {
        ids.copy_from_slice(row_at(&grid, row_start(row)));
    }
    ids
}

/// Writes the numbers if there are any, otherwise reads them. Both ask the same questions.
#[inline(always)]
fn code(coder: &mut impl Coder, ids: Option<&[u16; BLOCKS]>, count: usize) -> Box<Grid> {
    let bits = usize::BITS - (count - 1).leading_zeros();
    let mut is_different_row = [Probability::HALF; 16];
    let mut is_different = [[Probability::LOW, Probability::HALF, Probability::HALF]; 256];
    let mut has_bit = vec![Probability::HALF; 1 << bits];

    let mut grid: Box<Grid> = vec![0; WIDTH * WIDTH * WIDTH].try_into().expect("the same size");
    for (row, ids) in ids.iter().flat_map(|ids| ids.as_chunks::<ROW>().0).enumerate() {
        grid[row_start(row)..][..ROW].copy_from_slice(ids);
    }

    let mut different_rows = [false; ROWS];
    for row in 0..ROWS {
        let start = row_start(row);
        // The rows next to it and those before them
        let context = [1, 16, 17, 2]
            .iter()
            .fold(0, |context, before| context << 1 | usize::from(row >= *before && different_rows[row - before]));
        let is_different_row = &mut is_different_row[context];
        let answer = coder.code(is_different_row, ids.is_some() && expected_row(&grid, start) != *row_at(&grid, start));
        different_rows[row] = answer;
        if !answer && ids.is_some() {
            continue;
        }
        for at in start..start + ROW {
            let around = Neighbors::of(&grid, at);
            grid[at] = if answer {
                code_block(coder, &around, grid[at], &mut is_different[around.context()], &mut has_bit)
            } else {
                around.expected()
            };
        }
    }
    grid
}

#[inline(always)]
fn code_block(
    coder: &mut impl Coder,
    around: &Neighbors,
    id: u16,
    is_different: &mut [Probability; 3],
    has_bit: &mut [Probability],
) -> u16 {
    let expected = around.expected();
    let [is_unexpected, is_different @ ..] = is_different;
    if !coder.code(is_unexpected, id != expected) {
        return expected;
    }
    let mut is_different = is_different.iter_mut();
    let mut last = expected;
    for neighbor in [around.west, around.north, around.below] {
        if neighbor == expected || neighbor == last {
            continue;
        }
        let Some(is_different) = is_different.next() else { break };
        if !coder.code(is_different, id != neighbor) {
            return neighbor;
        }
        last = neighbor;
    }
    // None of them. The question about a bit depends on all the higher ones.
    let mut read = 1;
    while read < has_bit.len() {
        let bit = has_bit.len() / 2 / (1 << read.ilog2());
        read = read << 1 | usize::from(coder.code(&mut has_bit[read], usize::from(id) & bit != 0));
    }
    (read - has_bit.len()) as u16
}

/// Where the row with this z and y starts, x comes first in Java's order and then z
fn row_start(row: usize) -> usize {
    (row / 16 + 1) * BELOW + (row % 16 + 1) * NORTH + WEST
}

fn row_at(grid: &Grid, start: usize) -> &[u16; ROW] {
    grid[start..][..ROW].try_into().expect("the same size")
}

/// The blocks next to one that come before it
struct Neighbors {
    west: u16,
    north: u16,
    below: u16,
    north_west: u16,
    north_east: u16,
    below_west: u16,
    below_north: u16,
}

impl Neighbors {
    #[inline(always)]
    fn of(grid: &Grid, at: usize) -> Self {
        // One check for all of them
        let grid = &grid[at - BELOW - NORTH..=at];
        let at = BELOW + NORTH;
        Self {
            west: grid[at - WEST],
            north: grid[at - NORTH],
            below: grid[at - BELOW],
            north_west: grid[at - NORTH - WEST],
            north_east: grid[at - NORTH + 1],
            below_west: grid[at - BELOW - WEST],
            below_north: grid[at - BELOW - NORTH],
        }
    }

    /// Most of the blocks are this one
    #[inline(always)]
    fn expected(&self) -> u16 {
        expected(self.west, self.north, self.below, self.north_west)
    }

    /// Which of them are the same says how likely it is
    #[inline(always)]
    fn context(&self) -> usize {
        usize::from(self.west == self.north)
            | usize::from(self.west == self.below) << 1
            | usize::from(self.north == self.below) << 2
            | usize::from(self.west == self.north_west) << 3
            | usize::from(self.below == self.below_west) << 4
            | usize::from(self.below == self.below_north) << 5
            | usize::from(self.north == self.north_west) << 6
            | usize::from(self.north == self.north_east) << 7
    }
}

/// What two of the neighbors are, or else what goes on in the direction that the last ones had
#[inline(always)]
fn expected(west: u16, north: u16, below: u16, north_west: u16) -> u16 {
    // No branches, so that the compiler can do several at once
    let expected = if north == north_west { west } else { below };
    let expected = if north == below || west == north_west { north } else { expected };
    if west == north || west == below {
        west
    } else {
        expected
    }
}

/// The same for a row whose blocks are known already
fn expected_row(grid: &Grid, start: usize) -> [u16; ROW] {
    let row = |start| row_at(grid, start);
    let (west, north, below, north_west) =
        (row(start - WEST), row(start - NORTH), row(start - BELOW), row(start - NORTH - WEST));
    std::array::from_fn(|x| expected(west[x], north[x], below[x], north_west[x]))
}

/// How likely it is that the next answer is no
#[derive(Clone, Copy)]
struct Probability(u16);

impl Probability {
    const BITS: u32 = 11;
    const HALF: Self = Self(1 << (Self::BITS - 1));
    /// That something is different
    const LOW: Self = Self((1 << Self::BITS) - (1 << (Self::BITS - 4)));
    /// How slowly it follows the answers
    const INERTIA: u32 = 4;

    /// The part of the range that stands for no
    #[inline(always)]
    fn of(self, range: u32) -> u32 {
        (range >> Self::BITS) * u32::from(self.0)
    }

    #[inline(always)]
    fn learn(&mut self, answer: bool) {
        if answer {
            self.0 -= self.0 >> Self::INERTIA;
        } else {
            self.0 += ((1 << Self::BITS) - self.0) >> Self::INERTIA;
        }
    }
}

trait Coder {
    /// Writes the answer, or ignores it and reads one
    fn code(&mut self, probability: &mut Probability, answer: bool) -> bool;
}

/// Below this the range would get too small for the probabilities
const LOWEST_RANGE: u32 = 1 << 24;

/// Every answer makes the range smaller, and in the end any number in it stands for all of them
struct Encoder {
    /// Where the range starts. It can reach the byte above 32 bits.
    low: u64,
    range: u32,
    /// The byte before, which still changes if `low` gets that large, and how many 0xFF follow
    last: u8,
    waiting: usize,
    data: Vec<u8>,
}

impl Encoder {
    fn next_byte(&mut self) {
        let next = (self.low >> 24) as u8;
        let carry = self.low > u64::from(u32::MAX);
        if next == 0xFF && !carry {
            self.waiting += 1;
        } else {
            self.data.push(self.last.wrapping_add(carry.into()));
            let waiting = if carry { 0 } else { 0xFF };
            self.data.extend(std::iter::repeat_n(waiting, self.waiting));
            (self.last, self.waiting) = (next, 0);
        }
        self.low = (self.low & 0x00FF_FFFF) << 8;
    }

    fn finish(mut self) -> Vec<u8> {
        (0..5).for_each(|_| self.next_byte());
        // Before the first byte there is nothing to change, so it is 0. After the end zeros are read.
        self.data.remove(0);
        let end = self.data.iter().rposition(|byte| *byte != 0).map_or(0, |last| last + 1);
        self.data.truncate(end);
        self.data
    }
}

impl Coder for Encoder {
    #[inline(always)]
    fn code(&mut self, probability: &mut Probability, answer: bool) -> bool {
        let no = probability.of(self.range);
        if answer {
            self.low += u64::from(no);
            self.range -= no;
        } else {
            self.range = no;
        }
        probability.learn(answer);
        while self.range < LOWEST_RANGE {
            self.range <<= 8;
            self.next_byte();
        }
        answer
    }
}

struct Decoder<'a> {
    /// The number, counted from the start of the range
    code: u32,
    range: u32,
    data: std::slice::Iter<'a, u8>,
}

impl Decoder<'_> {
    fn next_byte(&mut self) {
        self.code = self.code << 8 | u32::from(self.data.next().copied().unwrap_or(0));
    }
}

impl Coder for Decoder<'_> {
    #[inline(always)]
    fn code(&mut self, probability: &mut Probability, _: bool) -> bool {
        let no = probability.of(self.range);
        let answer = self.code >= no;
        if answer {
            self.code -= no;
            self.range -= no;
        } else {
            self.range = no;
        }
        probability.learn(answer);
        while self.range < LOWEST_RANGE {
            self.range <<= 8;
            self.next_byte();
        }
        answer
    }
}

#[cfg(test)]
mod tests {
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    use super::*;

    fn packed_size(ids: &[u16; BLOCKS], count: usize) -> usize {
        let packed = pack(ids, count);
        assert!(unpack(&packed, count) == *ids, "{count}");
        packed.len()
    }

    #[test]
    fn all_blocks_come_back() {
        let mut random = StdRng::seed_from_u64(1);
        for count in [2, 3, 4, 5, 16, 17, 100, 256, 257, 4096] {
            for round in 0..20 {
                // From nothing but noise to large areas with a few blocks in them
                let rare = [1.0, 0.5, 0.1, 0.01, 0.001][round % 5];
                let mut last = 0;
                let ids = std::array::from_fn(|_| {
                    if random.gen_bool(rare) {
                        last = random.gen_range(0..count) as u16;
                    }
                    last
                });
                packed_size(&ids, count);
            }
        }
    }

    #[test]
    fn the_highest_and_the_lowest_numbers_come_back() {
        for count in [2, 256, 4096] {
            let highest = count as u16 - 1;
            assert!(packed_size(&[0; BLOCKS], count) < 16);
            assert!(packed_size(&[highest; BLOCKS], count) < 32);
            packed_size(&std::array::from_fn(|index| if index % 2 == 0 { highest } else { 0 }), count);
            packed_size(&std::array::from_fn(|index| if index == BLOCKS - 1 { highest } else { 0 }), count);
        }
    }

    #[test]
    fn noise_takes_hardly_more_than_its_bits() {
        let mut random = StdRng::seed_from_u64(2);
        let ids = std::array::from_fn(|_| random.gen_range(0..256));
        assert!(packed_size(&ids, 256) < BLOCKS * 11 / 10);
    }

    #[test]
    fn layers_and_hills_are_small() {
        let layers = std::array::from_fn(|index| (index / 256 / 4) as u16);
        assert!(packed_size(&layers, 4) < 60);
        let hills = std::array::from_fn(|index| {
            let (x, z, y) = (index % 16, index / 16 % 16, index / 256);
            u16::from(y < (x * z) / 16 + 2)
        });
        // One bit for each would be 512 bytes
        assert!(packed_size(&hills, 2) < 100);
    }
}
