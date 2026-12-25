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
use crate::level::block::types::{BlockBuilder, BlockState};
use crate::level::block::{BedrockChunkWantsBlockEntityTag, CauldronBlock};
use crate::level::chunk::bitarray::BitArrayVersion;
use crate::level::chunk::{BlockStorage, GeyserChunkSection, BLOCK_STORAGE_SIZE};
use crate::registry::{BlockMappings, BlockRegistries};
use crate::translator::inventory::lectern::get_base_lectern_tag;
use crate::translator::level::block::entity::{
    bed_color_from_java_identifier, from_java_block_entity_type, get_bed_tag,
    get_block_entity_translator, BlockEntityNbtBuilder,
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
    /// * `locale` - The language of the player, for the texts of block entities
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
        locale: &str,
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

        // Absolute block coordinates of this chunk's origin corner, used both for the
        // Bedrock-only block-entity tag scan below and the packet block-entity loop further
        // down. Matches Java's `packet.getX() << 4` / `packet.getZ() << 4`.
        let chunk_block_x = chunk_x << 4;
        let chunk_block_z = chunk_z << 4;

        // Bedrock-only block-entity tags synthesized during the section scan below (beds,
        // cauldrons, lecterns - see `wants_bedrock_block_entity_tag`/
        // `build_bedrock_block_entity_tag`).
        // Pre-serialized to network NBT bytes and written into `output` ahead of the packet's
        // own block entities, matching Java's `bedrockBlockEntities` list which is populated by
        // this same per-section scan before the block-entity-info loop appends to it.
        //
        // Ported from: `JavaLevelChunkWithLightTranslator#translate` - the `state.block()
        // instanceof BedrockChunkWantsBlockEntityTag` checks inside the per-section loop.
        let mut bedrock_only_entities: Vec<u8> = Vec::new();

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
                chunk_block_x,
                chunk_block_z,
                &mut bedrock_only_entities,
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

        // Write the Bedrock-only tags synthesized during the section scan first, matching
        // Java's `bedrockBlockEntities` ordering (populated by the per-section scan before the
        // block-entity-info loop below appends to it).
        output.extend_from_slice(&bedrock_only_entities);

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
            let mut builder = BlockEntityNbtBuilder::new(core_type, x, y, z).with_locale(locale.to_string());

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

        // Read block count and fluid count (2 bytes each). Ported from:
        // `MinecraftTypes.readChunkSection` - `buf.readShort()` for `blockCount`, then a
        // second `buf.readShort()` for `fluidCount`. Neither value is read by Geyser's own
        // `JavaLevelChunkWithLightTranslator` (both are wire-format bookkeeping only), but both
        // must be consumed to keep the cursor aligned for the block/biome palettes that follow -
        // omitting `fluidCount` desyncs every subsequent section's `bitsPerEntry` byte.
        let mut block_count_buf = [0u8; 2];
        cursor.read_exact(&mut block_count_buf).ok()?;
        let block_count = i16::from_be_bytes(block_count_buf);

        let mut fluid_count_buf = [0u8; 2];
        cursor.read_exact(&mut fluid_count_buf).ok()?;
        let fluid_count = i16::from_be_bytes(fluid_count_buf);

        tracing::trace!(
            "[SECTION READ] pos={}, block_count={}, fluid_count={}",
            pos_before,
            block_count,
            fluid_count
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
    #[allow(clippy::too_many_arguments)]
    fn convert_section(
        java_data: &DataPalette,
        sub_chunk_index: u8,
        block_mappings: &BlockMappings,
        waterlogged_blocks: &HashSet<i32>,
        chunk_block_x: i32,
        chunk_block_z: i32,
        bedrock_only_entities: &mut Vec<u8>,
    ) -> GeyserChunkSection {
        let palette = java_data.palette();

        match palette {
            Palette::Singleton(p) => {
                // Single block type - very efficient
                let java_id = p.state();
                let bedrock_id = block_mappings.get_bedrock_block_id(java_id);
                let storage = BlockStorage::with_version(bedrock_id, BitArrayVersion::V0);

                // Note: matches Java exactly - `JavaLevelChunkWithLightTranslator` does not
                // check `BedrockChunkWantsBlockEntityTag` for the `SingletonPalette` case at
                // all ("If a chunk contains all of the same piston or flower pot then god help
                // us"). This is a known, documented gap in Java itself, not something this port
                // adds coverage for or is missing relative to Java.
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
                    chunk_block_x,
                    chunk_block_z,
                    bedrock_only_entities,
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
                    chunk_block_x,
                    chunk_block_z,
                    bedrock_only_entities,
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
                    chunk_block_x,
                    chunk_block_z,
                    bedrock_only_entities,
                )
            }
        }
    }

    /// Convert a section with global palette
    #[allow(clippy::too_many_arguments)]
    fn convert_global_section(
        java_data: &DataPalette,
        sub_chunk_index: u8,
        block_mappings: &BlockMappings,
        waterlogged_blocks: &HashSet<i32>,
        chunk_block_x: i32,
        chunk_block_z: i32,
        bedrock_only_entities: &mut Vec<u8>,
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

            // As this is the global palette, simply check every block in the section once
            // (there's no smaller palette to pre-scan, unlike the local-palette case below).
            // Ported from: `JavaLevelChunkWithLightTranslator#translate`'s `GlobalPalette`
            // branch - `state.block() instanceof BedrockChunkWantsBlockEntityTag`.
            if Self::wants_bedrock_block_entity_tag(java_id, block_mappings) {
                let position = (
                    chunk_block_x + x as i32,
                    (sub_chunk_index as i32) * 16 + y as i32,
                    chunk_block_z + z as i32,
                );
                if let Some(bytes) =
                    Self::build_bedrock_block_entity_tag(java_id, position, block_mappings)
                {
                    bedrock_only_entities.extend_from_slice(&bytes);
                }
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
    #[allow(clippy::too_many_arguments)]
    fn convert_palette_section(
        java_data: &DataPalette,
        java_palette: &[i32],
        sub_chunk_index: u8,
        block_mappings: &BlockMappings,
        waterlogged_blocks: &HashSet<i32>,
        chunk_block_x: i32,
        chunk_block_z: i32,
        bedrock_only_entities: &mut Vec<u8>,
    ) -> GeyserChunkSection {
        // Convert Java palette to Bedrock palette
        let mut bedrock_palette: Vec<i32> = Vec::with_capacity(java_palette.len());
        let mut waterlogged_indices = HashSet::new();
        // Palette indices whose Java block wants a synthesized Bedrock-only block-entity tag.
        // Checked once per palette entry (small - typically far fewer than the 4096 blocks in
        // a section), matching Java's `bedrockOnlyBlockEntityIds` `BitSet`: this avoids a full
        // per-block scan for the (overwhelmingly common) case where nothing in the section
        // needs one.
        let mut bedrock_only_indices: HashSet<usize> = HashSet::new();

        for (i, &java_id) in java_palette.iter().enumerate() {
            bedrock_palette.push(block_mappings.get_bedrock_block_id(java_id));
            if waterlogged_blocks.contains(&java_id) {
                waterlogged_indices.insert(i);
            }
            if Self::wants_bedrock_block_entity_tag(java_id, block_mappings) {
                bedrock_only_indices.insert(i);
            }
        }

        // Get Java storage
        let storage = java_data.storage();

        // Add Bedrock-exclusive block entities. Only do the full per-block scan if the palette
        // actually contained a block that wants one - most sections contain no cauldrons or
        // lecterns at all.
        //
        // Ported from: `JavaLevelChunkWithLightTranslator#translate`'s
        // `if (!bedrockOnlyBlockEntityIds.isEmpty())` block (local-palette branch).
        if !bedrock_only_indices.is_empty() {
            if let Some(java_storage) = storage {
                for yzx in 0..BLOCK_STORAGE_SIZE {
                    let palette_index = java_storage.get(yzx) as usize;
                    if bedrock_only_indices.contains(&palette_index) {
                        let x = yzx & 0xF;
                        let z = (yzx >> 4) & 0xF;
                        let y = (yzx >> 8) & 0xF;
                        let java_id = java_palette[palette_index];
                        let position = (
                            chunk_block_x + x as i32,
                            (sub_chunk_index as i32) * 16 + y as i32,
                            chunk_block_z + z as i32,
                        );
                        if let Some(bytes) =
                            Self::build_bedrock_block_entity_tag(java_id, position, block_mappings)
                        {
                            bedrock_only_entities.extend_from_slice(&bytes);
                        }
                    }
                }
            }
        }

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

    /// Whether a Java block state ID needs a synthesized Bedrock-only block-entity tag added to
    /// the chunk packet.
    ///
    /// Ported from: `state.block() instanceof BedrockChunkWantsBlockEntityTag` in
    /// `JavaLevelChunkWithLightTranslator#translate`.
    ///
    /// Java's real implementors are `BedBlock`, `LecternBlock`, `PistonBlock`, `CauldronBlock`,
    /// and `FlowerPotBlock`. This port currently recognizes:
    /// - Beds, via the exact identifier-to-color table from the sixteen `BedBlock`
    ///   registrations in `Blocks.java`.
    /// - Cauldrons (`minecraft:cauldron`/`water_cauldron`/`lava_cauldron`/
    ///   `powder_snow_cauldron` - all four Java identifiers, and only these four, contain the
    ///   substring `"cauldron"`; see `upstream/GeyserMC/Geyser/.../level/block/Blocks.java`'s
    ///   `CauldronBlock` registrations).
    /// - Lecterns, via the existing `BlockRegistries::lectern_has_book` registry (populated in
    ///   `registry/populator/block.rs`), which is only ever populated for `minecraft:lectern`
    ///   Java block states.
    ///
    /// Not yet recognized (documented gaps, not silently missing coverage):
    /// - Pistons (`minecraft:piston`/`minecraft:sticky_piston`): `PistonBlock#createTag` needs
    ///   `blockState.getValue(Properties.EXTENDED)`, a per-Java-block-state boolean this port
    ///   has no decoder for yet. Unlike `lectern_has_book`/`chest_type` (which this port derives
    ///   from the deterministic Java block-state combinatorial ordering, cross-checked against
    ///   `upstream/GeyserMC/mappings/interactions.json`), piston states have no entry in
    ///   `interactions.json` to cross-check against, so deriving `EXTENDED` the same way here
    ///   would be an unverified guess - exactly what this repo's porting rules forbid. Guessing
    ///   wrong would render pistons in a visually incorrect extended/retracted state, which is
    ///   worse than the current (no synthesized tag) behavior. Add a
    ///   `BlockRegistries::piston_extended()` registry (same derivation pattern as
    ///   `lectern_has_book`, using the property order documented in `Blocks.java`'s
    ///   `STICKY_PISTON`/`PISTON` registrations: `.booleanState(EXTENDED)` then
    ///   `.enumState(FACING, ...)`, 12 states per piston block) once that ordering has been
    ///   independently verified, then wire it in here the same way as lecterns.
    /// - Flower pots (`minecraft:*_flower_pot`/`minecraft:flower_pot`): `FlowerPotBlock#createTag`
    ///   needs `session.getBlockMappings().getFlowerPotBlocks()`, a Java-flower-identifier ->
    ///   Bedrock NBT compound map that doesn't exist anywhere in this port's actually-used
    ///   `BlockMappings` (`registry::types::BlockMappings`; there is an unused,
    ///   `#[allow(dead_code)]`, orphaned `flower_pot_blocks` field on a *different*, unreferenced
    ///   `registry::type::block_mappings::BlockMappings` struct, but nothing populates it or
    ///   wires it to the real mappings). Also needs a way to know which flower a given
    ///   `minecraft:*_flower_pot` Java block state holds - Java stores this on the `FlowerPotBlock`
    ///   instance itself (`Blocks.java`'s `new FlowerPotBlock("potted_oak_sapling", OAK_SAPLING,
    ///   ...)`), which this port has no equivalent registry for either. Both pieces of missing
    ///   data need to be ported from `blocks.json`/mapping resources before this can be wired up.
    fn wants_bedrock_block_entity_tag(java_id: i32, block_mappings: &BlockMappings) -> bool {
        if BlockRegistries::lectern_has_book().get(&java_id).is_some() {
            return true;
        }
        if let Some(mapping) = block_mappings.get_by_java_id(java_id) {
            if bed_color_from_java_identifier(&mapping.identifier).is_some() {
                return true;
            }
            if mapping.identifier.contains("cauldron") {
                return true;
            }
        }
        false
    }

    /// Builds the network-NBT-encoded Bedrock-only block-entity tag for a Java block state ID
    /// that [`Self::wants_bedrock_block_entity_tag`] returned `true` for.
    ///
    /// `position` is the absolute Bedrock block position, matching Java's
    /// `Vector3i.from((packet.getX() << 4) + ..., ((sectionY + yOffset) << 4) + ..., ...)`.
    fn build_bedrock_block_entity_tag(
        java_id: i32,
        position: (i32, i32, i32),
        block_mappings: &BlockMappings,
    ) -> Option<Vec<u8>> {
        if let Some(has_book) = BlockRegistries::lectern_has_book().get(&java_id) {
            // Ported from: `LecternBlock#createTag` -> `LecternBlock#getBaseLecternTag`.
            let value = get_base_lectern_tag(position, has_book);
            return Self::serialize_bedrock_only_tag(&value);
        }

        if let Some(mapping) = block_mappings.get_by_java_id(java_id) {
            if let Some(color) = bed_color_from_java_identifier(&mapping.identifier) {
                // Ported from: `BedBlock#createTag`.
                return Self::serialize_bedrock_only_tag(&get_bed_tag(position, color));
            }
            if mapping.identifier.contains("cauldron") {
                // Ported from: `CauldronBlock#createTag`.
                let cauldron = CauldronBlock::new(mapping.identifier.clone(), BlockBuilder::new());
                let block_state = BlockState::from_java_id(java_id);
                let tag =
                    BedrockChunkWantsBlockEntityTag::create_tag(&cauldron, position, &block_state);
                let value = nbtx::Value::Compound(tag.into_map());
                return Self::serialize_bedrock_only_tag(&value);
            }
        }

        None
    }

    /// Serializes an in-memory NBT value to Bedrock's network-little-endian-varint NBT byte
    /// format, ready to append directly to a `LevelChunkPacket`'s block-entity section. Matches
    /// the exact encoding `BlockEntityNbtBuilder::to_bytes` uses for the packet's own block
    /// entities further down in `translate_chunk` (both funnel through `nbtx::to_net_bytes`).
    fn serialize_bedrock_only_tag(value: &nbtx::Value) -> Option<Vec<u8>> {
        match nbtx::to_net_bytes(value) {
            Ok(bytes) => Some(bytes),
            Err(e) => {
                tracing::warn!("Failed to serialize bedrock-only block entity tag: {}", e);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::BlockMapping;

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

    /// Reads back exactly one NBT compound from `bytes`, returning the number of bytes
    /// consumed. Used to inspect the actual bedrock-only-block-entity output bytes rather than
    /// just checking they're non-empty.
    fn read_one_nbt_compound(bytes: &[u8]) -> (nbtx::Value, usize) {
        let mut remaining: &[u8] = bytes;
        let value: nbtx::Value = nbtx::from_net_bytes(&mut remaining).expect("valid network NBT");
        let consumed = bytes.len() - remaining.len();
        (value, consumed)
    }

    fn nbt_string(value: &nbtx::Value, key: &str) -> String {
        match value {
            nbtx::Value::Compound(map) => match map.get(key) {
                Some(nbtx::Value::String(s)) => s.clone(),
                other => panic!("expected string field {key:?}, got {other:?}"),
            },
            other => panic!("expected compound, got {other:?}"),
        }
    }

    fn nbt_int(value: &nbtx::Value, key: &str) -> i32 {
        match value {
            nbtx::Value::Compound(map) => match map.get(key) {
                Some(nbtx::Value::Int(i)) => *i,
                other => panic!("expected int field {key:?}, got {other:?}"),
            },
            other => panic!("expected compound, got {other:?}"),
        }
    }

    fn test_block_mappings_with(java_id: i32, identifier: &str) -> BlockMappings {
        let mut blocks = std::collections::HashMap::new();
        blocks.insert(
            java_id,
            BlockMapping {
                java_id,
                bedrock_runtime_id: 0,
                identifier: identifier.to_string(),
                waterlogged: false,
            },
        );
        BlockMappings {
            blocks,
            ..Default::default()
        }
    }

    #[test]
    fn test_wants_bedrock_block_entity_tag_cauldron_variants() {
        // Matches Java's four `CauldronBlock` registrations in `Blocks.java`
        // (CAULDRON, WATER_CAULDRON, LAVA_CAULDRON, POWDER_SNOW_CAULDRON) - all four contain the
        // substring "cauldron" and only they do.
        for identifier in [
            "minecraft:cauldron",
            "minecraft:water_cauldron",
            "minecraft:lava_cauldron",
            "minecraft:powder_snow_cauldron",
        ] {
            let mappings = test_block_mappings_with(42, identifier);
            assert!(
                JavaLevelChunkWithLightTranslator::wants_bedrock_block_entity_tag(42, &mappings),
                "{identifier} should be recognized as wanting a block entity tag"
            );
        }

        // A non-cauldron, non-lectern block should not be recognized.
        let mappings = test_block_mappings_with(42, "minecraft:stone");
        assert!(!JavaLevelChunkWithLightTranslator::wants_bedrock_block_entity_tag(42, &mappings));
    }

    #[test]
    fn test_build_bedrock_block_entity_tag_cauldron() {
        let java_id = 100_001; // Unused elsewhere in the crate's test suite.
        let mappings = test_block_mappings_with(java_id, "minecraft:lava_cauldron");
        let position = (160 + 3, 5 * 16 + 7, 64 + 9);

        let bytes = JavaLevelChunkWithLightTranslator::build_bedrock_block_entity_tag(
            java_id, position, &mappings,
        )
        .expect("cauldron should produce a tag");

        let (value, consumed) = read_one_nbt_compound(&bytes);
        assert_eq!(
            consumed,
            bytes.len(),
            "exactly one compound should be written"
        );
        assert_eq!(nbt_string(&value, "id"), "Cauldron");
        assert_eq!(nbt_int(&value, "x"), position.0);
        assert_eq!(nbt_int(&value, "y"), position.1);
        assert_eq!(nbt_int(&value, "z"), position.2);
    }

    #[test]
    fn test_build_bedrock_block_entity_tag_bed() {
        let java_id = 100_051;
        let mappings = test_block_mappings_with(java_id, "minecraft:light_blue_bed");
        let position = (-16, 72, 31);

        assert!(
            JavaLevelChunkWithLightTranslator::wants_bedrock_block_entity_tag(java_id, &mappings)
        );
        let bytes = JavaLevelChunkWithLightTranslator::build_bedrock_block_entity_tag(
            java_id, position, &mappings,
        )
        .expect("a bed must produce a Bedrock-only tag during chunk translation");
        let (value, consumed) = read_one_nbt_compound(&bytes);
        assert_eq!(consumed, bytes.len());
        assert_eq!(nbt_string(&value, "id"), "Bed");
        assert_eq!(nbt_int(&value, "x"), position.0);
        assert_eq!(nbt_int(&value, "y"), position.1);
        assert_eq!(nbt_int(&value, "z"), position.2);
        let nbtx::Value::Compound(compound) = value else {
            panic!("bed tag must be a compound");
        };
        assert_eq!(compound.get("color"), Some(&nbtx::Value::Byte(3)));
        assert!(
            !compound.contains_key("isMovable"),
            "matches BedBlock#createTag exactly"
        );
    }

    #[test]
    fn test_convert_palette_section_emits_bed_tag_in_output() {
        // Exercise the actual local-palette chunk scan, rather than only the tag builder: the
        // missing scan entry was what made beds invisible after a chunk load.
        let bed_id = 100_061;
        let mappings = test_block_mappings_with(bed_id, "minecraft:black_bed");
        let java_palette = vec![0, bed_id];
        let mut storage = BitStorage::new(4, BLOCK_STORAGE_SIZE);
        storage.set(0x321, 1); // local (x=1, z=2, y=3), palette index 1 = black bed
        let data_palette = DataPalette::new(
            Palette::List(ListPalette::with_states(4, java_palette.clone())),
            Some(storage),
            PaletteType::BlockState,
            BLOCK_STORAGE_SIZE,
        );

        let sub_chunk_index = 4; // base Y = 64
        let mut bedrock_only_entities = Vec::new();
        let _section = JavaLevelChunkWithLightTranslator::convert_palette_section(
            &data_palette,
            &java_palette,
            sub_chunk_index,
            &mappings,
            &HashSet::new(),
            32,
            -48,
            &mut bedrock_only_entities,
        );

        let (value, consumed) = read_one_nbt_compound(&bedrock_only_entities);
        assert_eq!(consumed, bedrock_only_entities.len());
        assert_eq!(nbt_string(&value, "id"), "Bed");
        assert_eq!(nbt_int(&value, "x"), 33);
        assert_eq!(nbt_int(&value, "y"), 67);
        assert_eq!(nbt_int(&value, "z"), -46);
        let nbtx::Value::Compound(compound) = value else {
            panic!("bed tag must be a compound");
        };
        assert_eq!(compound.get("color"), Some(&nbtx::Value::Byte(15)));
    }

    #[test]
    fn test_build_bedrock_block_entity_tag_lectern() {
        // `BlockRegistries::lectern_has_book` is a shared global registry across this crate's
        // whole test suite (see e.g. `block_update.rs`'s tests) - use IDs unlikely to collide
        // with any other test.
        let has_book_id = 100_101;
        let no_book_id = 100_102;
        BlockRegistries::lectern_has_book().insert(has_book_id, true);
        BlockRegistries::lectern_has_book().insert(no_book_id, false);

        let mappings = BlockMappings::default();
        let position = (5, 70, -5);

        assert!(
            JavaLevelChunkWithLightTranslator::wants_bedrock_block_entity_tag(
                has_book_id,
                &mappings
            )
        );

        let bytes_with_book = JavaLevelChunkWithLightTranslator::build_bedrock_block_entity_tag(
            has_book_id,
            position,
            &mappings,
        )
        .expect("lectern with book should produce a tag");
        let (value, _) = read_one_nbt_compound(&bytes_with_book);
        assert_eq!(nbt_string(&value, "id"), "Lectern");
        assert_eq!(nbt_int(&value, "x"), position.0);
        if let nbtx::Value::Compound(map) = &value {
            assert!(
                map.contains_key("book"),
                "lectern with a book should include a book tag"
            );
        }

        let bytes_no_book = JavaLevelChunkWithLightTranslator::build_bedrock_block_entity_tag(
            no_book_id, position, &mappings,
        )
        .expect("lectern without book should still produce a tag");
        let (value, _) = read_one_nbt_compound(&bytes_no_book);
        assert_eq!(nbt_string(&value, "id"), "Lectern");
        if let nbtx::Value::Compound(map) = &value {
            assert!(
                !map.contains_key("book"),
                "lectern without a book should have no book tag"
            );
        }
    }

    #[test]
    fn test_convert_palette_section_emits_cauldron_and_lectern_tags_in_output() {
        // Reproduces the initial-chunk-load gap this change fixes: a section using a small
        // local palette (the common case for real chunks) containing a cauldron and a lectern
        // must synthesize both blocks' Bedrock-only block-entity tags, not just the ones Java
        // explicitly listed in the packet's block-entity-info array.
        let cauldron_id = 100_201;
        let lectern_id = 100_202;
        BlockRegistries::lectern_has_book().insert(lectern_id, true);

        let mappings = test_block_mappings_with(cauldron_id, "minecraft:water_cauldron");

        // Local palette: [air, cauldron, lectern]. Place the cauldron at local (1,0,0) and the
        // lectern at local (2,0,0) - i.e. storage indices (yzx) 1 and 2.
        let java_palette = vec![0, cauldron_id, lectern_id];
        let mut storage = BitStorage::new(4, BLOCK_STORAGE_SIZE);
        storage.set(1, 1); // palette index 1 = cauldron
        storage.set(2, 2); // palette index 2 = lectern
        let data_palette = DataPalette::new(
            Palette::List(ListPalette::with_states(4, java_palette.clone())),
            Some(storage),
            PaletteType::BlockState,
            BLOCK_STORAGE_SIZE,
        );

        let sub_chunk_index: u8 = 5; // absolute Bedrock section Y = 5 -> base Y = 80
        let chunk_block_x = 160; // chunk X = 10
        let chunk_block_z = 64; // chunk Z = 4
        let mut bedrock_only_entities: Vec<u8> = Vec::new();

        let _section = JavaLevelChunkWithLightTranslator::convert_palette_section(
            &data_palette,
            &java_palette,
            sub_chunk_index,
            &mappings,
            &HashSet::new(),
            chunk_block_x,
            chunk_block_z,
            &mut bedrock_only_entities,
        );

        assert!(
            !bedrock_only_entities.is_empty(),
            "expected synthesized block entity tags"
        );

        let (first, consumed1) = read_one_nbt_compound(&bedrock_only_entities);
        let (second, consumed2) = read_one_nbt_compound(&bedrock_only_entities[consumed1..]);
        assert_eq!(
            consumed1 + consumed2,
            bedrock_only_entities.len(),
            "expected exactly two synthesized tags"
        );

        // Position at storage index 1: local (x=1,y=0,z=0) -> absolute (chunk_block_x+1, 80, chunk_block_z)
        assert_eq!(nbt_string(&first, "id"), "Cauldron");
        assert_eq!(nbt_int(&first, "x"), chunk_block_x + 1);
        assert_eq!(nbt_int(&first, "y"), 80);
        assert_eq!(nbt_int(&first, "z"), chunk_block_z);

        // Position at storage index 2: local (x=2,y=0,z=0) -> absolute (chunk_block_x+2, 80, chunk_block_z)
        assert_eq!(nbt_string(&second, "id"), "Lectern");
        assert_eq!(nbt_int(&second, "x"), chunk_block_x + 2);
        assert_eq!(nbt_int(&second, "y"), 80);
        assert_eq!(nbt_int(&second, "z"), chunk_block_z);
    }

    #[test]
    fn test_convert_palette_section_skips_full_scan_when_nothing_wants_a_tag() {
        // The common case: no cauldrons/lecterns in the palette at all. Must not emit anything,
        // and (implicitly, since this doesn't panic/loop) must take the cheap palette-only path.
        let mappings = test_block_mappings_with(999, "minecraft:stone");
        let java_palette = vec![0, 999];
        let storage = BitStorage::new(4, BLOCK_STORAGE_SIZE);
        let data_palette = DataPalette::new(
            Palette::List(ListPalette::with_states(4, java_palette.clone())),
            Some(storage),
            PaletteType::BlockState,
            BLOCK_STORAGE_SIZE,
        );

        let mut bedrock_only_entities: Vec<u8> = Vec::new();
        let _section = JavaLevelChunkWithLightTranslator::convert_palette_section(
            &data_palette,
            &java_palette,
            0,
            &mappings,
            &HashSet::new(),
            0,
            0,
            &mut bedrock_only_entities,
        );

        assert!(bedrock_only_entities.is_empty());
    }

    #[test]
    fn test_convert_global_section_emits_cauldron_tag_in_output() {
        // Global-palette sections (used when a section's palette has grown too large for a
        // local palette) have no small palette to pre-scan, so Java checks every block
        // directly - reproduced here.
        let cauldron_id = 30_301; // must fit in the 16-bit storage below
        let mappings = test_block_mappings_with(cauldron_id, "minecraft:cauldron");

        let mut storage = BitStorage::new(16, BLOCK_STORAGE_SIZE);
        let yzx = 5usize; // local (x=5, y=0, z=0)
        storage.set(yzx, cauldron_id);
        let data_palette = DataPalette::new(
            Palette::Global(GlobalPalette::new()),
            Some(storage),
            PaletteType::BlockState,
            BLOCK_STORAGE_SIZE,
        );

        let sub_chunk_index: u8 = 2; // base Y = 32
        let chunk_block_x = 0;
        let chunk_block_z = 0;
        let mut bedrock_only_entities: Vec<u8> = Vec::new();

        let _section = JavaLevelChunkWithLightTranslator::convert_global_section(
            &data_palette,
            sub_chunk_index,
            &mappings,
            &HashSet::new(),
            chunk_block_x,
            chunk_block_z,
            &mut bedrock_only_entities,
        );

        let (value, consumed) = read_one_nbt_compound(&bedrock_only_entities);
        assert_eq!(
            consumed,
            bedrock_only_entities.len(),
            "expected exactly one synthesized tag"
        );
        assert_eq!(nbt_string(&value, "id"), "Cauldron");
        assert_eq!(nbt_int(&value, "x"), 5);
        assert_eq!(nbt_int(&value, "y"), 32);
        assert_eq!(nbt_int(&value, "z"), 0);
    }

    #[test]
    fn test_read_java_section_consumes_fluid_count_and_stays_aligned() {
        // Regression test: `readChunkSection` (MinecraftTypes.java) reads blockCount AND
        // fluidCount (two shorts), but this port used to read only blockCount, desyncing the
        // cursor by 2 bytes per section - the next section's `bitsPerEntry` byte would then be
        // read from the wrong offset, eventually producing a `bitsPerEntry` large enough that
        // `64 / bits_per_entry` truncated to 0 and the following division panicked
        // ("attempt to divide by zero"). Reproduced live against a real Paper 26.2 server during
        // manual real-Xbox-client verification (2026-08-23).
        let mut data = Vec::new();
        for (block_state, biome) in [(5i32, 2i32), (9i32, 3i32)] {
            data.extend_from_slice(&0i16.to_be_bytes()); // blockCount
            data.extend_from_slice(&0i16.to_be_bytes()); // fluidCount
            data.push(0); // block palette: bits_per_entry = 0 (singleton)
            data.push(block_state as u8); // varint block state id (fits in one byte)
            data.push(0); // biome palette: bits_per_entry = 0 (singleton)
            data.push(biome as u8); // varint biome id
        }

        let mut cursor = std::io::Cursor::new(data.as_slice());
        let (block0, biome0) = JavaLevelChunkWithLightTranslator::read_java_section(&mut cursor)
            .expect("section 0 should parse");
        let (block1, biome1) = JavaLevelChunkWithLightTranslator::read_java_section(&mut cursor)
            .expect("section 1 should parse - proves fluidCount was consumed, not skipped");

        assert_eq!(block0.get(0, 0, 0), 5);
        assert_eq!(biome0.get(0, 0, 0), 2);
        assert_eq!(block1.get(0, 0, 0), 9);
        assert_eq!(biome1.get(0, 0, 0), 3);
    }
}
