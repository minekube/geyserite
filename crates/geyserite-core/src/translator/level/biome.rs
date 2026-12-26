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
use crate::util::chunk::index_xzy_to_yzx;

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

    /// Everything that this gives, for the ids of the registry and an unknown one
    pub fn bedrock_ids(&self) -> Vec<i32> {
        (-1..self.java_biomes.len() as i32).map(|java_id| self.bedrock_id(java_id)).collect()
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

        let mut ids = [0; BLOCK_STORAGE_SIZE];
        storage.copy_to(&mut ids);
        let java_ids = match palette {
            Palette::Singleton(_) => return only(0),
            Palette::List(states) => states,
            Palette::Global => return self.global_to_bedrock(&mut ids),
        };
        if ids.iter().all(|id| *id == ids[0]) {
            return only(ids[0]);
        }
        let indices = BitArrayVersion::for_bits_ceil(storage.bits_per_entry())
            .expect("a palette has at most 8 bits per entry")
            .create_array_from(BLOCK_STORAGE_SIZE, |xzy| ids[index_xzy_to_yzx(xzy)] as u32);
        BlockStorage::from_parts(indices, java_ids.iter().map(|id| self.bedrock_id(*id)).collect())
    }

    /// The palette starts with 0, and the others follow in the order in which they appear in Java
    fn global_to_bedrock(&self, ids: &mut [i32; BLOCK_STORAGE_SIZE]) -> BlockStorage {
        let mut palette = vec![0];
        // Most of them are the same as the one before
        let mut last = None;
        for id in ids.iter_mut() {
            let index = match last {
                Some((java_id, index)) if java_id == *id => index,
                _ => {
                    let biome = self.bedrock_id(*id);
                    let known = palette.iter().position(|it| *it == biome);
                    known.unwrap_or_else(|| {
                        palette.push(biome);
                        palette.len() - 1
                    }) as i32
                }
            };
            last = Some((*id, index));
            *id = index;
        }
        let indices = BlockStorage::version_for(palette.len())
            .create_array_from(BLOCK_STORAGE_SIZE, |xzy| ids[index_xzy_to_yzx(xzy)] as u32);
        BlockStorage::from_parts(indices, palette)
    }
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::data::chunk::BitStorage;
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
        let list = section(Palette::List(vec![0, 3]), 1, &blocks);
        let global = section(Palette::Global, 9, &as_global);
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
        let singleton = Palette::Singleton(1);
        let singleton = DataPalette::new(singleton, None, PaletteType::Biome, 2);
        // The other biome of the palette isn't used
        let list = section(Palette::List(vec![1, 0]), 1, &[]);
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
