//! Level chunk translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaLevelChunkWithLightTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaLevelChunkWithLightTranslator.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::LevelChunkPacket;
use bytes::{BufMut, Bytes, BytesMut};
use hashbrown::HashMap;

use geyserite_protocol_java::data::chunk::{ChunkSection, DataPalette, Palette};
use geyserite_protocol_java::data::level::BlockEntityInfo;
use geyserite_protocol_java::packets::ClientboundLevelChunkWithLightPacket;

use crate::level::block::java_block::JavaBlock;
use crate::level::block::{is_waterlogged, BlockState};
use crate::level::block::update::refresh_item_frame;
use crate::level::chunk::bitarray::BitArrayVersion;
use crate::level::chunk::{index_in_chunk, BlockStorage, GeyserChunkSection, PackedChunk, BLOCK_STORAGE_SIZE};
use crate::registry::BlockMappings;
use crate::registry::java::JavaRegistries;
use crate::session::GeyserSession;
use super::translated_chunks::{ChunkKey, TranslatedChunk, TRANSLATED};
use crate::translator::level::block::entity::{
    bedrock_only_tag, block_entity_tag, has_bedrock_only_tag, translate_skull, BlockEntityType,
};
use crate::translator::level::BiomeTranslator;
use crate::translator::text_budget::TextBudget;
use crate::translator::PacketTranslator;
use crate::util::chunk::{index_xzy_to_yzx, update_chunk_position, EMPTY_BIOME_DATA};
use crate::util::nbt_map::{as_compound, Compound};

/// Tells the client to carry on the biome data from the section below
const SAME_BIOMES: u8 = (127 << 1) | 1;

pub struct JavaLevelChunkWithLightTranslator;

impl PacketTranslator<ClientboundLevelChunkWithLightPacket> for JavaLevelChunkWithLightTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundLevelChunkWithLightPacket) {
        if session.is_spawned() {
            let position = session.player_entity().base().position();
            let [x, y, z] = [position.x, position.y, position.z].map(|it| it.floor() as i32);
            update_chunk_position(session, x, y, z);
        }

        let (x, z) = (packet.x, packet.z);
        let Some(mappings) = session.block_mappings() else {
            tracing::warn!("Received the chunk {x} {z} without knowing the blocks of the client");
            return;
        };
        match translate_chunk(session, &mappings, packet) {
            Ok(chunk) => {
                session.send_packet(&chunk);
            }
            Err(error) => {
                tracing::error!("Error while encoding the chunk {x} {z}: {error}");
                return;
            }
        }

        // The new blocks have replaced the item frames
        let item_frames: Vec<_> = session
            .item_frame_cache()
            .read()
            .keys()
            .filter(|(frame_x, _, frame_z)| (frame_x >> 4, frame_z >> 4) == (x, z))
            .copied()
            .collect();
        for position in item_frames {
            refresh_item_frame(session, position);
        }
    }
}

/// The most sections that a chunk has in Java, where a dimension is at most 4064 blocks high
const MAX_CHUNK_SIZE: usize = 4064 >> 4;

/// Stores a chunk in the cache and builds the packet with it
fn translate_chunk(
    session: &GeyserSession,
    mappings: &Arc<BlockMappings>,
    packet: ClientboundLevelChunkWithLightPacket,
) -> Result<LevelChunkPacket, geyserite_protocol_java::JavaProtocolError> {
    // Ensure that, if the player is using lower world heights, the position is not offset
    let (y_offset, chunk_size) = {
        let cache = session.chunk_cache().read();
        (cache.chunk_min_y(), cache.chunk_height_y())
    };
    let bedrock_dimension = session.bedrock_dimension_type();
    let bedrock_y_offset = bedrock_dimension.min_y >> 4;
    let bedrock_size = (bedrock_dimension.height >> 4) as usize;
    let registries = session.java_registries();
    let biomes = registries.registry(JavaRegistries::BIOME);
    let biome_registry_size = biomes.len();
    // The server may have claimed any height
    let chunk_size = chunk_size.min(MAX_CHUNK_SIZE);
    let dimension = session.dimension_type();
    let custom_biomes = session.custom_biome_cache().bedrock_ids();
    let biome_translator = BiomeTranslator::new(biomes, &custom_biomes, dimension.as_deref());

    // Heads can become blocks of their own, which is not the same for all players. With Erosion the
    // blocks aren't stored.
    let mut block_entity_types = packet.block_entities.iter().map(|it| it.block_entity_type);
    let is_shared = !block_entity_types.any(|it| it == Some(BlockEntityType::Skull)) && !session.erosion().is_active();
    let key = is_shared.then(|| {
        let dimension = [bedrock_dimension.min_y, bedrock_dimension.height, y_offset, chunk_size as i32];
        let numbers = [&[packet.x, packet.z][..], &dimension].concat();
        ChunkKey::new(mappings.clone(), &numbers, &biome_translator.bedrock_ids(), &packet.chunk_data)
    });
    if let Some(chunk) = key.as_ref().and_then(|key| TRANSLATED.lock().get(key)) {
        return Ok(with_known_blocks(session, mappings, &packet, y_offset, chunk));
    }

    let mut java_blocks = Vec::with_capacity(chunk_size);
    let mut java_biomes = Vec::with_capacity(chunk_size);
    // Sections outside the bounds accepted by the Bedrock client are left out
    let mut sections: Vec<Option<GeyserChunkSection>> = Vec::new();
    sections.resize_with(bedrock_size, || None);
    let mut block_entities =
        BlockEntities { mappings, chunk: (packet.x << 4, packet.z << 4), data: BytesMut::new() };

    let chunk_data = Bytes::from(packet.chunk_data);
    let mut data = chunk_data.clone();
    for index in 0..chunk_size {
        let java_section =
            ChunkSection::read(&mut data, JavaBlock::total_states(), biome_registry_size)?;
        let section_y = index as i32 + y_offset;
        let section = usize::try_from(section_y - bedrock_y_offset)
            .ok()
            .and_then(|index| sections.get_mut(index));
        // No need to encode an empty section...
        if let Some(section) = section.filter(|_| !java_section.is_block_count_empty()) {
            let storages =
                translate_blocks(mappings, java_section.block_data(), section_y, &mut block_entities);
            *section = Some(GeyserChunkSection::with_storage(storages, section_y as u8));
        }
        let (blocks, biomes) = java_section.into_data();
        java_blocks.push(blocks);
        java_biomes.push(biomes);
    }

    let bedrock_only = block_entities.data.len();
    TextBudget::CHUNK.run(|| {
        for block_entity in &packet.block_entities {
            let y = i32::from(block_entity.y);
            let java_section = usize::try_from((y >> 4) - y_offset).ok();
            let state = java_section.and_then(|index| java_blocks.get(index)).map_or(0, |blocks| {
                blocks.get(block_entity.x.into(), (y & 0xF) as usize, block_entity.z.into())
            });
            let state = BlockState::from_java_id(state);
            let Some(custom_block) = block_entities.add_java(session, block_entity, state) else {
                continue;
            };
            let section = usize::try_from((y >> 4) - bedrock_y_offset).ok();
            if let Some(Some(section)) = section.and_then(|index| sections.get_mut(index)) {
                let [x, y, z] = [i32::from(block_entity.x), y & 0xF, i32::from(block_entity.z)];
                section.set_full_block(x as usize, y as usize, z as usize, 0, custom_block as i32);
            }
        }
    });

    // With Erosion we ask the server for blocks instead
    let packed = (!session.erosion().is_active()).then(|| PackedChunk::from_network(&chunk_data, &java_blocks));
    if let Some(packed) = &packed {
        session.chunk_cache().write().add_to_cache(packet.x, packet.z, packed.clone());
    }

    let mut output = BytesMut::new();
    // Up to the highest section
    let section_count = sections.iter().rposition(Option::is_some).map_or(0, |index| index + 1);
    for (index, section) in sections.iter().take(section_count).enumerate() {
        match section {
            Some(section) => section.write_to_network(&mut output),
            None => {
                let section_y = index as i32 + bedrock_y_offset;
                GeyserChunkSection::with_storage(Vec::new(), section_y as u8)
                    .write_to_network(&mut output);
            }
        }
    }

    // As of 1.18.30, the amount of biomes read is dependent on how high Bedrock thinks the
    // dimension is
    // Most sections have the same biomes as the one below
    let mut last: Option<(&DataPalette, BlockStorage)> = None;
    for section_y in (bedrock_y_offset..).take(bedrock_size) {
        match usize::try_from(section_y - y_offset) {
            // Below the height of the Java world
            Err(_) => output.put_slice(&EMPTY_BIOME_DATA),
            Ok(index) => match java_biomes.get(index) {
                Some(biomes) => {
                    let same = last.take().filter(|(last, _)| *last == biomes);
                    let (_, bedrock) =
                        last.insert(same.unwrap_or_else(|| (biomes, biome_translator.to_bedrock(biomes))));
                    bedrock.write_to_network(&mut output);
                }
                // Above the height of the Java world
                None => output.put_u8(SAME_BIOMES),
            },
        }
    }

    output.put_u8(0); // Border blocks - Edu edition only
    let (bedrock_only, java) = block_entities.data.split_at(bedrock_only);
    output.put_slice(bedrock_only);
    if let (Some(key), Some(packed)) = (key, packed) {
        TRANSLATED.lock().add(key, TranslatedChunk { packed, section_count, data: output.as_ref().into() });
    }
    output.put_slice(java);

    Ok(chunk_packet(session, (packet.x, packet.z), section_count, output.into()))
}

/// The same for a chunk that another player got a moment ago. Only the block entities that the server
/// has sent are translated, as they can depend on the player.
fn with_known_blocks(
    session: &GeyserSession,
    mappings: &BlockMappings,
    packet: &ClientboundLevelChunkWithLightPacket,
    y_offset: i32,
    chunk: TranslatedChunk,
) -> LevelChunkPacket {
    let mut block_entities =
        BlockEntities { mappings, chunk: (packet.x << 4, packet.z << 4), data: BytesMut::new() };
    // To unpack a section takes longer than the rest, and it is only unpacked as long as somebody has it
    let mut sections = HashMap::new();
    TextBudget::CHUNK.run(|| {
        for block_entity in &packet.block_entities {
            let y = i32::from(block_entity.y);
            let index = index_in_chunk(0, block_entity.x.into(), (y & 0xF) as usize, block_entity.z.into());
            let state = usize::try_from((y >> 4) - y_offset).map_or(0, |section| {
                let section = sections.entry(section).or_insert_with(|| chunk.packed.section(section));
                section.as_ref().map_or_else(|only| *only, |section| section.get(index as usize))
            });
            // Only heads can become other blocks, and this chunk has none
            block_entities.add_java(session, block_entity, BlockState::from_java_id(state));
        }
    });
    session.chunk_cache().write().add_to_cache(packet.x, packet.z, chunk.packed);
    let data = [&chunk.data, &block_entities.data[..]].concat();
    chunk_packet(session, (packet.x, packet.z), chunk.section_count, data)
}

fn chunk_packet(session: &GeyserSession, (x, z): (i32, i32), section_count: usize, data: Vec<u8>) -> LevelChunkPacket {
    LevelChunkPacket {
        chunk_x: x,
        chunk_z: z,
        dimension_id: session.bedrock_dimension_type().bedrock_id(),
        sub_chunk_count: section_count as u32,
        data,
        ..Default::default()
    }
}

/// The layers of a section
fn translate_blocks(
    mappings: &BlockMappings,
    blocks: &DataPalette,
    section_y: i32,
    block_entities: &mut BlockEntities,
) -> Vec<BlockStorage> {
    let air = mappings.bedrock_air.runtime_id;
    let water = mappings.bedrock_water_id;

    if let Palette::Singleton(java_id) = *blocks.palette() {
        // There's only one block here. Very easy!
        let block = mappings.get_bedrock_block_id(java_id);
        let mut layers = vec![BlockStorage::with_version(block, BitArrayVersion::V0)];
        if is_waterlogged(java_id) {
            layers.push(BlockStorage::with_version(water, BitArrayVersion::V0));
        }
        // If a chunk contains all of the same piston or flower pot then god help us
        return layers;
    }
    let Some(storage) = blocks.storage() else { return Vec::new() };
    let mut ids = [0; BLOCK_STORAGE_SIZE];
    storage.copy_to(&mut ids);

    let Palette::List(java_palette) = blocks.palette() else {
        return translate_global_blocks(mappings, &mut ids, section_y, block_entities);
    };
    // What isn't in the palette is air for the client
    let palette_id = |id: i32| if (id as usize) < java_palette.len() { id as usize } else { 0 };

    let bedrock_palette = java_palette.iter().map(|id| mappings.get_bedrock_block_id(*id)).collect();

    // Only iterate through the whole section for block entities if the palette contains such a
    // block, as most sections will not contain any
    let states = java_palette.iter().map(|id| BlockState::from_java_id(*id));
    let tagged: Vec<bool> = states.map(has_bedrock_only_tag).collect();
    if tagged.contains(&true) {
        for (yzx, id) in ids.iter().map(|id| palette_id(*id)).enumerate().filter(|(_, id)| tagged[*id]) {
            block_entities.add_bedrock_only(BlockState::from_java_id(java_palette[id]), yzx, section_y);
        }
    }

    let bits = (usize::BITS - java_palette.len().leading_zeros()) as u8;
    let version = BitArrayVersion::for_bits_ceil(bits).unwrap_or(BitArrayVersion::V16);
    let data = version
        .create_array_from(BLOCK_STORAGE_SIZE, |xzy| palette_id(ids[index_xzy_to_yzx(xzy)]) as u32);
    let mut layers = vec![BlockStorage::from_parts(data, bedrock_palette)];

    let waterlogged: Vec<bool> = java_palette.iter().map(|id| is_waterlogged(*id)).collect();
    if waterlogged.contains(&true) {
        let data = BitArrayVersion::V1.create_array_from(BLOCK_STORAGE_SIZE, |xzy| {
            waterlogged[palette_id(ids[index_xzy_to_yzx(xzy)])].into()
        });
        // Air - see BlockStorage's constructor for more information
        layers.push(BlockStorage::from_parts(data, vec![air, water]));
    }
    layers
}

/// The layers of a section without a palette. `states` are the Java ones in Java's order.
fn translate_global_blocks(
    mappings: &BlockMappings,
    states: &mut [i32; BLOCK_STORAGE_SIZE],
    section_y: i32,
    block_entities: &mut BlockEntities,
) -> Vec<BlockStorage> {
    /// What is known about a Java state once it was there
    struct Known {
        palette_id: i32,
        waterlogged: bool,
        tagged: bool,
    }

    // Both layers start with air, and the blocks follow in the order in which they appear
    let mut palette = vec![mappings.bedrock_air.runtime_id];
    let mut palette_ids = HashMap::<i32, i32>::new();
    palette_ids.insert(palette[0], 0);
    let mut known_states = HashMap::<i32, Known>::new();
    let mut waterlogged = [false; BLOCK_STORAGE_SIZE];
    for (yzx, state) in states.iter_mut().enumerate() {
        let java_id = *state;
        let known = known_states.entry(java_id).or_insert_with(|| {
            let block = mappings.get_bedrock_block_id(java_id);
            let palette_id = *palette_ids.entry(block).or_insert_with(|| {
                palette.push(block);
                palette.len() as i32 - 1
            });
            let tagged = has_bedrock_only_tag(BlockState::from_java_id(java_id));
            Known { palette_id, waterlogged: is_waterlogged(java_id), tagged }
        });
        if known.tagged {
            block_entities.add_bedrock_only(BlockState::from_java_id(java_id), yzx, section_y);
        }
        waterlogged[yzx] = known.waterlogged;
        *state = known.palette_id;
    }

    let blocks = BlockStorage::version_for(palette.len())
        .create_array_from(BLOCK_STORAGE_SIZE, |xzy| states[index_xzy_to_yzx(xzy)] as u32);
    let mut water_palette = vec![mappings.bedrock_air.runtime_id];
    if waterlogged.contains(&true) {
        water_palette.push(mappings.bedrock_water_id);
    }
    let water = BlockStorage::version_for(water_palette.len())
        .create_array_from(BLOCK_STORAGE_SIZE, |xzy| waterlogged[index_xzy_to_yzx(xzy)].into());
    vec![BlockStorage::from_parts(blocks, palette), BlockStorage::from_parts(water, water_palette)]
}

/// The block entities at the end of the packet
struct BlockEntities<'a> {
    mappings: &'a BlockMappings,
    /// The block with the lowest x and z in the chunk
    chunk: (i32, i32),
    data: BytesMut,
}

impl BlockEntities<'_> {
    /// For the blocks that are only block entities in Bedrock, see `has_bedrock_only_tag`
    fn add_bedrock_only(&mut self, state: BlockState, yzx: usize, section_y: i32) {
        let [x, y, z] = [yzx & 0xF, yzx >> 8, (yzx >> 4) & 0xF].map(|it| it as i32);
        let position = (self.chunk.0 + x, (section_y << 4) + y, self.chunk.1 + z);
        if let Some(tag) = bedrock_only_tag(self.mappings, state, position) {
            self.add(tag);
        }
    }

    /// Returns the Bedrock block of a head that the server owner has made a block of its own
    fn add_java(
        &mut self,
        session: &GeyserSession,
        block_entity: &BlockEntityInfo,
        state: BlockState,
    ) -> Option<u32> {
        // As an example: ViaVersion will send -1 if it cannot find the block entity type
        // Vanilla Minecraft gracefully handles this
        let java_type = block_entity.block_entity_type?;
        let x = i32::from(block_entity.x) + self.chunk.0;
        let y = i32::from(block_entity.y);
        let z = i32::from(block_entity.z) + self.chunk.1;

        // Mojang's server may send block entities that don't belong to the block
        let nbt = block_entity.nbt.as_ref().and_then(as_compound);
        self.add(block_entity_tag(session, java_type, (x, y, z), nbt, state)?);

        let head = nbt.filter(|_| java_type == BlockEntityType::Skull)?;
        translate_skull(session, head, (x, y, z), state)
    }

    fn add(&mut self, tag: Compound) {
        match nbtx::to_net_bytes(&nbtx::Value::Compound(tag)) {
            Ok(tag) => self.data.put_slice(&tag),
            Err(error) => tracing::warn!("Failed to serialize a block entity: {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::chunk::index_yzx_to_xzy;
    use crate::level::block::java_block::state;
    use crate::session::cache::custom_biome_cache::tests::custom_biomes;
    use crate::session::cache::skull_cache::tests::{defined_head, session_with_defined_head};
    use crate::skin::web::testing::textures_property;
    use geyserite_protocol_java::data::chunk::BitStorage;
    use geyserite_protocol_java::packet::write_varint;

    /// A section in which some blocks aren't air. Coordinates are x, y, z.
    fn section(palette: &[i32], blocks: &[((usize, usize, usize), i32)]) -> Vec<u8> {
        let mut data = BytesMut::new();
        data.put_i16(blocks.len() as i16);
        data.put_i16(0);
        data.put_u8(4);
        write_varint(&mut data, palette.len() as i32);
        for state in palette {
            write_varint(&mut data, *state);
        }
        let mut storage = BitStorage::new(4, BLOCK_STORAGE_SIZE);
        for ((x, y, z), id) in blocks {
            storage.set((y << 8) | (z << 4) | x, *id);
        }
        storage.data().iter().for_each(|word| data.put_i64(*word));
        data.put_slice(&[0, 0]); // One biome
        data.to_vec()
    }

    /// A chunk with a section at y 64 and nothing else
    fn chunk(section_4: Vec<u8>, block_entities: Vec<BlockEntityInfo>) -> ClientboundLevelChunkWithLightPacket {
        let air = [0, 0, 0, 0, 0, 0, 0, 0];
        let chunk_data = (-4..20)
            .flat_map(|y| if y == 4 { section_4.clone() } else { air.to_vec() })
            .collect();
        ClientboundLevelChunkWithLightPacket {
            x: 2,
            z: -3,
            chunk_data,
            heightmaps: Default::default(),
            block_entities,
            light_data: Default::default(),
        }
    }

    fn tags(mut data: &[u8]) -> Vec<Compound> {
        let mut tags = Vec::new();
        while !data.is_empty() {
            match nbtx::from_net_bytes(&mut data).expect("valid network NBT") {
                nbtx::Value::Compound(tag) => tags.push(tag),
                other => panic!("expected a compound, got {other:?}"),
            }
        }
        tags
    }

    fn summary(tag: &Compound) -> (String, [i32; 3]) {
        let nbtx::Value::String(id) = &tag["id"] else { panic!("no id in {tag:?}") };
        let position = ["x", "y", "z"].map(|key| match &tag[key] {
            nbtx::Value::Int(value) => *value,
            other => panic!("expected an int, got {other:?}"),
        });
        (id.clone(), position)
    }

    #[tokio::test]
    async fn the_blocks_of_a_chunk_are_known_afterwards() {
        let session = GeyserSession::for_test().await;
        let stone = state("stone", &[]).java_id();
        let bed = state("black_bed", &[]).java_id();
        let packet = chunk(section(&[0, stone, bed], &[((1, 3, 2), 1), ((5, 0, 0), 2)]), vec![]);

        let bedrock = translate_chunk(&session, &Arc::default(), packet).unwrap();

        let block = |x, y, z| session.chunk_cache().read().get_block_at(x, y, z);
        assert_eq!([block(33, 67, -46), block(37, 64, -48), block(33, 68, -46)], [stone, bed, 0]);
        // From -4 to 4
        assert_eq!((bedrock.chunk_x, bedrock.chunk_z, bedrock.sub_chunk_count), (2, -3, 9));
    }

    #[tokio::test]
    async fn with_erosion_chunks_are_not_stored() {
        let session = std::sync::Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        let handshake = bytes::Bytes::from_static(&[0, 0, 1, 0]);
        crate::erosion::receive(&session, handshake);
        assert!(session.erosion().is_active());
        let stone = state("stone", &[]).java_id();
        let packet = chunk(section(&[0, stone], &[((1, 3, 2), 1)]), vec![]);

        translate_chunk(&session, &Arc::default(), packet).unwrap();
        assert_eq!(session.chunk_cache().read().get_block_at(33, 67, -46), 0);
    }

    #[tokio::test]
    async fn a_chunk_that_ends_too_early_is_not_stored() {
        let session = GeyserSession::for_test().await;
        let mut packet = chunk(section(&[0, 1], &[((1, 3, 2), 1)]), vec![]);
        packet.chunk_data.pop();
        assert!(translate_chunk(&session, &Arc::default(), packet).is_err());
        assert!(session.chunk_cache().read().is_empty());
    }

    #[tokio::test]
    async fn a_height_that_no_chunk_has_needs_no_memory() {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        // Shifted these are -1 and 134217727 sections
        for height in [-16, 2147483632] {
            session.chunk_cache().write().set_height_y(height);
            JavaLevelChunkWithLightTranslator.translate(&session, chunk(section(&[0, 1], &[((1, 3, 2), 1)]), vec![]));
            assert!(session.take_sent::<LevelChunkPacket>().is_empty());
        }
        session.chunk_cache().write().set_height_y(384);
        JavaLevelChunkWithLightTranslator.translate(&session, chunk(section(&[0, 1], &[((1, 3, 2), 1)]), vec![]));
        assert_eq!(session.take_sent::<LevelChunkPacket>().len(), 1);
    }

    #[tokio::test]
    async fn block_entities_need_the_right_block() {
        let session = GeyserSession::for_test().await;
        let chest = state("chest", &[]).java_id();
        let entity = |x| BlockEntityInfo {
            x,
            z: 0,
            y: 64,
            block_entity_type: Some(BlockEntityType::Chest),
            nbt: None,
        };
        let packet = chunk(section(&[0, chest], &[((1, 0, 0), 1)]), vec![entity(1), entity(2)]);

        let bedrock = translate_chunk(&session, &Arc::default(), packet).unwrap();

        // The tags are at the end
        let ends = (0..bedrock.data.len()).rev().filter(|index| bedrock.data[*index] == 10);
        let tag = ends.map(|index| tags(&bedrock.data[index..])).next().unwrap();
        assert_eq!(tag.iter().map(summary).collect::<Vec<_>>(), [("Chest".into(), [33, 64, -48])]);
    }

    #[tokio::test]
    async fn the_texts_of_a_chunk_are_limited_together() {
        use std::collections::HashMap;

        use crate::translator::text_budget::growing_text;

        let session = GeyserSession::for_test().await;
        let command_block = state("command_block", &[]).java_id();
        let text = growing_text(2).to_string();
        let text = geyserite_protocol_java::data::NbtComponentSerializer::json_component_to_tag(&text);
        let mut nbt = HashMap::from([("CustomName".to_string(), text)]);
        // Without these the server hides what is in the block
        nbt.extend(["auto", "powered", "conditionMet", "TrackOutput"].map(|key| (key.to_string(), nbtx::Value::Byte(0))));
        let nbt = nbtx::Value::Compound(nbt);
        let entity = |x, z| BlockEntityInfo {
            x,
            z,
            y: 64,
            block_entity_type: Some(BlockEntityType::CommandBlock),
            nbt: Some(nbt.clone()),
        };
        let size = |count| {
            let positions = (0..count).map(|index| (index % 16, index / 16));
            let blocks: Vec<_> = positions.clone().map(|(x, z)| ((x, 0, z), 1)).collect();
            let entities = positions.map(|(x, z)| entity(x as u8, z as u8)).collect();
            let packet = chunk(section(&[0, command_block], &blocks), entities);
            // The second time it is known already, and the texts are translated again for this player
            let mappings = Arc::default();
            let sizes = [(); 2].map(|()| translate_chunk(&session, &mappings, packet.clone()).unwrap().data.len());
            assert_eq!(Arc::strong_count(&mappings), 2, "it wasn't known");
            assert_eq!(sizes[0], sizes[1]);
            sizes[0]
        };
        let (one, hundred) = (size(1), size(100));
        assert!((100_000..2_000_000).contains(&hundred) && one * 100 > 2_000_000, "{one} and {hundred}");
    }

    #[tokio::test]
    async fn a_chunk_has_the_custom_biomes_of_the_session() {
        let session = GeyserSession::for_test().await;
        session.java_registry_cache().set_for_test(&[(
            "minecraft:worldgen/biome",
            &[("test:biome", Some(nbtx::Value::Compound(Default::default())))],
        )]);
        let custom_biomes = custom_biomes(&[("test:biome", "test:bedrock_biome")]);
        let registries = session.java_registries();
        assert!(session.custom_biome_cache().update(&custom_biomes, &registries.registry(JavaRegistries::BIOME)));

        let packet = chunk(vec![0; 8], vec![]);
        let bedrock = translate_chunk(&session, &Arc::default(), packet).unwrap();

        // Without blocks there are only the biomes, one for each section, and the border blocks
        let mut biome = BytesMut::new();
        BlockStorage::with_version(30000, BitArrayVersion::V0).write_to_network(&mut biome);
        assert_eq!(bedrock.sub_chunk_count, 0);
        assert_eq!(bedrock.data, [biome.repeat(24), vec![0]].concat());
    }

    #[tokio::test]
    async fn a_defined_head_is_put_into_its_section() {
        let session = session_with_defined_head("d5d5cafe").await;
        let head = state("player_head", &[("rotation", "6")]).java_id();
        let profile = serde_json::json!({ "profile": { "properties": [
            { "name": "textures", "value": textures_property("d5d5cafe") }
        ] } });
        let block_entity = BlockEntityInfo {
            x: 3,
            z: 5,
            y: 69,
            block_entity_type: Some(BlockEntityType::Skull),
            nbt: Some(serde_json::from_value(profile).unwrap()),
        };
        // Only one of the two has a skin
        let heads = section(&[0, head], &[((3, 5, 5), 1), ((4, 5, 5), 1)]);
        let packet = chunk(heads, vec![block_entity]);

        let bedrock = translate_chunk(&session, &Arc::default(), packet).unwrap();

        let defined = defined_head(&session, "d5d5cafe", 6);
        assert_eq!(session.skull_cache().read().defined_block((35, 69, -43)), Some(defined));
        // Eight empty sections are below the one with the heads
        assert_eq!(bedrock.sub_chunk_count, 9);
        let mut empty = BytesMut::new();
        GeyserChunkSection::with_storage(Vec::new(), 0).write_to_network(&mut empty);
        let section = &bedrock.data[empty.len() * 8..];
        // One layer with two bits per block, 16 of them in each word
        assert_eq!(section[..4], [9, 1, 4, 2 << 1 | 1]);
        let blocks = &section[4..][..BLOCK_STORAGE_SIZE / 4];
        let block = |x: usize| {
            let position = x << 8 | 5 << 4 | 5;
            blocks[position / 4] >> (position % 4 * 2) & 0b11
        };
        assert_eq!([block(3), block(4), block(5)], [2, 1, 0]);
        // The size, air, the block of all heads and the one with the skin, as signed varints
        let palette = &section[4 + blocks.len()..];
        let mut expected = BytesMut::from(&[3 << 1, 0, 0][..]);
        write_varint(&mut expected, (defined << 1) as i32);
        assert_eq!(palette[..expected.len()], expected);
    }

    /// The tags of a section at y 80, in a chunk that starts at 160, 64
    fn bedrock_only_tags(blocks: &DataPalette) -> Vec<Compound> {
        let mappings = BlockMappings::default();
        let mut block_entities =
            BlockEntities { mappings: &mappings, chunk: (160, 64), data: BytesMut::new() };
        translate_blocks(&mappings, blocks, 5, &mut block_entities);
        tags(&block_entities.data)
    }

    #[test]
    fn some_blocks_are_only_block_entities_in_bedrock() {
        let mut blocks = DataPalette::create_for_block_state(0, JavaBlock::total_states());
        assert!(bedrock_only_tags(&blocks).is_empty());

        blocks.set(1, 0, 0, state("water_cauldron", &[]).java_id());
        blocks.set(2, 0, 0, state("lectern", &[("has_book", "true")]).java_id());
        blocks.set(3, 2, 1, state("black_bed", &[]).java_id());
        let expected = [
            ("Cauldron".to_string(), [161, 80, 64]),
            ("Lectern".to_string(), [162, 80, 64]),
            ("Bed".to_string(), [163, 82, 65]),
        ];
        let tags = bedrock_only_tags(&blocks);
        assert_eq!(tags.iter().map(summary).collect::<Vec<_>>(), expected);
        assert_eq!(tags[2]["color"], nbtx::Value::Byte(15));

        // So many different blocks that there is no palette anymore
        for i in 0..512 {
            blocks.set(i & 0xF, 8 + (i >> 8), (i >> 4) & 0xF, 1 + i as i32);
        }
        assert_eq!(*blocks.palette(), Palette::Global);
        assert_eq!(bedrock_only_tags(&blocks).iter().map(summary).collect::<Vec<_>>()[..3], expected);
    }

    #[test]
    fn blocks_keep_their_position() {
        let mappings = BlockMappings::default();
        let mut block_entities =
            BlockEntities { mappings: &mappings, chunk: (0, 0), data: BytesMut::new() };
        let mut blocks = DataPalette::create_for_block_state(0, JavaBlock::total_states());
        blocks.set(1, 3, 2, 1);
        let layers = translate_blocks(&mappings, &blocks, 0, &mut block_entities);
        assert_eq!(layers.len(), 1);
        let set: Vec<_> =
            (0..BLOCK_STORAGE_SIZE).filter(|xzy| layers[0].bit_array().get(*xzy) != 0).collect();
        assert_eq!(set, [(1 << 8) | (2 << 4) | 3]);
    }

    /// Goes through the blocks one after the other, as Java does
    fn translate_slowly(mappings: &BlockMappings, blocks: &DataPalette) -> Vec<BlockStorage> {
        let air = mappings.bedrock_air.runtime_id;
        let bits = |palette: &[i32]| (usize::BITS - palette.len().leading_zeros()) as u8;
        let (mut layers, waterlogged) = match blocks.palette() {
            Palette::List(states) => {
                let palette = states.iter().map(|id| mappings.get_bedrock_block_id(*id)).collect();
                let version = BitArrayVersion::for_bits_ceil(bits(states)).unwrap();
                let blocks = BlockStorage::from_parts(version.create_array(BLOCK_STORAGE_SIZE), palette);
                let water = BitArrayVersion::V1.create_array(BLOCK_STORAGE_SIZE);
                let water = BlockStorage::from_parts(water, vec![air, mappings.bedrock_water_id]);
                (vec![blocks, water], states.iter().any(|id| is_waterlogged(*id)))
            }
            _ => (vec![BlockStorage::new(air), BlockStorage::new(air)], true),
        };
        for xzy in 0..BLOCK_STORAGE_SIZE {
            // In Java's order, as that is the one of the palette
            let yzx = xzy;
            let xzy = index_xzy_to_yzx(yzx);
            let java_id = blocks.get(yzx & 0xF, yzx >> 8, (yzx >> 4) & 0xF);
            match blocks.palette() {
                // The same block can be there twice
                Palette::List(states) => {
                    let id = states.iter().position(|state| *state == java_id).unwrap();
                    layers[0].bit_array_mut().set(xzy, id as u32);
                }
                _ => layers[0].set_full_block(xzy, mappings.get_bedrock_block_id(java_id)),
            }
            if is_waterlogged(java_id) {
                layers[1].set_full_block(xzy, mappings.bedrock_water_id);
            }
        }
        layers.truncate(if waterlogged { 2 } else { 1 });
        layers
    }

    #[test]
    fn sections_of_every_size_are_the_same_as_block_by_block() {
        let water = state("oak_slab", &[("type", "bottom"), ("waterlogged", "true")]).java_id();

        // Some blocks look the same in Bedrock, and air is not the first one
        let overrides = (0..JavaBlock::total_states() as i32).map(|id| (id, 9 + id / 2));
        let mut mappings = BlockMappings::default().with_overrides(overrides);
        mappings.bedrock_air.runtime_id = 9;
        mappings.bedrock_water_id = 5;
        for size in [2, 3, 4, 9, 16, 17, 33, 100, 256, 257, 600, 2000] {
            for with_water in [false, true] {
                let mut blocks = DataPalette::create_for_block_state(0, JavaBlock::total_states());
                for yzx in 0..BLOCK_STORAGE_SIZE {
                    let index = (yzx as u32).wrapping_mul(0x9E37_79B9) as usize >> 8;
                    let java_id = match index % size {
                        1 if with_water => water,
                        other => 1 + other as i32,
                    };
                    blocks.set(yzx & 0xF, yzx >> 8, (yzx >> 4) & 0xF, java_id);
                }
                let mut block_entities =
                    BlockEntities { mappings: &mappings, chunk: (0, 0), data: BytesMut::new() };
                let written = |layers: Vec<BlockStorage>| {
                    let mut data = BytesMut::new();
                    GeyserChunkSection::with_storage(layers, 0).write_to_network(&mut data);
                    data
                };
                let layers = written(translate_blocks(&mappings, &blocks, 0, &mut block_entities));
                assert!(layers == written(translate_slowly(&mappings, &blocks)), "{size} {with_water}");
            }
        }
    }

    #[test]
    fn palettes_that_java_would_not_write_are_translated_as_they_are() {
        let bed = state("black_bed", &[]).java_id();
        let mappings = BlockMappings::default().with_overrides([(1, 50), (2, 60), (bed, 70)]);
        let mut storage = BitStorage::new(4, BLOCK_STORAGE_SIZE);
        // One state twice, an index that is not in the palette, and a block entity
        for (yzx, id) in [(0, 1), (1, 2), (2, 3), (3, 9), (0x123, 4)] {
            storage.set(yzx, id);
        }
        let palette = Palette::List(vec![1, 2, 1, 2, bed]);
        let palette_type = geyserite_protocol_java::data::PaletteType::BlockState;
        let blocks = DataPalette::new(palette, Some(storage), palette_type, JavaBlock::total_states());

        let mut block_entities = BlockEntities { mappings: &mappings, chunk: (160, 64), data: BytesMut::new() };
        let layers = translate_blocks(&mappings, &blocks, 5, &mut block_entities);

        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].palette(), [50, 60, 50, 60, 70]);
        let index = |yzx| layers[0].bit_array().get(index_yzx_to_xzy(yzx));
        assert_eq!([0, 1, 2, 3, 4, 0x123].map(index), [1, 2, 3, 0, 0, 4]);
        let tags: Vec<_> = tags(&block_entities.data).iter().map(summary).collect();
        assert_eq!(tags, [("Bed".to_string(), [163, 81, 66])]);
    }

    /// The tags at the end apart from the rest, as their entries are in no fixed order
    fn split(data: &[u8]) -> (&[u8], Vec<Compound>) {
        let tags_from = |mut rest: &[u8]| {
            let mut tags = Vec::new();
            while !rest.is_empty() {
                match nbtx::from_net_bytes(&mut rest) {
                    Ok(nbtx::Value::Compound(tag)) if tag.contains_key("id") => tags.push(tag),
                    _ => return None,
                }
            }
            Some(tags)
        };
        let ends = (0..data.len()).filter(|index| data[*index] == 10);
        ends.filter_map(|end| Some((&data[..end], tags_from(&data[end..])?))).next().expect("tags at the end")
    }

    fn chest_and_bed(x: u8) -> ClientboundLevelChunkWithLightPacket {
        let palette = [0, state("chest", &[]).java_id(), state("black_bed", &[]).java_id()];
        let chest = BlockEntityInfo { x, z: 0, y: 64, block_entity_type: Some(BlockEntityType::Chest), nbt: None };
        chunk(section(&palette, &[((1, 0, 0), 1), ((2, 0, 0), 1), ((3, 3, 3), 2)]), vec![chest])
    }

    #[tokio::test]
    async fn who_gets_a_known_chunk_sees_the_same() {
        let mappings = Arc::new(BlockMappings::default());
        let packets = [chest_and_bed(1), chest_and_bed(2)];
        let mut translated = Vec::new();
        for packet in &packets {
            let first = GeyserSession::for_test().await;
            // With mappings of its own, so that it doesn't know the chunk
            let alone = translate_chunk(&first, &Arc::default(), packet.clone()).unwrap();
            let second = GeyserSession::for_test().await;
            let shared = translate_chunk(&second, &mappings, packet.clone()).unwrap();
            assert_eq!(split(&shared.data), split(&alone.data));
            assert_eq!(shared.sub_chunk_count, alone.sub_chunk_count);
            // Its own block entities, and the blocks are stored
            let block = |session: &GeyserSession, x, y, z| session.chunk_cache().read().get_block_at(x, y, z);
            for (x, y, z) in [(33, 64, -48), (34, 64, -48), (35, 67, -45), (36, 64, -48)] {
                assert_eq!(block(&first, x, y, z), block(&second, x, y, z));
            }
            translated.push(shared);
        }
        // One is remembered, although they were not the same because of the chests
        assert_eq!(Arc::strong_count(&mappings), 2);
        let chests = translated.iter().map(|chunk| split(&chunk.data).1.iter().map(summary).collect::<Vec<_>>());
        let expected = [33, 34].map(|x| vec![("Bed".into(), [35, 67, -45]), ("Chest".into(), [x, 64, -48])]);
        assert_eq!(chests.collect::<Vec<_>>(), expected);
    }

    #[tokio::test]
    async fn chunks_with_heads_belong_to_one_player() {
        let session = GeyserSession::for_test().await;
        let head = state("player_head", &[]).java_id();
        let entity = BlockEntityInfo { x: 1, z: 0, y: 64, block_entity_type: Some(BlockEntityType::Skull), nbt: None };
        let mappings = Arc::new(BlockMappings::default());
        let packet = chunk(section(&[0, head], &[((1, 0, 0), 1)]), vec![entity]);
        translate_chunk(&session, &mappings, packet).unwrap();
        assert_eq!(Arc::strong_count(&mappings), 1);
    }

    #[tokio::test]
    async fn another_dimension_is_another_chunk() {
        let mappings = Arc::new(BlockMappings::default());
        let session = GeyserSession::for_test().await;
        let first = translate_chunk(&session, &mappings, chest_and_bed(1)).unwrap();
        // The same bytes, but 4 sections lower
        session.chunk_cache().write().set_min_y(-128);
        let lower = translate_chunk(&session, &mappings, chest_and_bed(1)).unwrap();
        assert_ne!(split(&first.data), split(&lower.data));
        assert_eq!(Arc::strong_count(&mappings), 3);
    }

    #[tokio::test]
    async fn sections_are_unpacked_once_for_all_block_entities() {
        use crate::level::chunk::packed_chunk::TIMES_UNPACKED;

        let chest = state("chest", &[]).java_id();
        let filled: Vec<_> = (0..100).map(|index| ((index % 16, 0, index / 16), 1)).collect();
        let mut packet = chunk(section(&[0, chest], &filled), vec![]);
        let air = [0, 0, 0, 0, 0, 0, 0, 0].to_vec();
        // The sections at y 64 and 96
        let is_filled = |y| y == 4 || y == 6;
        let sections = (-4..20).flat_map(|y| if is_filled(y) { section(&[0, chest], &filled) } else { air.clone() });
        packet.chunk_data = sections.collect();
        let entity = |index: u8, y| {
            BlockEntityInfo { x: index % 16, z: index / 16, y, block_entity_type: Some(BlockEntityType::Chest), nbt: None }
        };
        // One after the other in turns, and some where no block is
        packet.block_entities = (0..100).flat_map(|index| [64, 96, 80, 5000].map(|y| entity(index, y))).collect();

        let mappings = Arc::new(BlockMappings::default());
        let session = GeyserSession::for_test().await;
        let first = translate_chunk(&session, &mappings, packet.clone()).unwrap();
        let before = TIMES_UNPACKED.get();
        let second = translate_chunk(&GeyserSession::for_test().await, &mappings, packet).unwrap();
        assert_eq!(TIMES_UNPACKED.get() - before, 2);
        assert_eq!(Arc::strong_count(&mappings), 2, "it wasn't known");
        assert_eq!(split(&first.data), split(&second.data));
        assert_eq!(split(&second.data).1.len(), 200);
    }

    #[tokio::test]
    async fn a_lost_chunk_comes_back_for_everybody() {
        let mappings = Arc::new(BlockMappings::default());
        let bed = state("black_bed", &[]).java_id();
        // Only this test has it, as the others need theirs
        let packet = chunk(section(&[0, bed, 4321], &[((3, 3, 3), 1), ((9, 9, 9), 2)]), vec![]);
        let block = |session: &GeyserSession| session.chunk_cache().read().get_block_at(41, 73, -39);
        let (first, second) = (GeyserSession::for_test().await, GeyserSession::for_test().await);
        translate_chunk(&first, &mappings, packet.clone()).unwrap();
        let packed = TRANSLATED.lock().packed_with(&mappings);
        packed[0].lose();
        assert_eq!(block(&first), 0);

        translate_chunk(&second, &mappings, packet).unwrap();
        // Its player remembers the air until they stop reading the section
        (0..2).for_each(|_| first.chunk_cache().read().forget_unread_sections());
        assert_eq!([block(&first), block(&second)], [4321, 4321]);
        // The one in the table is good again
        assert_eq!(TRANSLATED.lock().packed_with(&mappings), packed);
        assert!(!packed[0].is_lost());
    }
}
