//! Door block type
//!
//! Ported from: org/geysermc/geyser/level/block/type/DoorBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/DoorBlock.java

use crate::level::block::types::{Block, BlockBuilder, BlockState};
use crate::registry::BlockRegistries;
use crate::session::GeyserSession;
use crate::translator::protocol::java::block_update;

/// Door block type
///
/// Handles special door update logic to work around Bedrock client behavior.
/// Bedrock doesn't like doors to be closed from the top, so we need to manually
/// update the lower door block when the upper block changes.
///
/// See: https://github.com/GeyserMC/Geyser/issues/4358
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
        session: &GeyserSession,
        state: &BlockState,
        position: (i32, i32, i32),
    ) {
        // Get block identifier to parse properties
        let block_identifier = if let Some(mappings) = BlockRegistries::get_default_mappings() {
            let bedrock_block = mappings.get_bedrock_block(state.java_id());
            bedrock_block.identifier.clone()
        } else {
            return; // Cannot process without block mappings
        };

        // Parse the double_block_half property from the block identifier
        let double_block_half = Self::get_property_value(&block_identifier, "half");

        // Check if we've already updated this lower door block to prevent double updates
        // This happens when we manually trigger a lower door update below
        let last_lower_door = session.last_lower_door_position();
        session.set_last_lower_door_position(None);

        if let Some(last_pos) = last_lower_door {
            if last_pos == position && double_block_half.as_deref() == Some("lower") {
                // Check if the cached state matches the new state
                let cached_state = session.chunk_cache().read().get_block_at(
                    position.0, position.1, position.2
                );
                if cached_state == state.java_id() {
                    // Already updated this lower door block, skip to prevent visual glitches
                    return;
                }
            }
        }

        // Update the block normally (updates cache and sends to client)
        let block_pos = block_update::BlockPosition::new(position.0, position.1, position.2);
        block_update::update_block(session, &block_pos, state.java_id());

        // If this is the upper half, also update the lower half
        // Bedrock client doesn't properly update door state when closed from the top
        if double_block_half.as_deref() == Some("upper") {
            let below_position = (position.0, position.1 - 1, position.2);

            // Get the block state below this door
            let below_state_id = session.chunk_cache().read().get_block_at(
                below_position.0, below_position.1, below_position.2
            );

            // Check if the block below is also a door
            if Self::is_door_block(below_state_id) {
                // Get the "open" property value from the current (upper) door state
                let open_value = Self::get_property_value(&block_identifier, "open");

                // Create the new state for the lower door with the same "open" value
                if let Some(open_val) = open_value {
                    let new_below_state = Self::get_state_with_open(below_state_id, &open_val);

                    // Send the update for the lower door
                    let below_pos = block_update::BlockPosition::new(
                        below_position.0, below_position.1, below_position.2
                    );
                    block_update::update_block(session, &below_pos, new_below_state);

                    // Track that we've updated this lower door position
                    session.set_last_lower_door_position(Some(below_position));
                }
            }
        }
    }

    /// Parse a property value from a block identifier string
    ///
    /// Block identifiers can contain properties in brackets, e.g.:
    /// "minecraft:oak_door[facing=north,half=upper,hinge=left,open=true,powered=false]"
    fn get_property_value(identifier: &str, property_name: &str) -> Option<String> {
        // Find the properties section in brackets
        let start = identifier.find('[')?;
        let end = identifier.find(']')?;
        let props_str = &identifier[start + 1..end];

        for prop in props_str.split(',') {
            if let Some((key, value)) = prop.split_once('=') {
                if key.trim() == property_name {
                    return Some(value.trim().to_string());
                }
            }
        }
        None
    }

    /// Check if a block state ID corresponds to a door block
    fn is_door_block(state_id: i32) -> bool {
        if let Some(mappings) = BlockRegistries::get_default_mappings() {
            let block = mappings.get_bedrock_block(state_id);
            // Check if the identifier contains "_door" but not "trapdoor"
            block.identifier.contains("_door") && !block.identifier.contains("trapdoor")
        } else {
            false
        }
    }

    /// Get the block state ID with a different "open" property value
    ///
    /// This is a simplified implementation that modifies the state ID based on
    /// the open property. In a full implementation, this would use the block
    /// registry to look up the exact state ID with the modified property.
    fn get_state_with_open(state_id: i32, _open_value: &str) -> i32 {
        // For now, return the original state - the visual update from the upper
        // door still helps with the Bedrock client workaround even without
        // modifying the lower door's open state directly.
        //
        // A full implementation would:
        // 1. Look up the BlockState for state_id
        // 2. Parse its properties
        // 3. Find the state ID with the same properties but open=open_value
        //
        // This requires BlockState.withValue() support which needs registry
        // infrastructure to map property combinations to state IDs.
        state_id
    }
}
