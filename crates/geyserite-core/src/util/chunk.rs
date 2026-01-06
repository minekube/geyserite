//! Chunk utility functions
//!
//! Ported from: org/geysermc/geyser/util/ChunkUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/ChunkUtils.java

use bytes::BytesMut;
use once_cell::sync::Lazy;

use crate::session::GeyserSession;

use crate::level::chunk::bitarray::BitArrayVersion;
use crate::level::chunk::{BlockStorage, GeyserChunkSection, BLOCK_STORAGE_SIZE};

/// Empty block storage array (no layers)
pub static EMPTY_BLOCK_STORAGE: Lazy<Vec<BlockStorage>> = Lazy::new(Vec::new);

/// Empty biome data (singleton palette with runtime ID 0)
pub static EMPTY_BIOME_DATA: Lazy<Vec<u8>> = Lazy::new(|| {
    let storage = BlockStorage::with_version(0, BitArrayVersion::V0);
    let mut buf = BytesMut::new();
    storage.write_to_network(&mut buf);
    buf.to_vec()
});

/// Empty chunk section size in bytes
pub static EMPTY_CHUNK_SECTION_SIZE: Lazy<usize> = Lazy::new(|| {
    // Empty section = version + 0 storage layers + sub_chunk_index
    // with_storage(vec![], 0) creates a section with no block storage layers
    let section = GeyserChunkSection::with_storage(vec![], 0);
    let mut buf = BytesMut::new();
    section.write_to_network(&mut buf);
    buf.len()
});

/// Convert YZX index to XZY index (Java → Bedrock coordinate order)
///
/// Java uses YZX ordering, Bedrock uses XZY ordering for block storage.
#[inline]
pub fn index_yzx_to_xzy(yzx: usize) -> usize {
    // yzx format: y*256 + z*16 + x
    // xzy format: x*256 + z*16 + y
    // Extract: y = yzx >> 8, z = (yzx >> 4) & 0xF, x = yzx & 0xF
    // Result: (x << 8) | (z << 4) | y
    (yzx >> 8) | (yzx & 0x0F0) | ((yzx & 0x00F) << 8)
}

/// Convert XZY index to YZX index (Bedrock → Java coordinate order)
#[inline]
pub fn index_xzy_to_yzx(xzy: usize) -> usize {
    // xzy format: x*256 + z*16 + y
    // yzx format: y*256 + z*16 + x
    (xzy >> 8) | (xzy & 0x0F0) | ((xzy & 0x00F) << 8)
}

/// Calculate block position index in Bedrock format (XZY)
///
/// Bedrock chunk sections use (x << 8) | (z << 4) | y
#[inline]
pub fn block_position(x: usize, y: usize, z: usize) -> usize {
    (x << 8) | (z << 4) | y
}

/// Calculate block position in Java format (YZX)
#[inline]
pub fn block_position_yzx(x: usize, y: usize, z: usize) -> usize {
    (y << 8) | (z << 4) | x
}

/// Convert Java render distance to Bedrock render distance
///
/// Bedrock uses circular chunk loading, Java uses square.
pub fn square_to_circle(render_distance: i32) -> i32 {
    ((render_distance + 1) as f64 * std::f64::consts::SQRT_2).ceil() as i32
}

/// Get the section Y index from a world Y coordinate
#[inline]
pub fn section_y(y: i32) -> i32 {
    y >> 4
}

/// Get the local Y coordinate within a section
#[inline]
pub fn local_y(y: i32) -> usize {
    (y & 0xF) as usize
}

/// Update chunk position and send NetworkChunkPublisherUpdatePacket if needed
///
/// This should be called whenever the player position changes to ensure
/// the Bedrock client has the correct chunk loading center.
///
/// Based on Java's ChunkUtils.updateChunkPosition()
pub fn update_chunk_position(session: &GeyserSession, x: i32, y: i32, z: i32) {
    let new_chunk_x = x >> 4;
    let new_chunk_z = z >> 4;
    let new_chunk_pos = (new_chunk_x, new_chunk_z);

    let last_pos = session.last_chunk_position();

    // Only send update if chunk position changed
    if last_pos.map_or(true, |pos| pos != new_chunk_pos) {
        use bedrockrs_proto::v786::packets::NetworkChunkPublisherUpdatePacket;
        use bedrockrs_proto::v786::types::BlockPos;
        use bedrockrs_proto::v786::GamePackets;

        // Calculate radius in blocks (render distance in chunks * 16 blocks per chunk)
        // Mitigates chunks not loading on 1.17.1 Paper and 1.19.3 Fabric. As of Bedrock 1.19.60.
        // https://github.com/GeyserMC/Geyser/issues/3490
        let radius = (square_to_circle(session.server_render_distance()) << 4) as u32;

        let packet = NetworkChunkPublisherUpdatePacket {
            new_view_position: BlockPos { x, y, z },
            new_view_radius: radius,
            server_built_chunks_size: 0,
            server_built_chunks_list: Vec::new(),
        };

        session.send_upstream_packet(GamePackets::NetworkChunkPublisherUpdate(packet));
        session.set_last_chunk_position(Some(new_chunk_pos));

        tracing::trace!("Updated chunk position to ({}, {}), radius={}", new_chunk_x, new_chunk_z, radius);
    }
}

/// Send an empty chunk to the Bedrock client
///
/// This is used for unloading chunks or when switching dimensions.
///
/// Based on Java's ChunkUtils.sendEmptyChunk()
pub fn send_empty_chunk(session: &GeyserSession, chunk_x: i32, chunk_z: i32, force_update: bool) {
    use bedrockrs_proto::v786::packets::LevelChunkPacket;
    use bedrockrs_proto::v786::GamePackets;

    // Get dimension info - for now use overworld defaults
    // TODO: Get actual dimension from session.bedrock_dimension()
    let dimension_id = 0; // Overworld
    let dimension_height = 384; // Overworld height
    let bedrock_sub_chunk_count = dimension_height >> 4; // 24 for overworld

    // Build empty chunk data:
    // - First: biome data for first sub-chunk
    // - Rest: special empty sub-chunk markers (127 << 1 | 1 = 255)
    // - Border blocks: 0 (edu edition only)
    let mut data = Vec::with_capacity(EMPTY_BIOME_DATA.len() + bedrock_sub_chunk_count);

    // Write biome data for first sub-chunk
    data.extend_from_slice(&EMPTY_BIOME_DATA);

    // Write empty sub-chunk markers for remaining sub-chunks
    // The marker 255 (0xFF) = (127 << 1) | 1 indicates an empty sub-chunk
    for _ in 1..bedrock_sub_chunk_count {
        data.push(0xFF); // (127 << 1) | 1
    }

    // Write border blocks count (0 for non-edu edition)
    data.push(0);

    let packet = LevelChunkPacket::new(
        chunk_x,
        chunk_z,
        dimension_id,
        0, // sub_chunk_count = 0 for empty chunks
        data,
    );

    session.send_upstream_packet(GamePackets::LevelChunk(packet));

    // If force_update is true, send a block update to force client refresh
    if force_update {
        use bedrockrs_proto::v786::packets::UpdateBlockPacket;
        use bedrockrs_proto::v786::types::NetworkBlockPosition;

        // Block update flags (bitmask):
        // NEIGHBORS = 1, NETWORK = 2, NO_GRAPHIC = 4, UNUSED = 8, PRIORITY = 16
        const FLAG_NETWORK: u32 = 2;

        // Send a stone block at chunk center to force update
        let block_packet = UpdateBlockPacket {
            block_position: NetworkBlockPosition {
                x: chunk_x << 4,
                y: 80,
                z: chunk_z << 4,
            },
            block_runtime_id: 1, // Stone block (should use mapping)
            flags: FLAG_NETWORK,
            layer: 0,
        };
        session.send_upstream_packet(GamePackets::UpdateBlock(block_packet));
    }

    tracing::trace!("Sent empty chunk at ({}, {})", chunk_x, chunk_z);
}

/// Send empty chunks in a radius around a position
///
/// This is used when switching dimensions or entering configuration state.
///
/// Based on Java's ChunkUtils.sendEmptyChunks()
pub fn send_empty_chunks(session: &GeyserSession, position_x: i32, position_z: i32, radius: i32, force_update: bool) {
    let chunk_x = position_x >> 4;
    let chunk_z = position_z >> 4;

    for x in (chunk_x - radius)..=(chunk_x + radius) {
        for z in (chunk_z - radius)..=(chunk_z + radius) {
            send_empty_chunk(session, x, z, force_update);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_index_conversion() {
        // Test corner cases
        assert_eq!(index_yzx_to_xzy(0), 0); // (0,0,0)
        assert_eq!(index_xzy_to_yzx(0), 0);

        // Position (1, 2, 3) in YZX = 2*256 + 3*16 + 1 = 561
        // Position (1, 2, 3) in XZY = 1*256 + 3*16 + 2 = 306
        let yzx = (2 << 8) | (3 << 4) | 1; // y=2, z=3, x=1
        let xzy = (1 << 8) | (3 << 4) | 2; // x=1, z=3, y=2
        assert_eq!(index_yzx_to_xzy(yzx), xzy);
        assert_eq!(index_xzy_to_yzx(xzy), yzx);
    }

    #[test]
    fn test_block_position() {
        // Test Bedrock format
        assert_eq!(block_position(0, 0, 0), 0);
        assert_eq!(block_position(1, 2, 3), (1 << 8) | (3 << 4) | 2);

        // Test Java format
        assert_eq!(block_position_yzx(0, 0, 0), 0);
        assert_eq!(block_position_yzx(1, 2, 3), (2 << 8) | (3 << 4) | 1);
    }

    #[test]
    fn test_square_to_circle() {
        assert_eq!(square_to_circle(8), 13); // 9 * sqrt(2) ≈ 12.7
        assert_eq!(square_to_circle(12), 19); // 13 * sqrt(2) ≈ 18.4
    }

    #[test]
    fn test_empty_biome_data() {
        assert!(!EMPTY_BIOME_DATA.is_empty());
    }
}
