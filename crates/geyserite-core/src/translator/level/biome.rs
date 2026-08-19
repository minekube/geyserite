//! Biome translator
//!
//! Ported from: org/geysermc/geyser/translator/level/BiomeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/BiomeTranslator.java
//!
//! Converts Java biome data to Bedrock format for chunk sections.

use geyserite_protocol_java::data::chunk::{DataPalette, Palette};

use crate::level::chunk::bitarray::BitArrayVersion;
use crate::level::chunk::BlockStorage;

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
            Palette::Singleton(p) => {
                // Single biome for entire section - very efficient
                let java_biome_id = p.state();
                let bedrock_biome_id = biome_lookup(java_biome_id);
                BlockStorage::with_version(bedrock_biome_id, BitArrayVersion::V0)
            }
            Palette::List(p) => {
                Self::convert_palette_biome(biome_data, p.states(), &biome_lookup)
            }
            Palette::Map(p) => {
                Self::convert_palette_biome(biome_data, p.states(), &biome_lookup)
            }
            Palette::Global(_) => {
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

        // Prevent resizing by allocating appropriate bit array size
        let bits_per_entry = storage.map(|s| s.bits_per_entry()).unwrap_or(0);
        let bit_array = BitArrayVersion::for_bits_ceil(bits_per_entry)
            .unwrap_or(BitArrayVersion::V0)
            .create_array(4096);

        let mut bedrock_palette = Vec::with_capacity(java_palette.len());
        for &java_id in java_palette {
            bedrock_palette.push(biome_lookup(java_id));
        }

        let mut bedrock_storage = BlockStorage::from_parts(bit_array, bedrock_palette);

        // Each biome section is 4x4x4 entries, but Bedrock expects full 16x16x16
        // Expand 64 biome entries to 4096 block positions
        if let Some(java_storage) = storage {
            for i in 0..64 {
                let idx = java_storage.get(i);
                let x = i & 3;
                let y = (i >> 4) & 3;
                let z = (i >> 2) & 3;

                // Convert 4x4x4 biome coordinates to 16x16x16 block coordinates
                // Each biome covers a 4x4x4 region
                Self::multiply_id_to_storage(&mut bedrock_storage, idx as u32, x, y, z);
            }
        }

        bedrock_storage
    }

    /// Convert global palette biome data to Bedrock format
    fn convert_global_biome<F>(biome_data: &DataPalette, biome_lookup: &F) -> BlockStorage
    where
        F: Fn(i32) -> i32,
    {
        let mut storage = BlockStorage::new(0);

        // Each biome section is 4x4x4 entries (64 total)
        for i in 0..64 {
            let x = i & 3;
            let y = (i >> 4) & 3;
            let z = (i >> 2) & 3;

            // Get Java biome ID at this position
            let java_id = biome_data.get(x, y, z);
            let bedrock_id = biome_lookup(java_id);

            // Get or create palette index for this biome (implicitly done in multiply_id_to_storage_by_id)
            let _idx = storage.id_for(bedrock_id);

            // Expand to 16x16x16 block positions
            // Implementation note: storage.bit_array() must be called each time
            // as the palette may grow and change the bit array
            Self::multiply_id_to_storage_by_id(&mut storage, bedrock_id, x, y, z);
        }

        storage
    }

    /// Expand a biome ID at 4x4x4 position to all 4x4x4 block positions
    fn multiply_id_to_storage(storage: &mut BlockStorage, idx: u32, x: usize, y: usize, z: usize) {
        // Each biome coordinate covers 4 blocks
        for block_x in (x << 2)..((x << 2) + 4) {
            for block_z in (z << 2)..((z << 2) + 4) {
                for block_y in (y << 2)..((y << 2) + 4) {
                    // Bedrock block position: (x << 8) | (z << 4) | y
                    let block_pos = (block_x << 8) | (block_z << 4) | block_y;
                    storage.bit_array_mut().set(block_pos, idx);
                }
            }
        }
    }

    /// Expand a biome ID at 4x4x4 position using id_for (for global palette)
    fn multiply_id_to_storage_by_id(storage: &mut BlockStorage, biome_id: i32, x: usize, y: usize, z: usize) {
        let idx = storage.id_for(biome_id);
        // Each biome coordinate covers 4 blocks
        for block_x in (x << 2)..((x << 2) + 4) {
            for block_z in (z << 2)..((z << 2) + 4) {
                for block_y in (y << 2)..((y << 2) + 4) {
                    // Bedrock block position: (x << 8) | (z << 4) | y
                    let block_pos = (block_x << 8) | (block_z << 4) | block_y;
                    storage.bit_array_mut().set(block_pos, idx);
                }
            }
        }
    }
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
    use geyserite_protocol_java::data::chunk::palettes::SingletonPalette;

    #[test]
    fn test_uniform_list_palette_biome_takes_singleton_fast_path() {
        // A `List`-typed Java palette (not a Java-side `Singleton` palette) whose bit storage
        // happens to have all 64 entries pointing at the same palette index (index 0, the
        // default `BitStorage::new` fill value) should still produce a singleton `BlockStorage`
        // via the fast-path, matching commit 79aab691d ("Add biome uniform-section fast-path").
        use crate::level::chunk::BlockStorage as BedrockBlockStorage;
        use geyserite_protocol_java::data::chunk::{BitStorage, ListPalette};

        let storage = BitStorage::new(2, 64); // all entries default to index 0
        let list_palette = ListPalette::with_states(2, vec![42, 43, 44]);
        let palette = Palette::List(list_palette);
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
        use geyserite_protocol_java::data::chunk::{BitStorage, ListPalette};

        let mut storage = BitStorage::new(2, 64);
        storage.set(1, 1); // one entry differs from the rest (still index 0)
        let list_palette = ListPalette::with_states(2, vec![42, 43]);
        let palette = Palette::List(list_palette);
        let biome_data = DataPalette::new(palette, Some(storage), geyserite_protocol_java::data::PaletteType::Biome, 64);

        let result = BiomeTranslator::to_bedrock_biome(&biome_data, identity_biome_lookup);

        assert_eq!(result.palette().len(), 2);
        assert!(result.palette().contains(&42));
        assert!(result.palette().contains(&43));
    }

    #[test]
    fn test_singleton_biome() {
        // Create a singleton palette (all same biome)
        let palette = Palette::Singleton(SingletonPalette::new(1));
        let biome_data = DataPalette::new(palette, None, geyserite_protocol_java::data::PaletteType::Biome, 64);

        // Convert with identity lookup
        let result = BiomeTranslator::to_bedrock_biome(&biome_data, identity_biome_lookup);

        // Should be V0 (singleton) storage
        assert_eq!(result.palette().len(), 1);
        assert_eq!(result.palette()[0], 1);
    }
}
