//! Custom block definition event
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomBlocksEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomBlocksEvent.java

use crate::block::custom::{CustomBlockData, CustomBlockState, JavaBlockState};
use geyserite_api::event::Event;

/// Called on Geyser's startup when looking for custom blocks.
/// Custom blocks must be registered through this event.
///
/// This event will not be called if the "add-non-bedrock-items" setting is disabled
/// in the Geyser config.
pub trait GeyserDefineCustomBlocksEvent: Event {
    /// Registers the given CustomBlockData as a custom block
    ///
    /// # Arguments
    ///
    /// * `custom_block_data` - The custom block to register
    fn register(&mut self, custom_block_data: CustomBlockData);

    /// Registers the given CustomBlockState as an override for the given java state identifier
    ///
    /// Java state identifiers are listed at:
    /// <https://raw.githubusercontent.com/GeyserMC/mappings/master/blocks.json>
    ///
    /// # Arguments
    ///
    /// * `java_identifier` - The java state identifier to override
    /// * `custom_block_state` - The custom block state with which to override java state identifier
    fn register_override_by_identifier(
        &mut self,
        java_identifier: String,
        custom_block_state: CustomBlockState,
    );

    /// Registers the given CustomBlockData as an override for the given java item identifier
    ///
    /// # Arguments
    ///
    /// * `java_identifier` - The java item identifier to override
    /// * `custom_block_data` - The custom block data with which to override java item identifier
    fn register_item_override(&mut self, java_identifier: String, custom_block_data: CustomBlockData);

    /// Registers the given CustomBlockState as an override for the given JavaBlockState
    ///
    /// # Arguments
    ///
    /// * `java_block_state` - The java block state for the non-vanilla block
    /// * `custom_block_state` - The custom block state with which to override java state identifier
    fn register_override_by_state(
        &mut self,
        java_block_state: Box<dyn JavaBlockState>,
        custom_block_state: CustomBlockState,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::custom::{
        CustomBlockDataBuilder, JavaBlockStateBuilder, JavaBlockStateImpl,
    };

    // Mock implementation for testing
    struct MockDefineCustomBlocksEvent {
        registered_blocks: Vec<CustomBlockData>,
        identifier_overrides: Vec<(String, CustomBlockState)>,
        item_overrides: Vec<(String, CustomBlockData)>,
        state_overrides: Vec<(Box<dyn JavaBlockState>, CustomBlockState)>,
    }

    impl Event for MockDefineCustomBlocksEvent {}

    impl GeyserDefineCustomBlocksEvent for MockDefineCustomBlocksEvent {
        fn register(&mut self, custom_block_data: CustomBlockData) {
            self.registered_blocks.push(custom_block_data);
        }

        fn register_override_by_identifier(
            &mut self,
            java_identifier: String,
            custom_block_state: CustomBlockState,
        ) {
            self.identifier_overrides
                .push((java_identifier, custom_block_state));
        }

        fn register_item_override(
            &mut self,
            java_identifier: String,
            custom_block_data: CustomBlockData,
        ) {
            self.item_overrides.push((java_identifier, custom_block_data));
        }

        fn register_override_by_state(
            &mut self,
            java_block_state: Box<dyn JavaBlockState>,
            custom_block_state: CustomBlockState,
        ) {
            self.state_overrides
                .push((java_block_state, custom_block_state));
        }
    }

    #[test]
    fn test_register_custom_block() {
        let mut event = MockDefineCustomBlocksEvent {
            registered_blocks: vec![],
            identifier_overrides: vec![],
            item_overrides: vec![],
            state_overrides: vec![],
        };

        let block_data = CustomBlockDataBuilder::new()
            .name("test:custom_block".to_string())
            .build()
            .expect("Failed to build custom block data");

        event.register(block_data);

        assert_eq!(event.registered_blocks.len(), 1);
        assert_eq!(event.registered_blocks[0].name, "test:custom_block");
    }

    #[test]
    fn test_register_identifier_override() {
        let mut event = MockDefineCustomBlocksEvent {
            registered_blocks: vec![],
            identifier_overrides: vec![],
            item_overrides: vec![],
            state_overrides: vec![],
        };

        let block_state = CustomBlockState::new("test:override_state");
        event.register_override_by_identifier("minecraft:stone".to_string(), block_state);

        assert_eq!(event.identifier_overrides.len(), 1);
        assert_eq!(event.identifier_overrides[0].0, "minecraft:stone");
    }

    #[test]
    fn test_register_item_override() {
        let mut event = MockDefineCustomBlocksEvent {
            registered_blocks: vec![],
            identifier_overrides: vec![],
            item_overrides: vec![],
            state_overrides: vec![],
        };

        let block_data = CustomBlockDataBuilder::new()
            .name("test:override_item".to_string())
            .build()
            .expect("Failed to build custom block data");

        event.register_item_override("minecraft:diamond".to_string(), block_data);

        assert_eq!(event.item_overrides.len(), 1);
        assert_eq!(event.item_overrides[0].0, "minecraft:diamond");
    }

    #[test]
    fn test_register_state_override() {
        let mut event = MockDefineCustomBlocksEvent {
            registered_blocks: vec![],
            identifier_overrides: vec![],
            item_overrides: vec![],
            state_overrides: vec![],
        };

        let java_state: Box<dyn JavaBlockState> = Box::new(
            JavaBlockStateBuilder::new()
                .identifier("minecraft:custom")
                .java_id(100)
                .state_group_id(100)
                .build(),
        );

        let block_state = CustomBlockState::new("test:custom");
        event.register_override_by_state(java_state, block_state);

        assert_eq!(event.state_overrides.len(), 1);
    }

    #[test]
    fn test_multiple_registrations() {
        let mut event = MockDefineCustomBlocksEvent {
            registered_blocks: vec![],
            identifier_overrides: vec![],
            item_overrides: vec![],
            state_overrides: vec![],
        };

        // Register a custom block
        let block1 = CustomBlockDataBuilder::new()
            .name("test:block1".to_string())
            .build()
            .expect("Failed to build custom block data");
        event.register(block1);

        // Register an identifier override
        let state1 = CustomBlockState::new("test:dirt_override");
        event.register_override_by_identifier("minecraft:dirt".to_string(), state1);

        // Register an item override
        let block2 = CustomBlockDataBuilder::new()
            .name("test:block2".to_string())
            .build()
            .expect("Failed to build custom block data");
        event.register_item_override("minecraft:stick".to_string(), block2);

        assert_eq!(event.registered_blocks.len(), 1);
        assert_eq!(event.identifier_overrides.len(), 1);
        assert_eq!(event.item_overrides.len(), 1);
    }
}
