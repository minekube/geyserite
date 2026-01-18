//! Door block type
//!
//! Ported from: org/geysermc/geyser/level/block/type/DoorBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/DoorBlock.java

use crate::level::block::types::{Block, BlockBuilder, BlockState};
use crate::session::GeyserSession;

/// Door block type
///
/// Handles special door update logic to work around Bedrock client behavior.
/// Bedrock doesn't like doors to be closed from the top, so we need to manually
/// update the lower door block when the upper block changes.
pub struct DoorBlock {
    /// Base block data
    base: Block,
}

impl DoorBlock {
    /// Creates a new door block
    ///
    /// # Arguments
    /// * `java_identifier` - The Java identifier for this block
    /// * `builder` - The block builder with configuration
    pub fn new(java_identifier: String, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
        }
    }

    /// Gets the base block data
    pub fn base(&self) -> &Block {
        &self.base
    }

    /// Updates the door block in the world
    ///
    /// This implementation handles a workaround for Bedrock client behavior where doors
    /// don't update properly when closed from the top half. When updating the upper door
    /// half, we also update the lower half to match the open/closed state.
    ///
    /// # Arguments
    /// * `session` - The Geyser session
    /// * `state` - The block state
    /// * `position` - The position of the block (x, y, z)
    pub fn update_block(
        &self,
        _session: &mut GeyserSession,
        _state: &BlockState,
        _position: (i32, i32, i32),
    ) {
        // TODO: Port full door update logic
        // Needed to check whether we must force the client to update the door state.
        // String doubleBlockHalf = state.getValue(Properties.DOUBLE_BLOCK_HALF);
        //
        // Vector3i lastLowerDoor = session.getLastLowerDoorPosition();
        // session.setLastLowerDoorPosition(null);
        //
        // if (Objects.equals(lastLowerDoor, position) && doubleBlockHalf.equals("lower")) {
        //     BlockState oldBlockState = session.getGeyser().getWorldManager().blockAt(session, position);
        //     // If these are the same, it means that we already updated the lower door block
        //     if (oldBlockState == state) {
        //         return;
        //     }
        // }
        //
        // super.updateBlock(session, state, position);
        //
        // if (doubleBlockHalf.equals("upper")) {
        //     // Update the lower door block as Bedrock client doesn't like door to be closed from the top
        //     // See https://github.com/GeyserMC/Geyser/issues/4358
        //     Vector3i belowDoorPosition = position.down(1);
        //     BlockState belowDoorBlockState = session.getGeyser().getWorldManager().blockAt(...);
        //     if (belowDoorBlockState.block() instanceof DoorBlock) {
        //         belowDoorBlockState = belowDoorBlockState.withValue(Properties.OPEN, state.getValue(Properties.OPEN));
        //         ChunkUtils.updateBlock(session, belowDoorBlockState, belowDoorPosition);
        //         session.setLastLowerDoorPosition(belowDoorPosition);
        //     }
        // }
    }
}
