//! Level chunk translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaLevelChunkWithLightTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaLevelChunkWithLightTranslator.java
//!
//! Translates Java Edition chunk data to Bedrock Edition format.
//! This is one of the most complex translators, handling:
//! - Block palette conversion (Java state ID → Bedrock runtime ID)
//! - Coordinate order conversion (YZX → XZY)
//! - Waterlogged block layer
//! - Biome data conversion
//! - Block entity translation

use bytes::BytesMut;
use std::collections::HashSet;

use crate::level::bedrock_dimension::BedrockDimension;
use crate::level::chunk::bitarray::BitArrayVersion;
use crate::level::chunk::{BlockStorage, GeyserChunkSection, BLOCK_STORAGE_SIZE};
use crate::registry::BlockMappings;
use crate::translator::level::block::entity::{
    from_java_block_entity_type, get_block_entity_translator, BlockEntityNbtBuilder,
};
use crate::translator::level::BiomeTranslator;
use crate::util::chunk::{index_yzx_to_xzy, EMPTY_BIOME_DATA};

use geyserite_protocol_java::data::chunk::palettes::{
    GlobalPalette, ListPalette, MapPalette, SingletonPalette,
};
use geyserite_protocol_java::data::chunk::BitStorage;
use geyserite_protocol_java::data::chunk::{DataPalette, Palette};
use geyserite_protocol_java::data::level::BlockEntityInfo;
use geyserite_protocol_java::data::PaletteType;

/// Java Level Chunk With Light Translator
///
/// Converts Java chunk data packets to Bedrock format.
/// The translation involves:
/// 1. Parsing Java chunk sections from network data
/// 2. Converting block palettes to Bedrock runtime IDs
/// 3. Converting coordinate ordering (YZX → XZY)
/// 4. Handling waterlogged blocks as a second layer
/// 5. Converting biome data
/// 6. Encoding as Bedrock LevelChunkPacket
pub struct JavaLevelChunkWithLightTranslator;

impl JavaLevelChunkWithLightTranslator {
    /// Translate a Java chunk to Bedrock format
    ///
    /// # Arguments
    /// * `chunk_x` - Chunk X coordinate
    /// * `chunk_z` - Chunk Z coordinate
    /// * `chunk_data` - Raw Java chunk data bytes
    /// * `chunk_height` - Number of chunk sections (from world)
    /// * `chunk_min_y` - Minimum Y section index
    /// * `block_mappings` - Block state ID mappings
    /// * `dimension` - Bedrock dimension info
    /// * `waterlogged_blocks` - Set of waterlogged block state IDs
    /// * `biome_lookup` - Function to convert Java biome registry ID to Bedrock biome ID
    /// * `block_entities` - Block entities in this chunk
    /// * `java_chunks` - Reference to parsed chunk sections for block state lookups
    ///
    /// # Returns
    /// Tuple of (section_count, encoded_chunk_data)
    pub fn translate_chunk<F>(
        chunk_x: i32,
        chunk_z: i32,
        chunk_data: &[u8],
        chunk_height: usize,
        chunk_min_y: i32,
        block_mappings: &BlockMappings,
        dimension: &BedrockDimension,
        waterlogged_blocks: &HashSet<i32>,
        biome_lookup: F,
        block_entities: &[BlockEntityInfo],
    ) -> Option<(u32, Vec<u8>)>
    where
        F: Fn(i32) -> i32,
    {
        // Calculate dimension differences
        let y_offset = chunk_min_y >> 4;
        let section_count_diff = y_offset - (dimension.min_y >> 4);
        let max_bedrock_section_y = (dimension.height >> 4) - 1;

        tracing::debug!(
            "[CHUNK DEBUG] Chunk ({}, {}): chunk_height={}, chunk_min_y={}, y_offset={}, section_count_diff={}, max_bedrock_section_y={}",
            chunk_x, chunk_z, chunk_height, chunk_min_y, y_offset, section_count_diff, max_bedrock_section_y
        );

        // Create array for Bedrock sections
        let total_sections = chunk_height + section_count_diff as usize;
        let mut sections: Vec<Option<GeyserChunkSection>> =
            (0..total_sections).map(|_| None).collect();

        // Biome data for each section
        let mut biome_data: Vec<Option<DataPalette>> = vec![None; chunk_height];

        // Store Java block palettes for block entity lookups
        let mut block_palettes: Vec<Option<DataPalette>> = vec![None; chunk_height];

        // Parse Java chunk data
        let mut cursor = std::io::Cursor::new(chunk_data);
        let total_data_len = chunk_data.len();

        for section_y in 0..chunk_height {
            let pos_before = cursor.position();
            // Read section data
            let java_section = match Self::read_java_section(&mut cursor) {
                Some(s) => s,
                None => {
                    tracing::warn!(
                        "Failed to read chunk section {} at ({}, {}), cursor_pos={}/{}",
                        section_y,
                        chunk_x,
                        chunk_z,
                        pos_before,
                        total_data_len
                    );
                    continue;
                }
            };

            let (block_data, biome) = java_section;
            biome_data[section_y] = Some(biome);

            let bedrock_section_y = section_y as i32 + section_count_diff;
            let sub_chunk_index = (section_y as i32 + y_offset) as u8;

            // Skip sections outside Bedrock's bounds
            if bedrock_section_y < 0 || bedrock_section_y > max_bedrock_section_y {
                // Still store the block palette for block entity lookups
                tracing::trace!(
                    "[CHUNK DEBUG] Section {} at ({}, {}) skipped: out of bounds (bedrock_y={}, max={})",
                    section_y, chunk_x, chunk_z, bedrock_section_y, max_bedrock_section_y
                );
                block_palettes[section_y] = Some(block_data);
                continue;
            }

            // Handle empty sections
            if block_data.is_empty() {
                continue;
            }

            tracing::debug!(
                "[CHUNK DEBUG] Section {} at ({}, {}) NON-EMPTY: has_storage={}, is_singleton={}, bedrock_y={}",
                section_y, chunk_x, chunk_z, block_data.storage().is_some(),
                block_data.palette().is_singleton(), bedrock_section_y
            );

            // Convert the section
            let bedrock_section = Self::convert_section(
                &block_data,
                sub_chunk_index,
                block_mappings,
                waterlogged_blocks,
            );

            // Store the block palette for block entity lookups
            block_palettes[section_y] = Some(block_data);

            sections[bedrock_section_y as usize] = Some(bedrock_section);
        }

        // Find highest non-empty section
        let mut section_count = sections.len();
        while section_count > 0 && sections[section_count - 1].is_none() {
            section_count -= 1;
        }

        let non_empty_count = sections.iter().filter(|s| s.is_some()).count();
        tracing::debug!(
            "[CHUNK] Chunk ({}, {}) final: total_sections={}, section_count={}, non_empty={}",
            chunk_x,
            chunk_z,
            sections.len(),
            section_count,
            non_empty_count
        );

        // Calculate biome count based on dimension height
        let biome_count = (dimension.height >> 4) as usize;

        // Encode chunk data
        let mut output = BytesMut::new();

        // Write sections
        for i in 0..section_count {
            if let Some(ref section) = sections[i] {
                section.write_to_network(&mut output);
            } else {
                // Write empty section
                let sub_chunk_index = (i as i32 + (dimension.min_y >> 4)) as u8;
                let empty_section = GeyserChunkSection::with_storage(vec![], sub_chunk_index);
                empty_section.write_to_network(&mut output);
            }
        }

        // Write biome data
        let dimension_offset = dimension.min_y >> 4;
        for i in 0..biome_count {
            let biome_y_offset = dimension_offset + i as i32;

            if biome_y_offset < y_offset {
                // Below Java world height - write empty biome
                output.extend_from_slice(&EMPTY_BIOME_DATA);
                continue;
            }

            let biome_index = (biome_y_offset - y_offset) as usize;
            if biome_index >= chunk_height {
                // Above Java world height - write continuation marker
                output.extend_from_slice(&[(127 << 1) | 1]);
                continue;
            }

            // Convert biome data using the provided biome lookup
            if let Some(ref java_biome) = biome_data[biome_index] {
                let bedrock_biome = BiomeTranslator::to_bedrock_biome(java_biome, &biome_lookup);
                bedrock_biome.write_to_network(&mut output);
            } else {
                output.extend_from_slice(&EMPTY_BIOME_DATA);
            }
        }

        // Border blocks (education edition only)
        output.extend_from_slice(&[0]);

        // Encode block entities
        let chunk_block_x = chunk_x << 4;
        let chunk_block_z = chunk_z << 4;

        for block_entity in block_entities {
            // Get the block entity type
            let Some(java_type) = block_entity.block_entity_type else {
                // ViaVersion may send -1 if it cannot find the block entity type
                continue;
            };

            // Convert Java type to our core type
            let Some(core_type) = from_java_block_entity_type(java_type) else {
                tracing::trace!("Unknown block entity type: {:?}", java_type);
                continue;
            };

            // Calculate absolute coordinates
            let x = block_entity.x as i32 + chunk_block_x;
            let y = block_entity.y as i32;
            let z = block_entity.z as i32 + chunk_block_z;

            // Get the block state at this position for context
            // Block entities need this for things like sign facing direction, chest type, etc.
            let section_y = (y >> 4) - y_offset;
            let block_state = if section_y >= 0 && (section_y as usize) < chunk_height {
                if let Some(ref palette) = block_palettes[section_y as usize] {
                    // Calculate position within section (0-15 for each coordinate)
                    let local_x = (block_entity.x as usize) & 0xF;
                    let local_y = (y as usize) & 0xF;
                    let local_z = (block_entity.z as usize) & 0xF;
                    palette.get(local_x, local_y, local_z)
                } else {
                    0i32
                }
            } else {
                0i32
            };

            // Create the builder with base fields
            let mut builder = BlockEntityNbtBuilder::new(core_type, x, y, z);

            // Get the translator for this type and translate
            let translator = get_block_entity_translator(core_type);
            translator.translate_tag(block_entity.nbt.as_ref(), block_state, &mut builder);

            // Serialize to Bedrock NBT format
            match builder.to_bytes() {
                Ok(bytes) => {
                    output.extend_from_slice(&bytes);
                }
                Err(e) => {
                    tracing::warn!(
                        "Failed to serialize block entity NBT at ({}, {}, {}): {}",
                        x,
                        y,
                        z,
                        e
                    );
                }
            }
        }

        Some((section_count as u32, output.to_vec()))
    }

    /// Read a single Java chunk section from data
    fn read_java_section(
        cursor: &mut std::io::Cursor<&[u8]>,
    ) -> Option<(DataPalette, DataPalette)> {
        use std::io::Read;

        let pos_before = cursor.position();

        // Read block count (2 bytes)
        let mut block_count_buf = [0u8; 2];
        cursor.read_exact(&mut block_count_buf).ok()?;
        let block_count = i16::from_be_bytes(block_count_buf);

        tracing::trace!(
            "[SECTION READ] pos={}, block_count={}",
            pos_before,
            block_count
        );

        // Read block palette
        let block_palette = Self::read_data_palette(cursor, PaletteType::BlockState, "block")?;

        // Read biome palette
        let biome_palette = Self::read_data_palette(cursor, PaletteType::Biome, "biome")?;

        Some((block_palette, biome_palette))
    }

    /// Read a data palette from the stream
    ///
    /// Matches MCProtocolLib's MinecraftTypes.readDataPalette() exactly:
    /// 1. Read bitsPerEntry byte
    /// 2. Read palette (singleton reads value, list/map reads entries, global reads nothing)
    /// 3. If not singleton: read fixed-size long array (size calculated, NO VarInt prefix)
    fn read_data_palette(
        cursor: &mut std::io::Cursor<&[u8]>,
        palette_type: PaletteType,
        label: &str,
    ) -> Option<DataPalette> {
        use std::io::Read;

        // Read bits per entry (unsigned byte)
        let mut bits_buf = [0u8; 1];
        cursor.read_exact(&mut bits_buf).ok()?;
        let bits_per_entry = bits_buf[0] as usize;

        let storage_size = palette_type.max_entries();
        let min_bits = palette_type.min_bits_per_entry() as usize;
        let max_bits = palette_type.max_bits_per_entry() as usize;

        // Singleton palette (bits_per_entry == 0)
        if bits_per_entry == 0 {
            let value = Self::read_varint(cursor)?;
            tracing::trace!("[PALETTE READ] {}: SINGLETON value={}", label, value);
            let palette = Palette::Singleton(SingletonPalette::new(value));
            return Some(DataPalette::new(palette, None, palette_type, storage_size));
        }

        // Determine palette type based on bits_per_entry thresholds
        // Matches Java: readPalette(buf, paletteType, bitsPerEntry)
        let palette = if bits_per_entry <= min_bits {
            // ListPalette - read VarInt count + VarInt entries
            let palette_size = Self::read_varint(cursor)? as usize;
            let mut entries = Vec::with_capacity(palette_size);
            for _ in 0..palette_size {
                entries.push(Self::read_varint(cursor)?);
            }
            tracing::trace!(
                "[PALETTE READ] {}: LIST bits={} palette_size={}",
                label,
                bits_per_entry,
                palette_size
            );
            Palette::List(ListPalette::with_states(bits_per_entry as u8, entries))
        } else if bits_per_entry <= max_bits {
            // MapPalette - read VarInt count + VarInt entries
            let palette_size = Self::read_varint(cursor)? as usize;
            let mut entries = Vec::with_capacity(palette_size);
            for _ in 0..palette_size {
                entries.push(Self::read_varint(cursor)?);
            }
            tracing::trace!(
                "[PALETTE READ] {}: MAP bits={} palette_size={}",
                label,
                bits_per_entry,
                palette_size
            );
            Palette::Map(MapPalette::with_states(bits_per_entry as u8, entries))
        } else {
            // GlobalPalette - no palette entries to read
            tracing::trace!("[PALETTE READ] {}: GLOBAL bits={}", label, bits_per_entry);
            Palette::Global(GlobalPalette::new())
        };

        // Read data array - fixed size calculated from bitsPerEntry and storageSize
        // NO VarInt length prefix! Matches MCProtocolLib's readFixedSizeLongArray.
        let values_per_long = 64 / bits_per_entry;
        let data_length = (storage_size + values_per_long - 1) / values_per_long;

        tracing::trace!(
            "[PALETTE READ] {}: reading {} longs ({}*{} bits)",
            label,
            data_length,
            storage_size,
            bits_per_entry
        );

        let mut data = vec![0i64; data_length];
        for i in 0..data_length {
            let mut long_buf = [0u8; 8];
            cursor.read_exact(&mut long_buf).ok()?;
            data[i] = i64::from_be_bytes(long_buf);
        }

        let storage = BitStorage::try_with_data(bits_per_entry as u8, storage_size, Some(data))?;
        Some(DataPalette::new(
            palette,
            Some(storage),
            palette_type,
            storage_size,
        ))
    }

    /// Read a VarInt from the cursor
    fn read_varint(cursor: &mut std::io::Cursor<&[u8]>) -> Option<i32> {
        use std::io::Read;

        let mut result: i32 = 0;
        let mut shift = 0;

        loop {
            let mut byte_buf = [0u8; 1];
            cursor.read_exact(&mut byte_buf).ok()?;
            let byte = byte_buf[0];

            result |= ((byte & 0x7F) as i32) << shift;

            if byte & 0x80 == 0 {
                break;
            }

            shift += 7;
            if shift >= 35 {
                return None;
            }
        }

        Some(result)
    }

    /// Convert a Java chunk section to Bedrock format
    fn convert_section(
        java_data: &DataPalette,
        sub_chunk_index: u8,
        block_mappings: &BlockMappings,
        waterlogged_blocks: &HashSet<i32>,
    ) -> GeyserChunkSection {
        let palette = java_data.palette();

        match palette {
            Palette::Singleton(p) => {
                // Single block type - very efficient
                let java_id = p.state();
                let bedrock_id = block_mappings.get_bedrock_block_id(java_id);
                let storage = BlockStorage::with_version(bedrock_id, BitArrayVersion::V0);

                if waterlogged_blocks.contains(&java_id) {
                    // Add waterlogged layer
                    let water_storage = BlockStorage::with_version(
                        block_mappings.bedrock_water_id,
                        BitArrayVersion::V0,
                    );
                    GeyserChunkSection::with_storage(vec![storage, water_storage], sub_chunk_index)
                } else {
                    GeyserChunkSection::with_storage(vec![storage], sub_chunk_index)
                }
            }
            Palette::Global(_) => {
                // Global palette - iterate through all blocks
                Self::convert_global_section(
                    java_data,
                    sub_chunk_index,
                    block_mappings,
                    waterlogged_blocks,
                )
            }
            Palette::List(p) => {
                // Local palette - convert palette first, then data
                Self::convert_palette_section(
                    java_data,
                    p.states(),
                    sub_chunk_index,
                    block_mappings,
                    waterlogged_blocks,
                )
            }
            Palette::Map(p) => {
                // Map palette - same conversion approach
                Self::convert_palette_section(
                    java_data,
                    p.states(),
                    sub_chunk_index,
                    block_mappings,
                    waterlogged_blocks,
                )
            }
        }
    }

    /// Convert a section with global palette
    fn convert_global_section(
        java_data: &DataPalette,
        sub_chunk_index: u8,
        block_mappings: &BlockMappings,
        waterlogged_blocks: &HashSet<i32>,
    ) -> GeyserChunkSection {
        let air_id = block_mappings.bedrock_air.runtime_id;
        let mut section = GeyserChunkSection::new(air_id, sub_chunk_index);
        let mut has_water = false;

        for yzx in 0..BLOCK_STORAGE_SIZE {
            let x = yzx & 0xF;
            let z = (yzx >> 4) & 0xF;
            let y = (yzx >> 8) & 0xF;

            let java_id = java_data.get(x, y, z);
            let bedrock_id = block_mappings.get_bedrock_block_id(java_id);
            let xzy = index_yzx_to_xzy(yzx);

            section.storage_mut()[0].set_full_block(xzy, bedrock_id);

            if waterlogged_blocks.contains(&java_id) {
                has_water = true;
                section.storage_mut()[1].set_full_block(xzy, block_mappings.bedrock_water_id);
            }
        }

        // If no waterlogged blocks, remove the water layer
        if !has_water {
            // Create new section with single layer
            let storage = section.storage()[0].copy();
            return GeyserChunkSection::with_storage(vec![storage], sub_chunk_index);
        }

        section
    }

    /// Convert a section with local palette
    fn convert_palette_section(
        java_data: &DataPalette,
        java_palette: &[i32],
        sub_chunk_index: u8,
        block_mappings: &BlockMappings,
        waterlogged_blocks: &HashSet<i32>,
    ) -> GeyserChunkSection {
        // Convert Java palette to Bedrock palette
        let mut bedrock_palette: Vec<i32> = Vec::with_capacity(java_palette.len());
        let mut waterlogged_indices = HashSet::new();

        for (i, &java_id) in java_palette.iter().enumerate() {
            bedrock_palette.push(block_mappings.get_bedrock_block_id(java_id));
            if waterlogged_blocks.contains(&java_id) {
                waterlogged_indices.insert(i);
            }
        }

        // Get Java storage
        let storage = java_data.storage();

        // Determine bit array version based on Java storage's bits_per_entry
        // This ensures we can hold any palette index that Java might return
        let bits_needed = storage.map(|s| s.bits_per_entry()).unwrap_or_else(|| {
            // Fallback: calculate from palette size
            if bedrock_palette.is_empty() {
                1
            } else {
                (32 - (bedrock_palette.len() as u32).leading_zeros()) as u8
            }
        });
        let version = BitArrayVersion::for_bits_ceil(bits_needed).unwrap_or(BitArrayVersion::V2);
        let mut bit_array = version.create_array(BLOCK_STORAGE_SIZE);

        // Convert data with coordinate reordering
        let has_waterlogged = !waterlogged_indices.is_empty();
        let mut water_bits: Vec<bool> = if has_waterlogged {
            vec![false; BLOCK_STORAGE_SIZE]
        } else {
            Vec::new()
        };

        if let Some(java_storage) = storage {
            for yzx in 0..BLOCK_STORAGE_SIZE {
                let palette_index = java_storage.get(yzx) as u32;
                let xzy = index_yzx_to_xzy(yzx);
                bit_array.set(xzy, palette_index);

                // Track waterlogged blocks
                if has_waterlogged && waterlogged_indices.contains(&(palette_index as usize)) {
                    water_bits[xzy] = true;
                }
            }
        }

        let layer0 = BlockStorage::from_parts(bit_array, bedrock_palette);

        if has_waterlogged && water_bits.iter().any(|&w| w) {
            // Create water layer
            let water_version = BitArrayVersion::V1;
            let mut water_array = water_version.create_array(BLOCK_STORAGE_SIZE);
            for (i, &has_water) in water_bits.iter().enumerate() {
                if has_water {
                    water_array.set(i, 1);
                }
            }
            let water_palette = vec![
                block_mappings.bedrock_air.runtime_id,
                block_mappings.bedrock_water_id,
            ];
            let layer1 = BlockStorage::from_parts(water_array, water_palette);
            return GeyserChunkSection::with_storage(vec![layer0, layer1], sub_chunk_index);
        }

        GeyserChunkSection::with_storage(vec![layer0], sub_chunk_index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_index_conversion() {
        // Test coordinate conversion is consistent
        for yzx in 0..100 {
            let xzy = index_yzx_to_xzy(yzx);
            // Extract coordinates from both formats
            let x_yzx = yzx & 0xF;
            let z_yzx = (yzx >> 4) & 0xF;
            let y_yzx = (yzx >> 8) & 0xF;

            let y_xzy = xzy & 0xF;
            let z_xzy = (xzy >> 4) & 0xF;
            let x_xzy = (xzy >> 8) & 0xF;

            assert_eq!(x_yzx, x_xzy, "X mismatch at yzx={}", yzx);
            assert_eq!(y_yzx, y_xzy, "Y mismatch at yzx={}", yzx);
            assert_eq!(z_yzx, z_xzy, "Z mismatch at yzx={}", yzx);
        }
    }
}
