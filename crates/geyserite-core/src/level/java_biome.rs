//! Java Edition biome information
//!
//! Ported from: org/geysermc/geyser/level/JavaBiome.java

use crate::registry::java::reader::Context;
use crate::registry::BiomeIdentifiers;
use crate::util::nbt_map::NbtMapExt;

/// The information we store from a Java biome
///
/// Java also keeps the look of biomes that Bedrock doesn't have. It only needs that for the
/// registries of a server it runs in, which standalone has none of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JavaBiome {
    /// The vanilla Bedrock biome, or `BiomeIdentifiers::UNKNOWN_BIOME` when there is none. A custom
    /// biome comes before it.
    pub bedrock_id: i32,
    pub temperature: f32,
    pub downfall: f32,
    /// Whether rain or snow falls in this biome
    pub has_precipitation: bool,
}

impl JavaBiome {
    /// Ported from: `BiomeTranslator.loadServerBiome`
    pub fn read(key: &str, context: &Context) -> Result<Self, String> {
        let biome = context.data_as_map()?;
        Ok(Self {
            bedrock_id: BiomeIdentifiers::get_bedrock_id_or_unknown(key),
            temperature: biome.number("temperature").unwrap_or_default() as f32,
            downfall: biome.number("downfall").unwrap_or_default() as f32,
            has_precipitation: biome.byte("has_precipitation") != 0,
        })
    }
}
