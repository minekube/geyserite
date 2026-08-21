//! Biome definition list packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/BiomeDefinitionListPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/BiomeDefinitionListPacket.java
//!
//! Serializers:
//! - v313: Simple NBT compound containing biome definitions
//! - v582: Compressed NBT (CompressedBiomeDefinitionListSerializer_v582)
//! - v800: Binary format with BiomeDefinitions structure, indexed strings
//! - v827: Changes definition ID encoding (writes -1 for null directly, not via writeOptional)
//! - v844: BiomeDefinitionData removes spore/ash density fields, adds foliageSnow;
//!         BiomeClimateData reduced from 8 to 4 floats; adds hasDefaultOverworldSurface flag
//! - v859: Adds BiomeReplacementData to BiomeDefinitionChunkGenData
//! - v924: Adds the optional village type
//! - v975: Splits surface and subsurface builder data
//! - v1001: Expands noise-gradient block specifiers
//!
//! Packet ID: 122
//!
//! Tier 2 packet: NBT pre-v800, complex binary format v800+.
//!
//! This packet is sent to provide the client with biome definitions.
//! Pre-v800: NBT compound with biome data
//! v800+: Binary format with indexed strings and biome definitions

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 122
///
/// Sent to provide biome definitions to the client.
///
/// ## Version History
/// - Pre-v800: NBT compound containing biome definitions
/// - v800: Binary format with BiomeDefinitions structure, indexed strings
/// - v827: Changes definition ID encoding (writes -1 for null directly)
/// - v844: BiomeDefinitionData removes spore/ash density, adds foliageSnow;
///         BiomeClimateData reduced from 8 to 4 floats; adds hasDefaultOverworldSurface
/// - v859: Adds BiomeReplacementData to BiomeDefinitionChunkGenData
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/BiomeDefinitionListPacket.java
#[derive(Debug, Clone, Default)]
pub struct BiomeDefinitionListPacket {
    /// NBT data containing biome definitions (pre-v800)
    ///
    /// Stored as raw bytes for efficient roundtrip serialization.
    /// Deprecated in v800+ - use `biomes_data` instead.
    pub definitions: Vec<u8>,

    /// Binary biome definitions data (v800+)
    ///
    /// Stored as raw bytes for efficient roundtrip serialization.
    /// Contains indexed biome definitions in the CloudburstMC binary format.
    pub biomes_data: Vec<u8>,

    /// Parsed v844+ definitions. When present, serialization uses this model.
    pub biomes: Option<BiomeDefinitions>,
}

impl BiomeDefinitionListPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 122;

    /// Create a new empty BiomeDefinitionListPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with NBT definitions (pre-v800)
    pub fn with_definitions(definitions: Vec<u8>) -> Self {
        Self {
            definitions,
            biomes_data: Vec::new(),
            biomes: None,
        }
    }

    /// Create with binary biome data (v800+)
    pub fn with_biomes_data(biomes_data: Vec<u8>) -> Self {
        Self {
            definitions: Vec::new(),
            biomes_data,
            biomes: None,
        }
    }

    /// Create a packet from structured v844+ biome definitions.
    pub fn with_biomes(biomes: BiomeDefinitions) -> Self {
        Self {
            definitions: Vec::new(),
            biomes_data: Vec::new(),
            biomes: Some(biomes),
        }
    }
}

impl BedrockPacket for BiomeDefinitionListPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::BiomeDefinitionList
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for BiomeDefinitionListPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 800 {
            if version >= 844 {
                if let Some(biomes) = &self.biomes {
                    write_biomes_v844(buf, biomes, version)?;
                } else if !self.biomes_data.is_empty() {
                    buf.extend_from_slice(&self.biomes_data);
                } else {
                    buf.put_u8(0);
                    buf.put_u8(0);
                }
            } else if !self.biomes_data.is_empty() {
                buf.extend_from_slice(&self.biomes_data);
            } else {
                // Write empty arrays: biome definitions (0 length) + strings (0 length)
                buf.put_u8(0); // VarInt 0 for biome definitions array length
                buf.put_u8(0); // VarInt 0 for strings array length
            }
        } else {
            // Pre-v800: NBT format
            if self.definitions.is_empty() {
                // Empty NBT compound
                buf.put_u8(10); // Compound tag type
                buf.put_u16_le(0); // Empty name length
                buf.put_u8(0); // End tag
            } else {
                buf.extend_from_slice(&self.definitions);
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if version >= 800 {
            let biomes_data = buf.to_vec();
            let biomes = if version >= 844 {
                let mut structured = buf.clone();
                let parsed = read_biomes_v844(&mut structured, version)?;
                if structured.has_remaining() {
                    return Err(ProtocolError::DeserializeError(format!(
                        "{} trailing bytes in biome definitions",
                        structured.remaining()
                    )));
                }
                Some(parsed)
            } else {
                None
            };
            buf.advance(buf.remaining());

            Ok(Self {
                definitions: Vec::new(),
                biomes_data,
                biomes,
            })
        } else {
            // Pre-v800: NBT format
            let definitions = read_nbt_compound(buf)?;

            Ok(Self {
                definitions,
                biomes_data: Vec::new(),
                biomes: None,
            })
        }
    }
}

/// Indexed v844+ biome definitions and their trailing string table.
///
/// Ported from: org.cloudburstmc.protocol.bedrock.data.biome.BiomeDefinitions.java
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeDefinitions {
    pub definitions: Vec<IndexedBiomeDefinition>,
    /// Populated by decoding. Callers constructing source-level data can leave
    /// this empty; strings are interned in first-use order during serialization.
    pub strings: Vec<String>,
}

/// A source string or a decoded reference into `BiomeDefinitions::strings`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BiomeString {
    Value(String),
    Index(u16),
}

impl Default for BiomeString {
    fn default() -> Self {
        Self::Value(String::new())
    }
}

impl From<&str> for BiomeString {
    fn from(value: &str) -> Self {
        Self::Value(value.to_owned())
    }
}

impl From<String> for BiomeString {
    fn from(value: String) -> Self {
        Self::Value(value)
    }
}

impl BiomeString {
    fn wire_index(&self) -> Result<u16, ProtocolError> {
        match self {
            Self::Index(index) => Ok(*index),
            Self::Value(_) => Err(ProtocolError::SerializeError(
                "biome string was not interned".to_owned(),
            )),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct IndexedBiomeDefinition {
    pub name: BiomeString,
    pub definition: BiomeDefinitionData,
}

/// Ported from: org.cloudburstmc.protocol.bedrock.data.biome.BiomeDefinitionData.java
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeDefinitionData {
    pub id: Option<i16>,
    pub temperature: f32,
    pub downfall: f32,
    pub foliage_snow: f32,
    pub depth: f32,
    pub scale: f32,
    pub map_water_color: u32,
    pub rain: bool,
    pub tags: Option<Vec<BiomeString>>,
    pub chunk_gen_data: Option<BiomeDefinitionChunkGenData>,
}

/// Ported from: org.cloudburstmc.protocol.bedrock.data.biome.BiomeDefinitionChunkGenData.java
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeDefinitionChunkGenData {
    pub climate: Option<BiomeClimateData>,
    pub consolidated_features: Option<Vec<BiomeConsolidatedFeatureData>>,
    pub mountain_params: Option<BiomeMountainParamsData>,
    pub surface_material_adjustment: Option<BiomeSurfaceMaterialAdjustmentData>,
    pub surface_material: Option<BiomeSurfaceMaterialData>,
    pub has_default_overworld_surface: bool,
    pub has_swamp_surface: bool,
    pub has_frozen_ocean_surface: bool,
    pub has_the_end_surface: bool,
    pub mesa_surface: Option<BiomeMesaSurfaceData>,
    pub capped_surface: Option<BiomeCappedSurfaceData>,
    pub overworld_gen_rules: Option<BiomeOverworldGenRulesData>,
    pub multinoise_gen_rules: Option<BiomeMultinoiseGenRulesData>,
    pub legacy_world_gen_rules: Option<BiomeLegacyWorldGenRulesData>,
    pub biome_replacements: Option<Vec<BiomeReplacementData>>,
    pub village_type: Option<u8>,
    pub surface_builder_data: Option<BiomeSurfaceBuilderData>,
    pub subsurface_builder_data: Option<BiomeSurfaceBuilderData>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeClimateData {
    pub temperature: f32,
    pub downfall: f32,
    pub snow_accumulation_min: f32,
    pub snow_accumulation_max: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeConsolidatedFeatureData {
    pub scatter: BiomeScatterParamData,
    pub feature: BiomeString,
    pub identifier: BiomeString,
    pub pass: BiomeString,
    pub internal_use: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeScatterParamData {
    pub coordinates: Vec<BiomeCoordinateData>,
    pub evaluation_order: i32,
    pub chance_percent_type: Option<i32>,
    pub chance_percent: BiomeString,
    pub chance_numerator: i32,
    pub chance_denominator: i32,
    pub iterations_type: Option<i32>,
    pub iterations: BiomeString,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeCoordinateData {
    pub min_value_type: Option<i32>,
    pub min_value: BiomeString,
    pub max_value_type: Option<i32>,
    pub max_value: BiomeString,
    pub grid_offset: u32,
    pub grid_step_size: u32,
    pub distribution: i32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeMountainParamsData {
    pub steep_block: Option<i32>,
    pub north_slopes: bool,
    pub south_slopes: bool,
    pub west_slopes: bool,
    pub east_slopes: bool,
    pub top_slide_enabled: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeSurfaceMaterialAdjustmentData {
    pub biome_elements: Vec<BiomeElementData>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeElementData {
    pub noise_frequency_scale: f32,
    pub noise_lower_bound: f32,
    pub noise_upper_bound: f32,
    pub height_min_type: Option<i32>,
    pub height_min: BiomeString,
    pub height_max_type: Option<i32>,
    pub height_max: BiomeString,
    pub adjusted_materials: BiomeSurfaceMaterialData,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeSurfaceMaterialData {
    pub top_block: Option<i32>,
    pub mid_block: Option<i32>,
    pub sea_floor_block: Option<i32>,
    pub foundation_block: Option<i32>,
    pub sea_block: Option<i32>,
    pub sea_floor_depth: i32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeMesaSurfaceData {
    pub clay_material: Option<i32>,
    pub hard_clay_material: Option<i32>,
    pub bryce_pillars: bool,
    pub has_forest: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeCappedSurfaceData {
    pub floor_blocks: Vec<Option<i32>>,
    pub ceiling_blocks: Vec<Option<i32>>,
    pub sea_block: Option<i32>,
    pub foundation_block: Option<i32>,
    pub beach_block: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeWeightedData {
    pub biome: BiomeString,
    pub weight: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeConditionalTransformationData {
    pub weighted_biomes: Vec<BiomeWeightedData>,
    pub condition_json: BiomeString,
    pub min_passing_neighbors: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeWeightedTemperatureData {
    pub temperature: i32,
    pub weight: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeOverworldGenRulesData {
    pub hills_transformations: Vec<BiomeWeightedData>,
    pub mutate_transformations: Vec<BiomeWeightedData>,
    pub river_transformations: Vec<BiomeWeightedData>,
    pub shore_transformations: Vec<BiomeWeightedData>,
    pub pre_hills_edge_transformations: Vec<BiomeConditionalTransformationData>,
    pub post_shore_transformations: Vec<BiomeConditionalTransformationData>,
    pub climate_transformations: Vec<BiomeWeightedTemperatureData>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeMultinoiseGenRulesData {
    pub temperature: f32,
    pub humidity: f32,
    pub altitude: f32,
    pub weirdness: f32,
    pub weight: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeLegacyWorldGenRulesData {
    pub legacy_pre_hills: Vec<BiomeConditionalTransformationData>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeReplacementData {
    pub biome: u16,
    pub dimension: u16,
    pub target_biomes: Vec<u16>,
    pub amount: f32,
    pub noise_frequency_scale: f32,
    pub replacement_index: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeSurfaceBuilderData {
    pub surface_materials: Option<BiomeSurfaceMaterialData>,
    pub has_default_overworld_surface: bool,
    pub has_swamp_surface: bool,
    pub has_frozen_ocean_surface: bool,
    pub has_the_end_surface: bool,
    pub mesa_surface: Option<BiomeMesaSurfaceData>,
    pub capped_surface: Option<BiomeCappedSurfaceData>,
    pub noise_gradient_surface: Option<BiomeNoiseGradientSurfaceData>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BiomeNoiseGradientSurfaceData {
    pub non_replaceable_blocks: Vec<i32>,
    pub gradient_blocks: Vec<NoiseBlockSpecifier>,
    pub noise: String,
    pub first_octave: i32,
    pub amplitudes: Vec<f32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NoiseBlockSpecifier {
    pub noise: Option<String>,
    pub threshold: f32,
    pub range_min: f32,
    pub range_max: f32,
    pub block: i32,
}

fn normalize_biome_strings(biomes: &mut BiomeDefinitions) -> Result<(), ProtocolError> {
    let mut strings = std::mem::take(&mut biomes.strings);
    for indexed in &mut biomes.definitions {
        intern_biome_string(&mut indexed.name, &mut strings)?;
        let definition = &mut indexed.definition;
        if let Some(tags) = &mut definition.tags {
            for tag in tags {
                intern_biome_string(tag, &mut strings)?;
            }
        }
        if let Some(chunk) = &mut definition.chunk_gen_data {
            if let Some(features) = &mut chunk.consolidated_features {
                for feature in features {
                    for coordinate in &mut feature.scatter.coordinates {
                        intern_biome_string(&mut coordinate.min_value, &mut strings)?;
                        intern_biome_string(&mut coordinate.max_value, &mut strings)?;
                    }
                    intern_biome_string(&mut feature.scatter.chance_percent, &mut strings)?;
                    intern_biome_string(&mut feature.scatter.iterations, &mut strings)?;
                    intern_biome_string(&mut feature.feature, &mut strings)?;
                    intern_biome_string(&mut feature.identifier, &mut strings)?;
                    intern_biome_string(&mut feature.pass, &mut strings)?;
                }
            }
            if let Some(adjustment) = &mut chunk.surface_material_adjustment {
                for element in &mut adjustment.biome_elements {
                    intern_biome_string(&mut element.height_min, &mut strings)?;
                    intern_biome_string(&mut element.height_max, &mut strings)?;
                }
            }
            if let Some(rules) = &mut chunk.overworld_gen_rules {
                intern_weighted_biomes(&mut rules.hills_transformations, &mut strings)?;
                intern_weighted_biomes(&mut rules.mutate_transformations, &mut strings)?;
                intern_weighted_biomes(&mut rules.river_transformations, &mut strings)?;
                intern_weighted_biomes(&mut rules.shore_transformations, &mut strings)?;
                intern_conditionals(&mut rules.pre_hills_edge_transformations, &mut strings)?;
                intern_conditionals(&mut rules.post_shore_transformations, &mut strings)?;
            }
            if let Some(rules) = &mut chunk.legacy_world_gen_rules {
                intern_conditionals(&mut rules.legacy_pre_hills, &mut strings)?;
            }
        }
    }
    biomes.strings = strings;
    Ok(())
}

fn intern_weighted_biomes(
    values: &mut [BiomeWeightedData],
    strings: &mut Vec<String>,
) -> Result<(), ProtocolError> {
    for value in values {
        intern_biome_string(&mut value.biome, strings)?;
    }
    Ok(())
}

fn intern_conditionals(
    values: &mut [BiomeConditionalTransformationData],
    strings: &mut Vec<String>,
) -> Result<(), ProtocolError> {
    for value in values {
        intern_weighted_biomes(&mut value.weighted_biomes, strings)?;
        intern_biome_string(&mut value.condition_json, strings)?;
    }
    Ok(())
}

fn intern_biome_string(
    value: &mut BiomeString,
    strings: &mut Vec<String>,
) -> Result<(), ProtocolError> {
    let BiomeString::Value(text) = value else {
        let index = value.wire_index()? as usize;
        if index >= strings.len() {
            return Err(ProtocolError::SerializeError(format!(
                "biome string index {index} exceeds table length {}",
                strings.len()
            )));
        }
        return Ok(());
    };
    let index = if let Some(index) = strings.iter().position(|existing| existing == text) {
        index
    } else {
        strings.push(text.clone());
        strings.len() - 1
    };
    let index = u16::try_from(index).map_err(|_| {
        ProtocolError::SerializeError("biome string table exceeds u16 indices".to_owned())
    })?;
    *value = BiomeString::Index(index);
    Ok(())
}

fn resolve_biome_strings(biomes: &mut BiomeDefinitions) -> Result<(), ProtocolError> {
    let strings = biomes.strings.clone();
    for indexed in &mut biomes.definitions {
        resolve_biome_string(&mut indexed.name, &strings)?;
        let definition = &mut indexed.definition;
        if let Some(tags) = &mut definition.tags {
            for tag in tags {
                resolve_biome_string(tag, &strings)?;
            }
        }
        if let Some(chunk) = &mut definition.chunk_gen_data {
            if let Some(features) = &mut chunk.consolidated_features {
                for feature in features {
                    for coordinate in &mut feature.scatter.coordinates {
                        resolve_biome_string(&mut coordinate.min_value, &strings)?;
                        resolve_biome_string(&mut coordinate.max_value, &strings)?;
                    }
                    resolve_biome_string(&mut feature.scatter.chance_percent, &strings)?;
                    resolve_biome_string(&mut feature.scatter.iterations, &strings)?;
                    resolve_biome_string(&mut feature.feature, &strings)?;
                    resolve_biome_string(&mut feature.identifier, &strings)?;
                    resolve_biome_string(&mut feature.pass, &strings)?;
                }
            }
            if let Some(adjustment) = &mut chunk.surface_material_adjustment {
                for element in &mut adjustment.biome_elements {
                    resolve_biome_string(&mut element.height_min, &strings)?;
                    resolve_biome_string(&mut element.height_max, &strings)?;
                }
            }
            if let Some(rules) = &mut chunk.overworld_gen_rules {
                resolve_weighted_biomes(&mut rules.hills_transformations, &strings)?;
                resolve_weighted_biomes(&mut rules.mutate_transformations, &strings)?;
                resolve_weighted_biomes(&mut rules.river_transformations, &strings)?;
                resolve_weighted_biomes(&mut rules.shore_transformations, &strings)?;
                resolve_conditionals(&mut rules.pre_hills_edge_transformations, &strings)?;
                resolve_conditionals(&mut rules.post_shore_transformations, &strings)?;
            }
            if let Some(rules) = &mut chunk.legacy_world_gen_rules {
                resolve_conditionals(&mut rules.legacy_pre_hills, &strings)?;
            }
        }
    }
    biomes.strings.clear();
    Ok(())
}

fn resolve_weighted_biomes(
    values: &mut [BiomeWeightedData],
    strings: &[String],
) -> Result<(), ProtocolError> {
    for value in values {
        resolve_biome_string(&mut value.biome, strings)?;
    }
    Ok(())
}

fn resolve_conditionals(
    values: &mut [BiomeConditionalTransformationData],
    strings: &[String],
) -> Result<(), ProtocolError> {
    for value in values {
        resolve_weighted_biomes(&mut value.weighted_biomes, strings)?;
        resolve_biome_string(&mut value.condition_json, strings)?;
    }
    Ok(())
}

fn resolve_biome_string(value: &mut BiomeString, strings: &[String]) -> Result<(), ProtocolError> {
    let BiomeString::Index(index) = value else {
        return Ok(());
    };
    let text = strings.get(*index as usize).ok_or_else(|| {
        ProtocolError::DeserializeError(format!(
            "biome string index {index} exceeds table length {}",
            strings.len()
        ))
    })?;
    *value = BiomeString::Value(text.clone());
    Ok(())
}

fn write_biomes_v844(
    buf: &mut BytesMut,
    biomes: &BiomeDefinitions,
    version: i32,
) -> Result<(), ProtocolError> {
    let mut biomes = biomes.clone();
    normalize_biome_strings(&mut biomes)?;
    write_array(buf, &biomes.definitions, |buf, indexed| {
        buf.put_u16_le(indexed.name.wire_index()?);
        write_definition_v844(buf, &indexed.definition, version)
    })?;
    write_array(buf, &biomes.strings, |buf, value| {
        buf.write_string(value);
        Ok(())
    })
}

fn write_definition_v844(
    buf: &mut BytesMut,
    definition: &BiomeDefinitionData,
    version: i32,
) -> Result<(), ProtocolError> {
    buf.put_i16_le(definition.id.unwrap_or(-1));
    buf.put_f32_le(definition.temperature);
    buf.put_f32_le(definition.downfall);
    buf.put_f32_le(definition.foliage_snow);
    buf.put_f32_le(definition.depth);
    buf.put_f32_le(definition.scale);
    buf.put_u32_le(definition.map_water_color);
    buf.put_u8(u8::from(definition.rain));
    write_optional(buf, definition.tags.as_ref(), |buf, tags| {
        write_array(buf, tags, |buf, index| {
            buf.put_u16_le(index.wire_index()?);
            Ok(())
        })
    })?;
    write_optional(buf, definition.chunk_gen_data.as_ref(), |buf, data| {
        write_chunk_gen_data(buf, data, version)
    })
}

fn write_chunk_gen_data(
    buf: &mut BytesMut,
    data: &BiomeDefinitionChunkGenData,
    version: i32,
) -> Result<(), ProtocolError> {
    write_optional(buf, data.climate.as_ref(), write_climate)?;
    write_optional(buf, data.consolidated_features.as_ref(), |buf, features| {
        write_array(buf, features, write_consolidated_feature)
    })?;
    write_optional(buf, data.mountain_params.as_ref(), write_mountain_params)?;
    write_optional(
        buf,
        data.surface_material_adjustment.as_ref(),
        write_surface_material_adjustment,
    )?;

    if version >= 975 {
        write_optional(
            buf,
            data.overworld_gen_rules.as_ref(),
            write_overworld_rules,
        )?;
        write_optional(
            buf,
            data.multinoise_gen_rules.as_ref(),
            write_multinoise_rules,
        )?;
        write_optional(
            buf,
            data.legacy_world_gen_rules.as_ref(),
            write_legacy_rules,
        )?;
        write_optional(
            buf,
            data.biome_replacements.as_ref(),
            |buf, replacements| write_array(buf, replacements, write_biome_replacement),
        )?;
        write_optional(buf, data.village_type.as_ref(), |buf, village_type| {
            validate_ordinal(*village_type as i32, 4, "village type")?;
            buf.put_u8(*village_type);
            Ok(())
        })?;

        // Cloudburst v975 writes both builder bodies directly (without an
        // outer presence byte), despite its reader using readOptional.
        let surface = data.surface_builder_data.as_ref().ok_or_else(|| {
            ProtocolError::SerializeError("v975 surface builder data is required".to_owned())
        })?;
        write_surface_builder(buf, surface, version)?;
        let subsurface = data.subsurface_builder_data.as_ref().ok_or_else(|| {
            ProtocolError::SerializeError("v975 subsurface builder data is required".to_owned())
        })?;
        write_surface_builder(buf, subsurface, version)
    } else {
        write_optional(buf, data.surface_material.as_ref(), write_surface_material)?;
        buf.put_u8(u8::from(data.has_default_overworld_surface));
        buf.put_u8(u8::from(data.has_swamp_surface));
        buf.put_u8(u8::from(data.has_frozen_ocean_surface));
        buf.put_u8(u8::from(data.has_the_end_surface));
        write_optional(buf, data.mesa_surface.as_ref(), write_mesa_surface)?;
        write_optional(buf, data.capped_surface.as_ref(), write_capped_surface)?;
        write_optional(
            buf,
            data.overworld_gen_rules.as_ref(),
            write_overworld_rules,
        )?;
        write_optional(
            buf,
            data.multinoise_gen_rules.as_ref(),
            write_multinoise_rules,
        )?;
        write_optional(
            buf,
            data.legacy_world_gen_rules.as_ref(),
            write_legacy_rules,
        )?;
        if version >= 859 {
            write_optional(
                buf,
                data.biome_replacements.as_ref(),
                |buf, replacements| write_array(buf, replacements, write_biome_replacement),
            )?;
        }
        if version >= 924 {
            write_optional(buf, data.village_type.as_ref(), |buf, village_type| {
                validate_ordinal(*village_type as i32, 4, "village type")?;
                buf.put_u8(*village_type);
                Ok(())
            })?;
        }
        Ok(())
    }
}

fn write_climate(buf: &mut BytesMut, data: &BiomeClimateData) -> Result<(), ProtocolError> {
    buf.put_f32_le(data.temperature);
    buf.put_f32_le(data.downfall);
    buf.put_f32_le(data.snow_accumulation_min);
    buf.put_f32_le(data.snow_accumulation_max);
    Ok(())
}

fn write_consolidated_feature(
    buf: &mut BytesMut,
    data: &BiomeConsolidatedFeatureData,
) -> Result<(), ProtocolError> {
    write_scatter(buf, &data.scatter)?;
    buf.put_u16_le(data.feature.wire_index()?);
    buf.put_u16_le(data.identifier.wire_index()?);
    buf.put_u16_le(data.pass.wire_index()?);
    buf.put_u8(u8::from(data.internal_use));
    Ok(())
}

fn write_scatter(buf: &mut BytesMut, data: &BiomeScatterParamData) -> Result<(), ProtocolError> {
    write_array(buf, &data.coordinates, write_coordinate)?;
    validate_ordinal(data.evaluation_order, 5, "coordinate evaluation order")?;
    buf.write_var_int(data.evaluation_order);
    write_optional_ordinal(buf, data.chance_percent_type)?;
    buf.put_u16_le(data.chance_percent.wire_index()?);
    buf.put_i32_le(data.chance_numerator);
    buf.put_i32_le(data.chance_denominator);
    write_optional_ordinal(buf, data.iterations_type)?;
    buf.put_u16_le(data.iterations.wire_index()?);
    Ok(())
}

fn write_coordinate(buf: &mut BytesMut, data: &BiomeCoordinateData) -> Result<(), ProtocolError> {
    write_optional_ordinal(buf, data.min_value_type)?;
    buf.put_u16_le(data.min_value.wire_index()?);
    write_optional_ordinal(buf, data.max_value_type)?;
    buf.put_u16_le(data.max_value.wire_index()?);
    buf.put_u32_le(data.grid_offset);
    buf.put_u32_le(data.grid_step_size);
    validate_ordinal(data.distribution, 6, "random distribution type")?;
    buf.write_var_int(data.distribution);
    Ok(())
}

fn write_mountain_params(
    buf: &mut BytesMut,
    data: &BiomeMountainParamsData,
) -> Result<(), ProtocolError> {
    write_block(buf, data.steep_block);
    buf.put_u8(u8::from(data.north_slopes));
    buf.put_u8(u8::from(data.south_slopes));
    buf.put_u8(u8::from(data.west_slopes));
    buf.put_u8(u8::from(data.east_slopes));
    buf.put_u8(u8::from(data.top_slide_enabled));
    Ok(())
}

fn write_surface_material_adjustment(
    buf: &mut BytesMut,
    data: &BiomeSurfaceMaterialAdjustmentData,
) -> Result<(), ProtocolError> {
    write_array(buf, &data.biome_elements, write_biome_element)
}

fn write_biome_element(buf: &mut BytesMut, data: &BiomeElementData) -> Result<(), ProtocolError> {
    buf.put_f32_le(data.noise_frequency_scale);
    buf.put_f32_le(data.noise_lower_bound);
    buf.put_f32_le(data.noise_upper_bound);
    write_optional_ordinal(buf, data.height_min_type)?;
    buf.put_u16_le(data.height_min.wire_index()?);
    write_optional_ordinal(buf, data.height_max_type)?;
    buf.put_u16_le(data.height_max.wire_index()?);
    write_surface_material(buf, &data.adjusted_materials)
}

fn write_surface_material(
    buf: &mut BytesMut,
    data: &BiomeSurfaceMaterialData,
) -> Result<(), ProtocolError> {
    write_block(buf, data.top_block);
    write_block(buf, data.mid_block);
    write_block(buf, data.sea_floor_block);
    write_block(buf, data.foundation_block);
    write_block(buf, data.sea_block);
    buf.put_i32_le(data.sea_floor_depth);
    Ok(())
}

fn write_mesa_surface(
    buf: &mut BytesMut,
    data: &BiomeMesaSurfaceData,
) -> Result<(), ProtocolError> {
    write_block(buf, data.clay_material);
    write_block(buf, data.hard_clay_material);
    buf.put_u8(u8::from(data.bryce_pillars));
    buf.put_u8(u8::from(data.has_forest));
    Ok(())
}

fn write_capped_surface(
    buf: &mut BytesMut,
    data: &BiomeCappedSurfaceData,
) -> Result<(), ProtocolError> {
    write_array(buf, &data.floor_blocks, |buf, block| {
        write_block(buf, *block);
        Ok(())
    })?;
    write_array(buf, &data.ceiling_blocks, |buf, block| {
        write_block(buf, *block);
        Ok(())
    })?;
    write_optional(buf, data.sea_block.as_ref(), |buf, block| {
        write_block(buf, Some(*block));
        Ok(())
    })?;
    write_optional(buf, data.foundation_block.as_ref(), |buf, block| {
        write_block(buf, Some(*block));
        Ok(())
    })?;
    write_optional(buf, data.beach_block.as_ref(), |buf, block| {
        write_block(buf, Some(*block));
        Ok(())
    })
}

fn write_overworld_rules(
    buf: &mut BytesMut,
    data: &BiomeOverworldGenRulesData,
) -> Result<(), ProtocolError> {
    write_array(buf, &data.hills_transformations, write_weighted_biome)?;
    write_array(buf, &data.mutate_transformations, write_weighted_biome)?;
    write_array(buf, &data.river_transformations, write_weighted_biome)?;
    write_array(buf, &data.shore_transformations, write_weighted_biome)?;
    write_array(
        buf,
        &data.pre_hills_edge_transformations,
        write_conditional_transformation,
    )?;
    write_array(
        buf,
        &data.post_shore_transformations,
        write_conditional_transformation,
    )?;
    write_array(buf, &data.climate_transformations, |buf, weighted| {
        validate_ordinal(weighted.temperature, 4, "biome temperature category")?;
        buf.write_var_int(weighted.temperature);
        buf.put_u32_le(weighted.weight);
        Ok(())
    })
}

fn write_weighted_biome(buf: &mut BytesMut, data: &BiomeWeightedData) -> Result<(), ProtocolError> {
    buf.put_u16_le(data.biome.wire_index()?);
    buf.put_u32_le(data.weight);
    Ok(())
}

fn write_conditional_transformation(
    buf: &mut BytesMut,
    data: &BiomeConditionalTransformationData,
) -> Result<(), ProtocolError> {
    write_array(buf, &data.weighted_biomes, write_weighted_biome)?;
    buf.put_u16_le(data.condition_json.wire_index()?);
    buf.put_u32_le(data.min_passing_neighbors);
    Ok(())
}

fn write_multinoise_rules(
    buf: &mut BytesMut,
    data: &BiomeMultinoiseGenRulesData,
) -> Result<(), ProtocolError> {
    buf.put_f32_le(data.temperature);
    buf.put_f32_le(data.humidity);
    buf.put_f32_le(data.altitude);
    buf.put_f32_le(data.weirdness);
    buf.put_f32_le(data.weight);
    Ok(())
}

fn write_legacy_rules(
    buf: &mut BytesMut,
    data: &BiomeLegacyWorldGenRulesData,
) -> Result<(), ProtocolError> {
    write_array(
        buf,
        &data.legacy_pre_hills,
        write_conditional_transformation,
    )
}

fn write_biome_replacement(
    buf: &mut BytesMut,
    data: &BiomeReplacementData,
) -> Result<(), ProtocolError> {
    buf.put_u16_le(data.biome);
    buf.put_u16_le(data.dimension);
    write_array(buf, &data.target_biomes, |buf, biome| {
        buf.put_u16_le(*biome);
        Ok(())
    })?;
    buf.put_f32_le(data.amount);
    buf.put_f32_le(data.noise_frequency_scale);
    buf.put_u32_le(data.replacement_index);
    Ok(())
}

fn write_surface_builder(
    buf: &mut BytesMut,
    data: &BiomeSurfaceBuilderData,
    version: i32,
) -> Result<(), ProtocolError> {
    write_optional(buf, data.surface_materials.as_ref(), write_surface_material)?;
    buf.put_u8(u8::from(data.has_default_overworld_surface));
    buf.put_u8(u8::from(data.has_swamp_surface));
    buf.put_u8(u8::from(data.has_frozen_ocean_surface));
    buf.put_u8(u8::from(data.has_the_end_surface));
    write_optional(buf, data.mesa_surface.as_ref(), write_mesa_surface)?;
    write_optional(buf, data.capped_surface.as_ref(), write_capped_surface)?;
    write_optional(
        buf,
        data.noise_gradient_surface.as_ref(),
        |buf, gradient| write_noise_gradient(buf, gradient, version),
    )
}

fn write_noise_gradient(
    buf: &mut BytesMut,
    data: &BiomeNoiseGradientSurfaceData,
    version: i32,
) -> Result<(), ProtocolError> {
    write_array(buf, &data.non_replaceable_blocks, |buf, block| {
        buf.put_i32_le(*block);
        Ok(())
    })?;
    write_array(buf, &data.gradient_blocks, |buf, block| {
        if version >= 1001 {
            let noise = block.noise.as_deref().ok_or_else(|| {
                ProtocolError::SerializeError(
                    "v1001 noise block specifier requires a noise name".to_owned(),
                )
            })?;
            buf.write_string(noise);
            buf.put_f32_le(block.threshold);
            buf.put_f32_le(block.range_min);
            buf.put_f32_le(block.range_max);
        }
        buf.put_i32_le(block.block);
        Ok(())
    })?;
    buf.write_string(&data.noise);
    buf.put_i32_le(data.first_octave);
    write_array(buf, &data.amplitudes, |buf, amplitude| {
        buf.put_f32_le(*amplitude);
        Ok(())
    })
}

fn write_block(buf: &mut BytesMut, block: Option<i32>) {
    buf.put_i32_le(block.unwrap_or(-1));
}

fn write_optional_ordinal(buf: &mut BytesMut, value: Option<i32>) -> Result<(), ProtocolError> {
    if let Some(value) = value {
        validate_ordinal(value, 108, "expression operation")?;
    }
    buf.write_var_int(value.unwrap_or(-1));
    Ok(())
}

fn validate_ordinal(value: i32, maximum: i32, field: &str) -> Result<(), ProtocolError> {
    if (0..=maximum).contains(&value) {
        Ok(())
    } else {
        Err(ProtocolError::SerializeError(format!(
            "invalid {field} ordinal {value}"
        )))
    }
}

fn write_optional<T>(
    buf: &mut BytesMut,
    value: Option<&T>,
    writer: impl FnOnce(&mut BytesMut, &T) -> Result<(), ProtocolError>,
) -> Result<(), ProtocolError> {
    buf.put_u8(u8::from(value.is_some()));
    if let Some(value) = value {
        writer(buf, value)?;
    }
    Ok(())
}

fn write_array<T>(
    buf: &mut BytesMut,
    values: &[T],
    mut writer: impl FnMut(&mut BytesMut, &T) -> Result<(), ProtocolError>,
) -> Result<(), ProtocolError> {
    buf.write_unsigned_var_int(values.len() as u32);
    for value in values {
        writer(buf, value)?;
    }
    Ok(())
}

fn read_biomes_v844(buf: &mut Bytes, version: i32) -> Result<BiomeDefinitions, ProtocolError> {
    let definitions = read_array(buf, |buf| {
        Ok(IndexedBiomeDefinition {
            name: BiomeString::Index(read_u16(buf)?),
            definition: read_definition_v844(buf, version)?,
        })
    })?;
    let strings = read_array(buf, |buf| buf.read_string())?;
    let mut biomes = BiomeDefinitions {
        definitions,
        strings,
    };
    resolve_biome_strings(&mut biomes)?;
    Ok(biomes)
}

fn read_definition_v844(
    buf: &mut Bytes,
    version: i32,
) -> Result<BiomeDefinitionData, ProtocolError> {
    let raw_id = read_i16(buf)?;
    Ok(BiomeDefinitionData {
        id: (raw_id != -1).then_some(raw_id),
        temperature: read_f32(buf)?,
        downfall: read_f32(buf)?,
        foliage_snow: read_f32(buf)?,
        depth: read_f32(buf)?,
        scale: read_f32(buf)?,
        map_water_color: read_u32(buf)?,
        rain: read_bool(buf)?,
        tags: read_optional(buf, |buf| {
            read_array(buf, |buf| Ok(BiomeString::Index(read_u16(buf)?)))
        })?,
        chunk_gen_data: read_optional(buf, |buf| read_chunk_gen_data(buf, version))?,
    })
}

fn read_chunk_gen_data(
    buf: &mut Bytes,
    version: i32,
) -> Result<BiomeDefinitionChunkGenData, ProtocolError> {
    let climate = read_optional(buf, read_climate)?;
    let consolidated_features =
        read_optional(buf, |buf| read_array(buf, read_consolidated_feature))?;
    let mountain_params = read_optional(buf, read_mountain_params)?;
    let surface_material_adjustment = read_optional(buf, read_surface_material_adjustment)?;

    if version >= 975 {
        let overworld_gen_rules = read_optional(buf, read_overworld_rules)?;
        let multinoise_gen_rules = read_optional(buf, read_multinoise_rules)?;
        let legacy_world_gen_rules = read_optional(buf, read_legacy_rules)?;
        let biome_replacements = read_optional(buf, |buf| read_array(buf, read_biome_replacement))?;
        let village_type = read_optional(buf, |buf| read_valid_u8_ordinal(buf, 4))?;
        // Match Cloudburst v975 exactly: unlike its writer, its reader expects
        // an outer presence byte for each builder.
        let surface_builder_data = read_optional(buf, |buf| read_surface_builder(buf, version))?;
        let subsurface_builder_data = read_optional(buf, |buf| read_surface_builder(buf, version))?;
        Ok(BiomeDefinitionChunkGenData {
            climate,
            consolidated_features,
            mountain_params,
            surface_material_adjustment,
            overworld_gen_rules,
            multinoise_gen_rules,
            legacy_world_gen_rules,
            biome_replacements,
            village_type,
            surface_builder_data,
            subsurface_builder_data,
            ..Default::default()
        })
    } else {
        let surface_material = read_optional(buf, read_surface_material)?;
        let has_default_overworld_surface = read_bool(buf)?;
        let has_swamp_surface = read_bool(buf)?;
        let has_frozen_ocean_surface = read_bool(buf)?;
        let has_the_end_surface = read_bool(buf)?;
        let mesa_surface = read_optional(buf, read_mesa_surface)?;
        let capped_surface = read_optional(buf, read_capped_surface)?;
        let overworld_gen_rules = read_optional(buf, read_overworld_rules)?;
        let multinoise_gen_rules = read_optional(buf, read_multinoise_rules)?;
        let legacy_world_gen_rules = read_optional(buf, read_legacy_rules)?;
        let biome_replacements = if version >= 859 {
            read_optional(buf, |buf| read_array(buf, read_biome_replacement))?
        } else {
            None
        };
        let village_type = if version >= 924 {
            read_optional(buf, |buf| read_valid_u8_ordinal(buf, 4))?
        } else {
            None
        };
        Ok(BiomeDefinitionChunkGenData {
            climate,
            consolidated_features,
            mountain_params,
            surface_material_adjustment,
            surface_material,
            has_default_overworld_surface,
            has_swamp_surface,
            has_frozen_ocean_surface,
            has_the_end_surface,
            mesa_surface,
            capped_surface,
            overworld_gen_rules,
            multinoise_gen_rules,
            legacy_world_gen_rules,
            biome_replacements,
            village_type,
            ..Default::default()
        })
    }
}

fn read_climate(buf: &mut Bytes) -> Result<BiomeClimateData, ProtocolError> {
    Ok(BiomeClimateData {
        temperature: read_f32(buf)?,
        downfall: read_f32(buf)?,
        snow_accumulation_min: read_f32(buf)?,
        snow_accumulation_max: read_f32(buf)?,
    })
}

fn read_consolidated_feature(
    buf: &mut Bytes,
) -> Result<BiomeConsolidatedFeatureData, ProtocolError> {
    Ok(BiomeConsolidatedFeatureData {
        scatter: read_scatter(buf)?,
        feature: BiomeString::Index(read_u16(buf)?),
        identifier: BiomeString::Index(read_u16(buf)?),
        pass: BiomeString::Index(read_u16(buf)?),
        internal_use: read_bool(buf)?,
    })
}

fn read_scatter(buf: &mut Bytes) -> Result<BiomeScatterParamData, ProtocolError> {
    Ok(BiomeScatterParamData {
        coordinates: read_array(buf, read_coordinate)?,
        evaluation_order: read_valid_ordinal(buf, 5)?,
        chance_percent_type: read_optional_ordinal(buf)?,
        chance_percent: BiomeString::Index(read_u16(buf)?),
        chance_numerator: read_i32(buf)?,
        chance_denominator: read_i32(buf)?,
        iterations_type: read_optional_ordinal(buf)?,
        iterations: BiomeString::Index(read_u16(buf)?),
    })
}

fn read_coordinate(buf: &mut Bytes) -> Result<BiomeCoordinateData, ProtocolError> {
    Ok(BiomeCoordinateData {
        min_value_type: read_optional_ordinal(buf)?,
        min_value: BiomeString::Index(read_u16(buf)?),
        max_value_type: read_optional_ordinal(buf)?,
        max_value: BiomeString::Index(read_u16(buf)?),
        grid_offset: read_u32(buf)?,
        grid_step_size: read_u32(buf)?,
        distribution: read_valid_ordinal(buf, 6)?,
    })
}

fn read_mountain_params(buf: &mut Bytes) -> Result<BiomeMountainParamsData, ProtocolError> {
    Ok(BiomeMountainParamsData {
        steep_block: read_block(buf)?,
        north_slopes: read_bool(buf)?,
        south_slopes: read_bool(buf)?,
        west_slopes: read_bool(buf)?,
        east_slopes: read_bool(buf)?,
        top_slide_enabled: read_bool(buf)?,
    })
}

fn read_surface_material_adjustment(
    buf: &mut Bytes,
) -> Result<BiomeSurfaceMaterialAdjustmentData, ProtocolError> {
    Ok(BiomeSurfaceMaterialAdjustmentData {
        biome_elements: read_array(buf, read_biome_element)?,
    })
}

fn read_biome_element(buf: &mut Bytes) -> Result<BiomeElementData, ProtocolError> {
    Ok(BiomeElementData {
        noise_frequency_scale: read_f32(buf)?,
        noise_lower_bound: read_f32(buf)?,
        noise_upper_bound: read_f32(buf)?,
        height_min_type: read_optional_ordinal(buf)?,
        height_min: BiomeString::Index(read_u16(buf)?),
        height_max_type: read_optional_ordinal(buf)?,
        height_max: BiomeString::Index(read_u16(buf)?),
        adjusted_materials: read_surface_material(buf)?,
    })
}

fn read_surface_material(buf: &mut Bytes) -> Result<BiomeSurfaceMaterialData, ProtocolError> {
    Ok(BiomeSurfaceMaterialData {
        top_block: read_block(buf)?,
        mid_block: read_block(buf)?,
        sea_floor_block: read_block(buf)?,
        foundation_block: read_block(buf)?,
        sea_block: read_block(buf)?,
        sea_floor_depth: read_i32(buf)?,
    })
}

fn read_mesa_surface(buf: &mut Bytes) -> Result<BiomeMesaSurfaceData, ProtocolError> {
    Ok(BiomeMesaSurfaceData {
        clay_material: read_block(buf)?,
        hard_clay_material: read_block(buf)?,
        bryce_pillars: read_bool(buf)?,
        has_forest: read_bool(buf)?,
    })
}

fn read_capped_surface(buf: &mut Bytes) -> Result<BiomeCappedSurfaceData, ProtocolError> {
    Ok(BiomeCappedSurfaceData {
        floor_blocks: read_array(buf, read_block)?,
        ceiling_blocks: read_array(buf, read_block)?,
        sea_block: read_optional(buf, |buf| {
            read_block(buf)?.ok_or_else(|| {
                ProtocolError::DeserializeError("present capped sea block was null".to_owned())
            })
        })?,
        foundation_block: read_optional(buf, |buf| {
            read_block(buf)?.ok_or_else(|| {
                ProtocolError::DeserializeError(
                    "present capped foundation block was null".to_owned(),
                )
            })
        })?,
        beach_block: read_optional(buf, |buf| {
            read_block(buf)?.ok_or_else(|| {
                ProtocolError::DeserializeError("present capped beach block was null".to_owned())
            })
        })?,
    })
}

fn read_overworld_rules(buf: &mut Bytes) -> Result<BiomeOverworldGenRulesData, ProtocolError> {
    Ok(BiomeOverworldGenRulesData {
        hills_transformations: read_array(buf, read_weighted_biome)?,
        mutate_transformations: read_array(buf, read_weighted_biome)?,
        river_transformations: read_array(buf, read_weighted_biome)?,
        shore_transformations: read_array(buf, read_weighted_biome)?,
        pre_hills_edge_transformations: read_array(buf, read_conditional_transformation)?,
        post_shore_transformations: read_array(buf, read_conditional_transformation)?,
        climate_transformations: read_array(buf, |buf| {
            Ok(BiomeWeightedTemperatureData {
                temperature: read_valid_ordinal(buf, 4)?,
                weight: read_u32(buf)?,
            })
        })?,
    })
}

fn read_weighted_biome(buf: &mut Bytes) -> Result<BiomeWeightedData, ProtocolError> {
    Ok(BiomeWeightedData {
        biome: BiomeString::Index(read_u16(buf)?),
        weight: read_u32(buf)?,
    })
}

fn read_conditional_transformation(
    buf: &mut Bytes,
) -> Result<BiomeConditionalTransformationData, ProtocolError> {
    Ok(BiomeConditionalTransformationData {
        weighted_biomes: read_array(buf, read_weighted_biome)?,
        condition_json: BiomeString::Index(read_u16(buf)?),
        min_passing_neighbors: read_u32(buf)?,
    })
}

fn read_multinoise_rules(buf: &mut Bytes) -> Result<BiomeMultinoiseGenRulesData, ProtocolError> {
    Ok(BiomeMultinoiseGenRulesData {
        temperature: read_f32(buf)?,
        humidity: read_f32(buf)?,
        altitude: read_f32(buf)?,
        weirdness: read_f32(buf)?,
        weight: read_f32(buf)?,
    })
}

fn read_legacy_rules(buf: &mut Bytes) -> Result<BiomeLegacyWorldGenRulesData, ProtocolError> {
    Ok(BiomeLegacyWorldGenRulesData {
        legacy_pre_hills: read_array(buf, read_conditional_transformation)?,
    })
}

fn read_biome_replacement(buf: &mut Bytes) -> Result<BiomeReplacementData, ProtocolError> {
    Ok(BiomeReplacementData {
        biome: read_u16(buf)?,
        dimension: read_u16(buf)?,
        target_biomes: read_array(buf, read_u16)?,
        amount: read_f32(buf)?,
        noise_frequency_scale: read_f32(buf)?,
        replacement_index: read_u32(buf)?,
    })
}

fn read_surface_builder(
    buf: &mut Bytes,
    version: i32,
) -> Result<BiomeSurfaceBuilderData, ProtocolError> {
    Ok(BiomeSurfaceBuilderData {
        surface_materials: read_optional(buf, read_surface_material)?,
        has_default_overworld_surface: read_bool(buf)?,
        has_swamp_surface: read_bool(buf)?,
        has_frozen_ocean_surface: read_bool(buf)?,
        has_the_end_surface: read_bool(buf)?,
        mesa_surface: read_optional(buf, read_mesa_surface)?,
        capped_surface: read_optional(buf, read_capped_surface)?,
        noise_gradient_surface: read_optional(buf, |buf| read_noise_gradient(buf, version))?,
    })
}

fn read_noise_gradient(
    buf: &mut Bytes,
    version: i32,
) -> Result<BiomeNoiseGradientSurfaceData, ProtocolError> {
    Ok(BiomeNoiseGradientSurfaceData {
        non_replaceable_blocks: read_array(buf, read_i32)?,
        gradient_blocks: read_array(buf, |buf| {
            let (noise, threshold, range_min, range_max) = if version >= 1001 {
                (
                    Some(buf.read_string()?),
                    read_f32(buf)?,
                    read_f32(buf)?,
                    read_f32(buf)?,
                )
            } else {
                (None, 0.0, 0.0, 0.0)
            };
            Ok(NoiseBlockSpecifier {
                noise,
                threshold,
                range_min,
                range_max,
                block: read_i32(buf)?,
            })
        })?,
        noise: buf.read_string()?,
        first_octave: read_i32(buf)?,
        amplitudes: read_array(buf, read_f32)?,
    })
}

fn read_optional<T>(
    buf: &mut Bytes,
    reader: impl FnOnce(&mut Bytes) -> Result<T, ProtocolError>,
) -> Result<Option<T>, ProtocolError> {
    if read_bool(buf)? {
        Ok(Some(reader(buf)?))
    } else {
        Ok(None)
    }
}

fn read_array<T>(
    buf: &mut Bytes,
    mut reader: impl FnMut(&mut Bytes) -> Result<T, ProtocolError>,
) -> Result<Vec<T>, ProtocolError> {
    let count = buf.read_unsigned_var_int()? as usize;
    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        values.push(reader(buf)?);
    }
    Ok(values)
}

fn read_optional_ordinal(buf: &mut Bytes) -> Result<Option<i32>, ProtocolError> {
    let value = buf.read_var_int()?;
    if value == -1 {
        Ok(None)
    } else if (0..=108).contains(&value) {
        Ok(Some(value))
    } else {
        Err(ProtocolError::InvalidEnumValue(value))
    }
}

fn read_valid_ordinal(buf: &mut Bytes, maximum: i32) -> Result<i32, ProtocolError> {
    let value = buf.read_var_int()?;
    if (0..=maximum).contains(&value) {
        Ok(value)
    } else {
        Err(ProtocolError::InvalidEnumValue(value))
    }
}

fn read_valid_u8_ordinal(buf: &mut Bytes, maximum: u8) -> Result<u8, ProtocolError> {
    let value = read_u8(buf)?;
    if value <= maximum {
        Ok(value)
    } else {
        Err(ProtocolError::InvalidEnumValue(value as i32))
    }
}

fn read_block(buf: &mut Bytes) -> Result<Option<i32>, ProtocolError> {
    let runtime_id = read_i32(buf)?;
    Ok((runtime_id != -1).then_some(runtime_id))
}

fn read_bool(buf: &mut Bytes) -> Result<bool, ProtocolError> {
    Ok(read_u8(buf)? != 0)
}

fn read_u8(buf: &mut Bytes) -> Result<u8, ProtocolError> {
    if !buf.has_remaining() {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_u8())
}

fn read_i16(buf: &mut Bytes) -> Result<i16, ProtocolError> {
    if buf.remaining() < 2 {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_i16_le())
}

fn read_u16(buf: &mut Bytes) -> Result<u16, ProtocolError> {
    if buf.remaining() < 2 {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_u16_le())
}

fn read_i32(buf: &mut Bytes) -> Result<i32, ProtocolError> {
    if buf.remaining() < 4 {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_i32_le())
}

fn read_u32(buf: &mut Bytes) -> Result<u32, ProtocolError> {
    if buf.remaining() < 4 {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_u32_le())
}

fn read_f32(buf: &mut Bytes) -> Result<f32, ProtocolError> {
    if buf.remaining() < 4 {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_f32_le())
}

/// Read a raw NBT compound tag from the buffer
fn read_nbt_compound(buf: &mut Bytes) -> Result<Vec<u8>, ProtocolError> {
    if buf.remaining() < 1 {
        return Ok(Vec::new());
    }

    // Read tag type
    let tag_type = buf.get_u8();

    if tag_type != 10 {
        return Ok(vec![tag_type]);
    }

    // Read name length
    if buf.remaining() < 2 {
        return Err(ProtocolError::DeserializeError(
            "Not enough data for NBT name length".into(),
        ));
    }
    let name_len = buf.get_u16_le() as usize;

    // Skip name
    if buf.remaining() < name_len {
        return Err(ProtocolError::DeserializeError(
            "Not enough data for NBT name".into(),
        ));
    }
    buf.advance(name_len);

    // Read compound contents
    skip_compound_contents(buf)?;

    // Reconstruct minimal empty compound since we skipped content
    let mut result = Vec::with_capacity(4);
    result.push(10);
    result.extend_from_slice(&(name_len as u16).to_le_bytes());
    result.push(0);

    Ok(result)
}

fn skip_compound_contents(buf: &mut Bytes) -> Result<(), ProtocolError> {
    loop {
        if buf.remaining() < 1 {
            return Err(ProtocolError::DeserializeError(
                "Unexpected end of NBT data".into(),
            ));
        }

        let tag_type = buf.get_u8();

        if tag_type == 0 {
            break;
        }

        // Skip name
        if buf.remaining() < 2 {
            return Err(ProtocolError::DeserializeError(
                "Not enough data for NBT tag name length".into(),
            ));
        }
        let name_len = buf.get_u16_le() as usize;
        if buf.remaining() < name_len {
            return Err(ProtocolError::DeserializeError(
                "Not enough data for NBT tag name content".into(),
            ));
        }
        buf.advance(name_len);

        skip_tag_value(buf, tag_type)?;
    }

    Ok(())
}

fn skip_tag_value(buf: &mut Bytes, tag_type: u8) -> Result<(), ProtocolError> {
    match tag_type {
        0 => {}
        1 => {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(1);
        }
        2 => {
            if buf.remaining() < 2 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(2);
        }
        3 => {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(4);
        }
        4 => {
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(8);
        }
        5 => {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(4);
        }
        6 => {
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(8);
        }
        7 => {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let len = buf.get_i32_le() as usize;
            if buf.remaining() < len {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(len);
        }
        8 => {
            if buf.remaining() < 2 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let len = buf.get_u16_le() as usize;
            if buf.remaining() < len {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(len);
        }
        9 => {
            if buf.remaining() < 5 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let list_type = buf.get_u8();
            let count = buf.get_i32_le() as usize;
            for _ in 0..count {
                skip_tag_value(buf, list_type)?;
            }
        }
        10 => {
            skip_compound_contents(buf)?;
        }
        11 => {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let len = buf.get_i32_le() as usize;
            if buf.remaining() < len * 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(len * 4);
        }
        12 => {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let len = buf.get_i32_le() as usize;
            if buf.remaining() < len * 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.advance(len * 8);
        }
        _ => {
            return Err(ProtocolError::DeserializeError(format!(
                "Unknown NBT tag type: {tag_type}"
            )));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_empty_pre_v800() {
        let packet = BiomeDefinitionListPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 313).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BiomeDefinitionListPacket::deserialize(&mut read_buf, 313).unwrap();

        assert!(!decoded.definitions.is_empty());
        assert!(decoded.biomes_data.is_empty());
    }

    #[test]
    fn test_roundtrip_with_definitions() {
        let nbt_data = vec![10, 0, 0, 0]; // Empty compound

        let packet = BiomeDefinitionListPacket::with_definitions(nbt_data);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 313).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BiomeDefinitionListPacket::deserialize(&mut read_buf, 313).unwrap();

        assert!(!decoded.definitions.is_empty());
    }

    #[test]
    fn test_roundtrip_v800_empty() {
        let packet = BiomeDefinitionListPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 800).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BiomeDefinitionListPacket::deserialize(&mut read_buf, 800).unwrap();

        assert!(decoded.definitions.is_empty());
        // biomes_data will have the 2 zero bytes for empty arrays
        assert!(!decoded.biomes_data.is_empty());
    }

    #[test]
    fn test_roundtrip_v800_with_data() {
        // Simulate some binary data for v800+
        let biomes_data = vec![0, 0]; // Two empty arrays

        let packet = BiomeDefinitionListPacket::with_biomes_data(biomes_data);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 800).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = BiomeDefinitionListPacket::deserialize(&mut read_buf, 800).unwrap();

        assert!(decoded.definitions.is_empty());
        assert_eq!(decoded.biomes_data, vec![0, 0]);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(BiomeDefinitionListPacket::PACKET_ID, 122);
        assert_eq!(BiomeDefinitionListPacket::packet_id(), 122);
        assert_eq!(
            BiomeDefinitionListPacket::default().packet_type(),
            BedrockPacketType::BiomeDefinitionList
        );
    }

    #[test]
    fn test_v924_non_null_chunk_generation_roundtrip() {
        let chunk_gen_data = BiomeDefinitionChunkGenData {
            climate: Some(BiomeClimateData {
                temperature: 0.25,
                downfall: 0.5,
                snow_accumulation_min: 0.75,
                snow_accumulation_max: 1.0,
            }),
            consolidated_features: Some(vec![]),
            mountain_params: Some(BiomeMountainParamsData {
                steep_block: Some(123),
                north_slopes: true,
                south_slopes: false,
                west_slopes: true,
                east_slopes: false,
                top_slide_enabled: true,
            }),
            surface_material_adjustment: Some(BiomeSurfaceMaterialAdjustmentData::default()),
            surface_material: Some(BiomeSurfaceMaterialData {
                top_block: Some(1),
                mid_block: Some(2),
                sea_floor_block: Some(3),
                foundation_block: Some(4),
                sea_block: None,
                sea_floor_depth: 5,
            }),
            has_default_overworld_surface: true,
            has_swamp_surface: true,
            has_frozen_ocean_surface: false,
            has_the_end_surface: false,
            mesa_surface: Some(BiomeMesaSurfaceData {
                clay_material: Some(6),
                hard_clay_material: Some(7),
                bryce_pillars: true,
                has_forest: false,
            }),
            capped_surface: Some(BiomeCappedSurfaceData {
                floor_blocks: vec![Some(8), None],
                ceiling_blocks: vec![Some(9)],
                sea_block: Some(10),
                foundation_block: None,
                beach_block: Some(11),
            }),
            overworld_gen_rules: Some(BiomeOverworldGenRulesData::default()),
            multinoise_gen_rules: Some(BiomeMultinoiseGenRulesData {
                temperature: 1.0,
                humidity: 2.0,
                altitude: 3.0,
                weirdness: 4.0,
                weight: 5.0,
            }),
            legacy_world_gen_rules: Some(BiomeLegacyWorldGenRulesData::default()),
            biome_replacements: Some(vec![BiomeReplacementData {
                biome: 1,
                dimension: 2,
                target_biomes: vec![3, 4],
                amount: 0.5,
                noise_frequency_scale: 0.25,
                replacement_index: 6,
            }]),
            village_type: Some(3),
            ..Default::default()
        };
        let biomes = BiomeDefinitions {
            definitions: vec![IndexedBiomeDefinition {
                name: "minecraft:test".into(),
                definition: BiomeDefinitionData {
                    temperature: 0.8,
                    downfall: 0.4,
                    foliage_snow: 0.1,
                    depth: 0.2,
                    scale: 0.3,
                    map_water_color: 0xaabb_ccdd,
                    rain: true,
                    tags: Some(vec!["overworld".into()]),
                    chunk_gen_data: Some(chunk_gen_data),
                    ..Default::default()
                },
            }],
            strings: vec![],
        };
        let packet = BiomeDefinitionListPacket::with_biomes(biomes.clone());

        let mut encoded = BytesMut::new();
        packet.serialize(&mut encoded, 924).unwrap();
        let decoded = BiomeDefinitionListPacket::deserialize(&mut encoded.freeze(), 924).unwrap();
        assert_eq!(decoded.biomes, Some(biomes));
    }

    #[test]
    fn test_v975_writes_builder_bodies_without_outer_presence() {
        let data = BiomeDefinitionChunkGenData {
            surface_builder_data: Some(BiomeSurfaceBuilderData::default()),
            subsurface_builder_data: Some(BiomeSurfaceBuilderData::default()),
            ..Default::default()
        };
        let mut encoded = BytesMut::new();
        write_chunk_gen_data(&mut encoded, &data, 975).unwrap();

        // Nine optional fields precede two eight-byte default builder bodies.
        assert_eq!(encoded.as_ref(), &[0; 25]);
    }

    #[test]
    fn test_source_strings_are_deduplicated_in_first_use_order() {
        let mut biomes = BiomeDefinitions {
            definitions: vec![IndexedBiomeDefinition {
                name: "minecraft:test".into(),
                definition: BiomeDefinitionData {
                    tags: Some(vec![
                        "minecraft:test".into(),
                        "overworld".into(),
                        "overworld".into(),
                    ]),
                    ..Default::default()
                },
            }],
            strings: vec![],
        };

        normalize_biome_strings(&mut biomes).unwrap();
        assert_eq!(biomes.strings, ["minecraft:test", "overworld"]);
        assert_eq!(biomes.definitions[0].name, BiomeString::Index(0));
        assert_eq!(
            biomes.definitions[0].definition.tags,
            Some(vec![
                BiomeString::Index(0),
                BiomeString::Index(1),
                BiomeString::Index(1),
            ])
        );
    }

    #[test]
    fn test_v1001_noise_gradient_adds_specifier_fields() {
        let gradient = BiomeNoiseGradientSurfaceData {
            non_replaceable_blocks: vec![1],
            gradient_blocks: vec![NoiseBlockSpecifier {
                noise: Some("ridge".to_owned()),
                threshold: 0.25,
                range_min: -1.0,
                range_max: 1.0,
                block: 42,
            }],
            noise: "surface".to_owned(),
            first_octave: -3,
            amplitudes: vec![1.0, 0.5],
        };

        let mut v975 = BytesMut::new();
        write_noise_gradient(&mut v975, &gradient, 975).unwrap();
        let mut v1001 = BytesMut::new();
        write_noise_gradient(&mut v1001, &gradient, 1001).unwrap();
        assert_eq!(v1001.len(), v975.len() + 18);

        let decoded = read_noise_gradient(&mut v1001.freeze(), 1001).unwrap();
        assert_eq!(decoded, gradient);
    }
}
