//! Lifecycle event for registering custom blocks.
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomBlocksEvent.java

use std::sync::Arc;

use crate::block::custom::nonvanilla::JavaBlockState;
use crate::block::custom::{CustomBlockData, CustomBlockState};
use crate::event::Event;

/// Registration service owned by the standalone custom-block registry populator.
pub trait CustomBlockDefinitionRegistrar: Send + Sync {
    fn register(&self, custom_block_data: Arc<dyn CustomBlockData>) -> Result<(), String>;
    fn register_override_by_identifier(
        &self,
        java_identifier: String,
        custom_block_state: Box<dyn CustomBlockState>,
    ) -> Result<(), String>;
    fn register_item_override(
        &self,
        java_identifier: String,
        custom_block_data: Arc<dyn CustomBlockData>,
    ) -> Result<(), String>;
    fn register_override_by_state(
        &self,
        java_block_state: Box<dyn JavaBlockState>,
        custom_block_state: Box<dyn CustomBlockState>,
    ) -> Result<(), String>;
}

/// Called on Geyser's startup when looking for custom blocks. Custom blocks must be registered
/// through this event.
///
/// This event will not be called if the "add-non-bedrock-items" setting is disabled in the
/// Geyser config.
pub struct GeyserDefineCustomBlocksEvent {
    registrar: Arc<dyn CustomBlockDefinitionRegistrar>,
}

impl GeyserDefineCustomBlocksEvent {
    pub fn new(registrar: Arc<dyn CustomBlockDefinitionRegistrar>) -> Self {
        Self { registrar }
    }

    /// Registers the given `CustomBlockData` as a custom block.
    pub fn register(&mut self, custom_block_data: Arc<dyn CustomBlockData>) -> Result<(), String> {
        self.registrar.register(custom_block_data)
    }

    /// Registers the given `CustomBlockState` as an override for the given Java state
    /// identifier. Java state identifiers are listed at
    /// <https://raw.githubusercontent.com/GeyserMC/mappings/master/blocks.json>.
    pub fn register_override_by_identifier(
        &mut self,
        java_identifier: String,
        custom_block_state: Box<dyn CustomBlockState>,
    ) -> Result<(), String> {
        self.registrar.register_override_by_identifier(java_identifier, custom_block_state)
    }

    /// Registers the given `CustomBlockData` as an override for the given Java item identifier.
    pub fn register_item_override(
        &mut self,
        java_identifier: String,
        custom_block_data: Arc<dyn CustomBlockData>,
    ) -> Result<(), String> {
        self.registrar.register_item_override(java_identifier, custom_block_data)
    }

    /// Registers the given `CustomBlockState` as an override for the given `JavaBlockState`.
    pub fn register_override_by_state(
        &mut self,
        java_block_state: Box<dyn JavaBlockState>,
        custom_block_state: Box<dyn CustomBlockState>,
    ) -> Result<(), String> {
        self.registrar.register_override_by_state(java_block_state, custom_block_state)
    }
}

impl Event for GeyserDefineCustomBlocksEvent {}
