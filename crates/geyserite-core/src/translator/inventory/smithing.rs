//! The smithing table
//!
//! Ported from: org/geysermc/geyser/translator/inventory/SmithingInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/SmithingInventoryTranslator.java

use bedrock_protocol_rs::packet::ContainerType;

use super::block::{named_slots, BlockTranslator};
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::ContainerSlotType::{
    SmithingTableInput, SmithingTableMaterial, SmithingTableResult, SmithingTableTemplate,
};

/// The Java slot of the result
pub const TEMPLATE: i32 = 0;
pub const INPUT: i32 = 1;
pub const MATERIAL: i32 = 2;
pub const OUTPUT: i32 = 3;

pub fn translator() -> BlockTranslator {
    let block = BlockInventoryHolder::new(
        "minecraft:smithing_table",
        ContainerType::SmithingTable,
        &["minecraft:smithing_table"],
    );
    let slots = named_slots([
        (SmithingTableTemplate, 53),
        (SmithingTableInput, 51),
        (SmithingTableMaterial, 52),
        (SmithingTableResult, 50),
    ]);
    BlockTranslator { output: Some(OUTPUT), ..BlockTranslator::new(block, Updater::Ui, slots) }
}
