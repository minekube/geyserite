//! Converts the biomes of a chunk
//!
//! Ported from: org/geysermc/geyser/translator/level/BiomeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/BiomeTranslator.java

use std::collections::HashMap;

use geyserite_protocol_java::data::chunk::{DataPalette, Palette};

use crate::level::chunk::bitarray::BitArrayVersion;
use crate::level::chunk::{BlockStorage, BLOCK_STORAGE_SIZE};
use crate::level::{JavaBiome, JavaDimension};
use crate::registry::java::JavaRegistry;
use crate::registry::BiomeIdentifiers;

/// Gives the Bedrock biomes for the biomes of a Java server
pub struct BiomeTranslator<'a> {
    java_biomes: &'a JavaRegistry<JavaBiome>,
    /// The custom biomes that the client knows, by the id of the Java biome
    custom_ids: &'a HashMap<i32, i32>,
    /// A vanilla biome that fits to the dimension
    fallback: i32,
}

impl<'a> BiomeTranslator<'a> {
    pub fn new(
        java_biomes: &'a JavaRegistry<JavaBiome>,
        custom_ids: &'a HashMap<i32, i32>,
        dimension: Option<&JavaDimension>,
    ) -> Self {
        Self { java_biomes, custom_ids, fallback: BiomeIdentifiers::fallback_biome_id(dimension) }
    }

    fn bedrock_id(&self, java_id: i32) -> i32 {
        let Some(biome) = self.java_biomes.get(java_id) else { return self.fallback };
        match self.custom_ids.get(&java_id) {
            Some(custom_id) => *custom_id,
            None if biome.bedrock_id == BiomeIdentifiers::UNKNOWN_BIOME => self.fallback,
            None => biome.bedrock_id,
        }
    }

    /// Bedrock has the biomes of a section in the same format as its blocks
    ///
    /// Ported from: `BiomeTranslator.toNewBedrockBiome`
    pub fn to_bedrock(&self, biomes: &DataPalette) -> BlockStorage {
        let palette = biomes.palette();
        let only = |id| {
            let bedrock_id = self.bedrock_id(palette.id_to_state(id));
            BlockStorage::with_version(bedrock_id, BitArrayVersion::V0)
        };
        let Some(storage) = biomes.storage() else { return only(0) };

        let java_ids = match palette {
            Palette::Singleton(_) => return only(0),
            Palette::List(palette) => palette.states(),
            Palette::Map(palette) => palette.states(),
            Palette::Global(_) => {
                let mut bedrock = BlockStorage::new(0);
                for index in 0..BLOCK_STORAGE_SIZE {
                    bedrock.set_full_block(bedrock_index(index), self.bedrock_id(storage.get(index)));
                }
                return bedrock;
            }
        };
        let first = storage.get(0);
        if (1..BLOCK_STORAGE_SIZE).all(|index| storage.get(index) == first) {
            return only(first as usize);
        }
        let mut indices = BitArrayVersion::for_bits_ceil(storage.bits_per_entry())
            .expect("a palette has at most 8 bits per entry")
            .create_array(BLOCK_STORAGE_SIZE);
        for index in 0..BLOCK_STORAGE_SIZE {
            indices.set(bedrock_index(index), storage.get(index) as u32);
        }
        BlockStorage::from_parts(indices, java_ids.iter().map(|id| self.bedrock_id(*id)).collect())
    }
}

/// Java counts x, then z, then y, but Bedrock y, then z, then x
fn bedrock_index(java_index: usize) -> usize {
    let (x, z, y) = (java_index & 15, (java_index >> 4) & 15, java_index >> 8);
    (x << 8) | (z << 4) | y
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::data::chunk::{BitStorage, GlobalPalette, ListPalette, SingletonPalette};
    use geyserite_protocol_java::data::PaletteType;

    use super::*;

    const UNKNOWN: i32 = BiomeIdentifiers::UNKNOWN_BIOME;

    fn registry(bedrock_ids: &[i32]) -> JavaRegistry<JavaBiome> {
        let keys: Vec<_> = (0..bedrock_ids.len()).map(|id| format!("test:{id}")).collect();
        let biome =
            |bedrock_id: &i32| JavaBiome { bedrock_id: *bedrock_id, temperature: 0.0, downfall: 0.0, has_precipitation: false };
        keys.iter().map(String::as_str).zip(bedrock_ids.iter().map(biome)).collect()
    }

    fn section(palette: Palette, bits: u8, biomes: &[((usize, usize, usize), i32)]) -> DataPalette {
        let mut storage = BitStorage::new(bits, BLOCK_STORAGE_SIZE);
        for ((x, y, z), id) in biomes {
            storage.set((y << 8) | (z << 4) | x, *id);
        }
        DataPalette::new(palette, Some(storage), PaletteType::Biome, 1 << bits)
    }

    #[test]
    fn every_block_has_its_biome() {
        BiomeIdentifiers::load();
        let java_biomes = registry(&[10, 11, 12, 13]);
        let custom_ids = HashMap::new();
        let translator = BiomeTranslator::new(&java_biomes, &custom_ids, None);
        let blocks = [((1, 0, 0), 1), ((15, 2, 7), 1), ((0, 15, 3), 1)];
        let as_global = blocks.map(|(position, _)| (position, 3));
        let list = section(Palette::List(ListPalette::with_states(1, vec![0, 3])), 1, &blocks);
        let global = section(Palette::Global(GlobalPalette::new()), 9, &as_global);
        for biomes in [list, global] {
            let bedrock = translator.to_bedrock(&biomes);
            for (x, y, z) in positions() {
                let expected = if blocks.iter().any(|(position, _)| *position == (x, y, z)) { 13 } else { 10 };
                assert_eq!(bedrock.get_full_block((x << 8) | (z << 4) | y), expected, "{x} {y} {z}");
            }
        }
    }

    fn positions() -> impl Iterator<Item = (usize, usize, usize)> {
        (0..BLOCK_STORAGE_SIZE).map(|i| (i % 16, i / 16 % 16, i / 256))
    }

    #[test]
    fn a_section_with_one_biome_is_short() {
        BiomeIdentifiers::load();
        let java_biomes = registry(&[10, 11]);
        let custom_ids = HashMap::new();
        let translator = BiomeTranslator::new(&java_biomes, &custom_ids, None);
        let singleton = Palette::Singleton(SingletonPalette::new(1));
        let singleton = DataPalette::new(singleton, None, PaletteType::Biome, 2);
        // The other biome of the palette isn't used
        let list = section(Palette::List(ListPalette::with_states(1, vec![1, 0])), 1, &[]);
        for biomes in [singleton, list] {
            let bedrock = translator.to_bedrock(&biomes);
            assert_eq!(bedrock.palette(), [11]);
            assert_eq!(bedrock.bit_array().version(), BitArrayVersion::V0);
        }
    }

    #[test]
    fn custom_biomes_come_first_and_unknown_ones_fit_to_the_dimension() {
        BiomeIdentifiers::load();
        let java_biomes = registry(&[10, 11, UNKNOWN, UNKNOWN]);
        // The last one isn't in the registry
        let custom_ids = HashMap::from([(1, 30000), (2, 30001), (7, 30002)]);
        let translator = BiomeTranslator::new(&java_biomes, &custom_ids, None);
        let ocean = BiomeIdentifiers::get_bedrock_id("minecraft:ocean");
        let ids = [0, 1, 2, 3, 7, -1].map(|id| translator.bedrock_id(id));
        assert_eq!(ids, [10, 30000, 30001, ocean, ocean, ocean]);
    }
}
