//! Inventory slot types and container slot mappings
//!
//! Ported from: org/geysermc/geyser/inventory/SlotType.java
//! Ported from: org/geysermc/geyser/inventory/BedrockContainerSlot.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/

pub use bedrock_protocol_rs::packet::ContainerSlotType;

/// Type of slot in an inventory
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SlotType {
    #[default]
    Normal,
    /// The result of a recipe, which only exists once it is taken
    Output,
    FurnaceOutput,
}

/// A slot as the Bedrock client names it: the kind of container, and the index in it
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BedrockContainerSlot {
    pub container: ContainerSlotType,
    pub slot: i32,
}

impl BedrockContainerSlot {
    pub const fn new(container: ContainerSlotType, slot: i32) -> Self {
        Self { container, slot }
    }
}
