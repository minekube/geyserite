//! Erosion packet handler types
//!
//! Ported from: org/geysermc/geyser/erosion/AbstractGeyserboundPacketHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/erosion/AbstractGeyserboundPacketHandler.java
//!
//! Erosion is Geyser's system for communicating with the backend Java server
//! for block-related operations that require server-side data.

/// Geyser-bound packet types from erosion
#[derive(Debug, Clone)]
pub enum GeyserboundPacket {
    /// Batch block ID response
    BatchBlockId(BatchBlockIdPacket),
    /// Block entity data response
    BlockEntity(BlockEntityPacket),
    /// Single block ID response
    BlockId(BlockIdPacket),
    /// Block lookup failure
    BlockLookupFail(BlockLookupFailPacket),
    /// Block placement confirmation
    BlockPlace(BlockPlacePacket),
    /// Piston event
    PistonEvent(PistonEventPacket),
    /// Pick block response
    PickBlock(PickBlockPacket),
}

/// Batch block ID packet
#[derive(Debug, Clone)]
pub struct BatchBlockIdPacket {
    /// Block IDs by position
    pub blocks: Vec<(i32, i32, i32, i32)>,
}

/// Block entity packet
#[derive(Debug, Clone)]
pub struct BlockEntityPacket {
    /// Position
    pub position: (i32, i32, i32),
    /// Block entity NBT data (serialized)
    pub nbt_data: Vec<u8>,
}

/// Block ID packet
#[derive(Debug, Clone)]
pub struct BlockIdPacket {
    /// Position
    pub position: (i32, i32, i32),
    /// Block ID
    pub block_id: i32,
}

/// Block lookup fail packet
#[derive(Debug, Clone)]
pub struct BlockLookupFailPacket {
    /// Position that failed
    pub position: (i32, i32, i32),
}

/// Block place packet
#[derive(Debug, Clone)]
pub struct BlockPlacePacket {
    /// Position
    pub position: (i32, i32, i32),
    /// Block ID placed
    pub block_id: i32,
}

/// Piston event packet
#[derive(Debug, Clone)]
pub struct PistonEventPacket {
    /// Piston position
    pub position: (i32, i32, i32),
    /// Whether extending
    pub extending: bool,
    /// Sticky piston
    pub sticky: bool,
}

/// Pick block packet
#[derive(Debug, Clone)]
pub struct PickBlockPacket {
    /// Position
    pub position: (i32, i32, i32),
    /// Block ID
    pub block_id: i32,
}

/// Geyser-bound packet handler trait
///
/// Ported from: org/geysermc/geyser/erosion/AbstractGeyserboundPacketHandler.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/erosion/AbstractGeyserboundPacketHandler.java
pub trait GeyserboundPacketHandler: Send + Sync {
    /// Handle batch block ID packet
    fn handle_batch_block_id(&mut self, packet: BatchBlockIdPacket);

    /// Handle block entity packet
    fn handle_block_entity(&mut self, packet: BlockEntityPacket);

    /// Handle block ID packet
    fn handle_block_id(&mut self, packet: BlockIdPacket);

    /// Handle block lookup fail packet
    fn handle_block_lookup_fail(&mut self, packet: BlockLookupFailPacket);

    /// Handle block place packet
    fn handle_block_place(&mut self, packet: BlockPlacePacket);

    /// Handle piston event packet
    fn handle_piston_event(&mut self, packet: PistonEventPacket);

    /// Handle pick block packet
    fn handle_pick_block(&mut self, packet: PickBlockPacket);

    /// Is this handler actually listening?
    fn is_active(&self) -> bool;

    /// Close the handler
    fn close(&mut self);
}

/// Abstract base handler that logs illegal packets
///
/// Ported from: org/geysermc/geyser/erosion/AbstractGeyserboundPacketHandler.java
#[derive(Debug)]
pub struct AbstractGeyserboundPacketHandler {
    active: bool,
}

impl AbstractGeyserboundPacketHandler {
    /// Create a new inactive handler
    pub fn new_inactive() -> Self {
        Self { active: false }
    }

    /// Log an illegal packet warning
    fn illegal_packet(&self, packet: &GeyserboundPacket) {
        tracing::warn!("Illegal packet sent from backend server: {:?}", packet);
    }
}

impl GeyserboundPacketHandler for AbstractGeyserboundPacketHandler {
    fn handle_batch_block_id(&mut self, packet: BatchBlockIdPacket) {
        self.illegal_packet(&GeyserboundPacket::BatchBlockId(packet));
    }

    fn handle_block_entity(&mut self, packet: BlockEntityPacket) {
        self.illegal_packet(&GeyserboundPacket::BlockEntity(packet));
    }

    fn handle_block_id(&mut self, packet: BlockIdPacket) {
        self.illegal_packet(&GeyserboundPacket::BlockId(packet));
    }

    fn handle_block_lookup_fail(&mut self, packet: BlockLookupFailPacket) {
        self.illegal_packet(&GeyserboundPacket::BlockLookupFail(packet));
    }

    fn handle_block_place(&mut self, packet: BlockPlacePacket) {
        self.illegal_packet(&GeyserboundPacket::BlockPlace(packet));
    }

    fn handle_piston_event(&mut self, packet: PistonEventPacket) {
        self.illegal_packet(&GeyserboundPacket::PistonEvent(packet));
    }

    fn handle_pick_block(&mut self, packet: PickBlockPacket) {
        self.illegal_packet(&GeyserboundPacket::PickBlock(packet));
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn close(&mut self) {
        // No-op for base handler
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_inactive_handler() {
        let handler = AbstractGeyserboundPacketHandler::new_inactive();
        assert!(!handler.is_active());
    }

    #[test]
    fn test_packet_types() {
        let packet = BlockIdPacket {
            position: (0, 64, 0),
            block_id: 1,
        };
        assert_eq!(packet.block_id, 1);
    }
}
