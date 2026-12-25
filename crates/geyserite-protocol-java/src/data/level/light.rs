//! Light update data for Java protocol
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/LightUpdateData.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/level/LightUpdateData.java

use std::collections::HashSet;

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::error::Result;
use crate::packet::{read_byte_array, read_list, write_byte_array, write_list};

/// Light update data sent with chunk data or as separate packet
#[derive(Debug, Clone, Default)]
pub struct LightUpdateData {
    /// Sections with sky light data
    pub sky_light_mask: HashSet<i64>,
    /// Sections with block light data
    pub block_light_mask: HashSet<i64>,
    /// Sections with empty sky light
    pub empty_sky_light_mask: HashSet<i64>,
    /// Sections with empty block light
    pub empty_block_light_mask: HashSet<i64>,
    /// Sky light data per section (2048 bytes each)
    pub sky_light: Vec<Vec<u8>>,
    /// Block light data per section (2048 bytes each)
    pub block_light: Vec<Vec<u8>>,
}

impl LightUpdateData {
    pub fn new(
        sky_light_mask: HashSet<i64>,
        block_light_mask: HashSet<i64>,
        empty_sky_light_mask: HashSet<i64>,
        empty_block_light_mask: HashSet<i64>,
        sky_light: Vec<Vec<u8>>,
        block_light: Vec<Vec<u8>>,
    ) -> Self {
        Self {
            sky_light_mask,
            block_light_mask,
            empty_sky_light_mask,
            empty_block_light_mask,
            sky_light,
            block_light,
        }
    }

    /// Ported from: `MinecraftTypes.readLightUpdateData`
    pub(crate) fn read(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            sky_light_mask: read_bit_set(buf)?,
            block_light_mask: read_bit_set(buf)?,
            empty_sky_light_mask: read_bit_set(buf)?,
            empty_block_light_mask: read_bit_set(buf)?,
            sky_light: read_list(buf, read_byte_array)?,
            block_light: read_list(buf, read_byte_array)?,
        })
    }

    /// Ported from: `MinecraftTypes.writeLightUpdateData`
    pub(crate) fn write(&self, buf: &mut BytesMut) {
        write_bit_set(buf, &self.sky_light_mask);
        write_bit_set(buf, &self.block_light_mask);
        write_bit_set(buf, &self.empty_sky_light_mask);
        write_bit_set(buf, &self.empty_block_light_mask);
        write_list(buf, &self.sky_light, |buf, light| write_byte_array(buf, light));
        write_list(buf, &self.block_light, |buf, light| write_byte_array(buf, light));
    }

    /// Create empty light data
    pub fn empty() -> Self {
        Self {
            sky_light_mask: HashSet::new(),
            block_light_mask: HashSet::new(),
            empty_sky_light_mask: HashSet::new(),
            empty_block_light_mask: HashSet::new(),
            sky_light: Vec::new(),
            block_light: Vec::new(),
        }
    }
}

/// Reads the indexes of the bits that are set in an array of longs
fn read_bit_set(buf: &mut Bytes) -> Result<HashSet<i64>> {
    let words = read_list(buf, |buf| Ok(buf.try_get_i64()?))?;
    let bits = words.iter().zip(0..).flat_map(|(word, index)| {
        (0..64).filter(move |bit| word >> bit & 1 != 0).map(move |bit| index * 64 + bit)
    });
    Ok(bits.collect())
}

fn write_bit_set(buf: &mut BytesMut, bits: &HashSet<i64>) {
    let mut words = vec![0i64; bits.iter().max().map_or(0, |last| *last as usize / 64 + 1)];
    for bit in bits {
        words[*bit as usize / 64] |= 1 << (bit % 64);
    }
    write_list(buf, &words, |buf, word| buf.put_i64(*word));
}
