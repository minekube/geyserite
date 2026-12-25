//! The crafting table
//!
//! Ported from: org/geysermc/geyser/translator/inventory/CraftingInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/CraftingInventoryTranslator.java

use bedrock_protocol_rs::packet::ContainerType;

use super::block::BlockTranslator;
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::{BedrockContainerSlot, ContainerSlotType, SlotType};

pub fn translator() -> BlockTranslator {
    let block = BlockInventoryHolder::new(
        "minecraft:crafting_table",
        ContainerType::Workbench,
        &["minecraft:crafting_table"],
    );
    // Java goes from 1 to 9, left to right then up to down. Bedrock is the same, but it starts
    // from 32.
    let grid = (1..=9).map(|slot| BedrockContainerSlot::new(ContainerSlotType::CraftingInput, slot + 31));
    let output = BedrockContainerSlot::new(ContainerSlotType::CraftingOutput, 0);
    BlockTranslator {
        output: Some(0),
        output_type: SlotType::Output,
        grid_size: 9,
        ..BlockTranslator::new(block, Updater::Ui, std::iter::once(output).chain(grid).collect())
    }
}
