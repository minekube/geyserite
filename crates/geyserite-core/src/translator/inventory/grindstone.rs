//! The grindstone
//!
//! Ported from: org/geysermc/geyser/translator/inventory/GrindstoneInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/GrindstoneInventoryTranslator.java

use bedrock_protocol_rs::packet::ContainerType;

use super::block::{named_slots, BlockTranslator};
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::ContainerSlotType::{GrindstoneAdditional, GrindstoneInput, GrindstoneResult};

pub fn translator() -> BlockTranslator {
    let block = BlockInventoryHolder::new(
        "minecraft:grindstone[face=floor,facing=north]",
        ContainerType::Grindstone,
        &["minecraft:grindstone"],
    );
    let slots = named_slots([(GrindstoneInput, 16), (GrindstoneAdditional, 17), (GrindstoneResult, 50)]);
    BlockTranslator { output: Some(2), ..BlockTranslator::new(block, Updater::Ui, slots) }
}
