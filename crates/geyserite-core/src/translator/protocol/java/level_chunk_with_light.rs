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
use crate::level::block::types::BlockState;
use crate::level::chunk::bitarray::BitArrayVersion;
use crate::level::chunk::{BlockStorage, GeyserChunkSection, BLOCK_STORAGE_SIZE};
use crate::registry::BlockMappings;
use crate::session::GeyserSession;
use crate::translator::level::block::entity::{
    bedrock_only_tag, block_entity_tag, has_bedrock_only_tag, translate_skull, BlockEntityType,
};
use crate::translator::level::BiomeTranslator;
use crate::util::chunk::{index_yzx_to_xzy, EMPTY_BIOME_DATA};
use crate::util::nbt_map::{as_compound, Compound};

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
    /// * `session` - The player who gets the chunk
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
        session: &GeyserSession,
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

        // All block entity tags as network NBT. The section scan below adds the ones that only
        // Bedrock has (beds, cauldrons, lecterns - see `bedrock_only_tag`), then the block
        // entities of the packet follow.
        //
        // Ported from: `JavaLevelChunkWithLightTranslator#translate` - the `state.block()
        // instanceof BedrockChunkWantsBlockEntityTag` checks inside the per-section loop.
        let mut block_entity_tags: Vec<u8> = Vec::new();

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
                &mut block_entity_tags,
            );

            // Store the block palette for block entity lookups
            block_palettes[section_y] = Some(block_data);

            sections[bedrock_section_y as usize] = Some(bedrock_section);
        }

        for block_entity in block_entities {
            // Get the block entity type
            let Some(java_type) = block_entity.block_entity_type else {
                // ViaVersion may send -1 if it cannot find the block entity type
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

            // Mojang's server may send block entities that don't belong to the block
            let nbt = block_entity.nbt.as_ref().and_then(as_compound);
            let state = BlockState::from_java_id(block_state);
            let position = (x, y, z);
            let Some(tag) = block_entity_tag(session, java_type, position, nbt, state) else {
                continue;
            };
            block_entity_tags.extend_from_slice(&Self::serialize_tag(tag));

            // The heads that the server owner has defined are other blocks for Bedrock
            let head = nbt.filter(|_| java_type == BlockEntityType::Skull);
            let block = head.and_then(|nbt| translate_skull(session, nbt, position, state));
            if let Some(block) = block {
                let section = (y >> 4) - (dimension.min_y >> 4);
                let section = usize::try_from(section).ok().and_then(|it| sections.get_mut(it));
                if let Some(section) = section.and_then(Option::as_mut) {
                    let (x, y, z) = (x & 0xF, y & 0xF, z & 0xF);
                    section.set_full_block(x as usize, y as usize, z as usize, 0, block as i32);
                }
            }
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

        output.extend_from_slice(&block_entity_tags);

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
            if has_bedrock_only_tag(BlockState::from_java_id(java_id)) {
                let position = (
                    chunk_block_x + x as i32,
                    (sub_chunk_index as i32) * 16 + y as i32,
                    chunk_block_z + z as i32,
                );
                let state = BlockState::from_java_id(java_id);
                            if let Some(tag) = bedrock_only_tag(block_mappings, state, position) {
                                bedrock_only_entities.extend_from_slice(&Self::serialize_tag(tag));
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
            if has_bedrock_only_tag(BlockState::from_java_id(java_id)) {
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
                        let state = BlockState::from_java_id(java_id);
                            if let Some(tag) = bedrock_only_tag(block_mappings, state, position) {
                                bedrock_only_entities.extend_from_slice(&Self::serialize_tag(tag));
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

    /// The bytes of a block entity at the end of the chunk
    fn serialize_tag(tag: Compound) -> Vec<u8> {
        nbtx::to_net_bytes(&nbtx::Value::Compound(tag)).unwrap_or_else(|error| {
            tracing::warn!("Failed to serialize a block entity: {error}");
            Vec::new()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::block::java_block::state;
    use crate::session::cache::skull_cache::tests::session_with_defined_head;
    use crate::skin::web::testing::textures_property;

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

    #[tokio::test]
    async fn a_defined_head_is_put_into_its_section() {
        let session = session_with_defined_head("d5d5cafe").await;
        let head = state("player_head", &[("rotation", "6")]);
        // One section full of heads, of which one has a skin
        let mut chunk = BytesMut::new();
        chunk.extend_from_slice(&[0, 1, 0, 0, 0]);
        let id = head.java_id() as u32;
        chunk.extend_from_slice(&[(id | 0x80) as u8, (id >> 7 | 0x80) as u8, (id >> 14) as u8]);
        chunk.extend_from_slice(&[0, 0]);
        let profile = serde_json::json!({ "profile": { "properties": [
            { "name": "textures", "value": textures_property("d5d5cafe") }
        ] } });
        let block_entity = BlockEntityInfo::new(
            3,
            21,
            5,
            Some(BlockEntityType::Skull),
            Some(serde_json::from_value(profile).unwrap()),
        );
        let dimension = BedrockDimension::new(-64, 384, true, 0);
        let (sections, output) = JavaLevelChunkWithLightTranslator::translate_chunk(
            1,
            -1,
            &chunk,
            1,
            16,
            &BlockMappings::default(),
            &dimension,
            &HashSet::new(),
            |biome| biome,
            &[block_entity],
            &session,
        )
        .unwrap();
        assert_eq!(session.skull_cache().read().defined_block((19, 21, -11)), Some(5006));

        // Five empty sections are below the one with the heads
        let section_index = 1 - (dimension.min_y >> 4);
        assert_eq!(sections as i32, section_index + 1);
        let mut empty = BytesMut::new();
        GeyserChunkSection::with_storage(vec![], 0).write_to_network(&mut empty);
        let section = &output[empty.len() * section_index as usize..];
        // One layer with one bit per block
        assert_eq!(section[..4], [9, 1, 1, 1 << 1 | 1]);
        let blocks = &section[4..][..BLOCK_STORAGE_SIZE / 8];
        let position = 3 << 8 | 5 << 4 | 5;
        assert_eq!(blocks[position / 8], 1 << (position % 8));
        assert_eq!(blocks.iter().map(|byte| byte.count_ones()).sum::<u32>(), 1);
        let palette = &section[4 + blocks.len()..];
        // The size, air and the head, as signed varints
        assert_eq!(palette[..4], [2 << 1, 0, (5006 << 1 & 0x7F | 0x80) as u8, (5006 >> 6) as u8]);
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

    #[test]
    fn test_convert_palette_section_emits_bed_tag_in_output() {
        // Exercise the actual local-palette chunk scan, rather than only the tag builder: the
        // missing scan entry was what made beds invisible after a chunk load.
        let bed_id = state("black_bed", &[]).java_id();
        let mappings = BlockMappings::default();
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
    fn test_convert_palette_section_emits_cauldron_and_lectern_tags_in_output() {
        // Reproduces the initial-chunk-load gap this change fixes: a section using a small
        // local palette (the common case for real chunks) containing a cauldron and a lectern
        // must synthesize both blocks' Bedrock-only block-entity tags, not just the ones Java
        // explicitly listed in the packet's block-entity-info array.
        let cauldron_id = state("water_cauldron", &[]).java_id();
        let lectern_id = state("lectern", &[("has_book", "true")]).java_id();
        let mappings = BlockMappings::default();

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
        let mappings = BlockMappings::default();
        let java_palette = vec![0, state("stone", &[]).java_id()];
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
        let cauldron_id = state("cauldron", &[]).java_id();
        let mappings = BlockMappings::default();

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
