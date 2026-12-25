//! Biome translator
//!
//! Ported from: org/geysermc/geyser/translator/level/BiomeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/BiomeTranslator.java
//!
//! Converts Java biome data to Bedrock format for chunk sections.

use geyserite_protocol_java::data::chunk::{DataPalette, Palette};

use crate::level::chunk::bitarray::BitArrayVersion;
use crate::level::chunk::{BlockStorage, BLOCK_STORAGE_SIZE};

/// The biomes of a section
const CELLS: usize = 64;

/// Biome translator for converting Java biome data to Bedrock format
pub struct BiomeTranslator;

impl BiomeTranslator {
    /// Convert Java biome palette to Bedrock block storage format
    ///
    /// As of 1.17.10+: Bedrock expects the same format as a chunk section
    /// but filled with biome IDs instead of block IDs.
    /// As of 1.18+: This is the same as Java Edition format.
    ///
    /// # Arguments
    /// * `biome_data` - Java biome palette data
    /// * `biome_lookup` - Function to convert Java biome registry ID to Bedrock biome ID
    pub fn to_bedrock_biome<F>(biome_data: &DataPalette, biome_lookup: F) -> BlockStorage
    where
        F: Fn(i32) -> i32,
    {
        let palette = biome_data.palette();

        match palette {
            Palette::Singleton(java_biome_id) => {
                // Single biome for entire section - very efficient
                BlockStorage::with_version(biome_lookup(*java_biome_id), BitArrayVersion::V0)
            }
            Palette::List(states) => Self::convert_palette_biome(biome_data, states, &biome_lookup),
            Palette::Global => {
                // Global palette - iterate through all biome positions
                Self::convert_global_biome(biome_data, &biome_lookup)
            }
        }
    }

    /// Convert a palette-based biome data to Bedrock format
    fn convert_palette_biome<F>(
        biome_data: &DataPalette,
        java_palette: &[i32],
        biome_lookup: &F,
    ) -> BlockStorage
    where
        F: Fn(i32) -> i32,
    {
        let storage = biome_data.storage();

        // Fast-path: if all 64 biome cells use the same palette index, use a singleton
        // instead of computing the full 4096-entry BitArray. Purely a performance
        // optimization - a singleton and a fully-expanded-but-uniform `BlockStorage` decode
        // to the same biome data on the Bedrock client.
        //
        // Ported from: commit 79aab691d ("Add biome uniform-section fast-path (#6312)").
        if let Some(java_storage) = storage {
            let first_idx = java_storage.get(0);
            let all_same = (1..64).all(|i| java_storage.get(i) == first_idx);
            if all_same {
                let java_id = java_palette.get(first_idx as usize).copied().unwrap_or(0);
                let bedrock_biome_id = biome_lookup(java_id);
                return BlockStorage::with_version(bedrock_biome_id, BitArrayVersion::V0);
            }
        }

        let bedrock_palette = java_palette.iter().map(|java_id| biome_lookup(*java_id)).collect();
        let bits_per_entry = storage.map_or(0, |storage| storage.bits_per_entry());
        let version = BitArrayVersion::for_bits_ceil(bits_per_entry).unwrap_or(BitArrayVersion::V0);
        let mut cells = [0; CELLS];
        if let Some(storage) = storage {
            storage.copy_to(&mut cells);
        }
        let bit_array = version.create_array_from(BLOCK_STORAGE_SIZE, |xzy| cells[cell_of(xzy)] as u32);
        BlockStorage::from_parts(bit_array, bedrock_palette)
    }

    /// Convert global palette biome data to Bedrock format
    fn convert_global_biome<F>(biome_data: &DataPalette, biome_lookup: &F) -> BlockStorage
    where
        F: Fn(i32) -> i32,
    {
        let mut cells = [0; CELLS];
        if let Some(storage) = biome_data.storage() {
            storage.copy_to(&mut cells);
        }
        let mut palette = vec![0];
        let ids = cells.map(|java_id| {
            let biome = biome_lookup(java_id);
            let known = palette.iter().position(|it| *it == biome);
            known.unwrap_or_else(|| {
                palette.push(biome);
                palette.len() - 1
            }) as u32
        });
        let bit_array = BlockStorage::version_for(palette.len())
            .create_array_from(BLOCK_STORAGE_SIZE, |xzy| ids[cell_of(xzy)]);
        BlockStorage::from_parts(bit_array, palette)
    }
}

/// Which of the 4x4x4 Java cells a Bedrock block is in. Java counts x first, then z and y.
fn cell_of(xzy: usize) -> usize {
    let (x, z, y) = (xzy >> 8, xzy >> 4 & 0xF, xzy & 0xF);
    (y >> 2) << 4 | (z >> 2) << 2 | x >> 2
}

/// Default biome lookup that returns the Java ID directly
/// (Use this when no biome mapping is available)
#[allow(dead_code)]
pub fn identity_biome_lookup(java_id: i32) -> i32 {
    java_id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_uniform_list_palette_biome_takes_singleton_fast_path() {
        // A `List`-typed Java palette (not a Java-side `Singleton` palette) whose bit storage
        // happens to have all 64 entries pointing at the same palette index (index 0, the
        // default `BitStorage::new` fill value) should still produce a singleton `BlockStorage`
        // via the fast-path, matching commit 79aab691d ("Add biome uniform-section fast-path").
        use crate::level::chunk::BlockStorage as BedrockBlockStorage;
        use geyserite_protocol_java::data::chunk::BitStorage;

        let storage = BitStorage::new(2, 64); // all entries default to index 0
        let palette = Palette::List(vec![42, 43, 44]);
        let biome_data = DataPalette::new(palette, Some(storage), geyserite_protocol_java::data::PaletteType::Biome, 64);

        let result = BiomeTranslator::to_bedrock_biome(&biome_data, identity_biome_lookup);

        let expected = BedrockBlockStorage::with_version(42, BitArrayVersion::V0);
        assert_eq!(result.palette(), expected.palette());
        assert_eq!(result.palette().len(), 1);
        assert_eq!(result.palette()[0], 42);
    }

    #[test]
    fn test_non_uniform_list_palette_biome_expands_fully() {
        // Sanity check the fast-path's negative case: when entries differ, the full 4096-entry
        // expansion still runs (palette should contain both distinct biome ids).
        use geyserite_protocol_java::data::chunk::BitStorage;

        let mut storage = BitStorage::new(2, 64);
        storage.set(1, 1); // one entry differs from the rest (still index 0)
        let palette = Palette::List(vec![42, 43]);
        let biome_data = DataPalette::new(palette, Some(storage), geyserite_protocol_java::data::PaletteType::Biome, 64);

        let result = BiomeTranslator::to_bedrock_biome(&biome_data, identity_biome_lookup);

        assert_eq!(result.palette().len(), 2);
        assert!(result.palette().contains(&42));
        assert!(result.palette().contains(&43));
    }

    #[test]
    fn test_singleton_biome() {
        // Create a singleton palette (all same biome)
        let palette = Palette::Singleton(1);
        let biome_data = DataPalette::new(palette, None, geyserite_protocol_java::data::PaletteType::Biome, 64);

        // Convert with identity lookup
        let result = BiomeTranslator::to_bedrock_biome(&biome_data, identity_biome_lookup);

        // Should be V0 (singleton) storage
        assert_eq!(result.palette().len(), 1);
        assert_eq!(result.palette()[0], 1);
    }
}
