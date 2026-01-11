//! Bedrock container slot mapping
//!
//! Ported from: org/geysermc/geyser/inventory/BedrockContainerSlot.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/BedrockContainerSlot.java

use bedrockrs_proto::sub::inventory::ContainerSlotType;

/// Bedrock container slot mapping
///
/// Ported from: org/geysermc/geyser/inventory/BedrockContainerSlot.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/BedrockContainerSlot.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BedrockContainerSlot {
    pub container: ContainerSlotType,
    pub slot: i32,
}

impl BedrockContainerSlot {
    pub fn new(container: ContainerSlotType, slot: i32) -> Self {
        Self { container, slot }
    }
}
