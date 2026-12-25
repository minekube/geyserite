//! The shulker box
//!
//! Ported from: org/geysermc/geyser/translator/inventory/ShulkerInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/ShulkerInventoryTranslator.java

use bedrock_protocol_rs::packet::ContainerType;

use super::block::{storage_slots, BlockTranslator};
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::ContainerSlotType;

pub fn translator() -> BlockTranslator {
    // Facing north, so that the default block won't be trying to open towards the player
    let block = BlockInventoryHolder::new(
        "minecraft:shulker_box[facing=north]",
        ContainerType::Container,
        &[],
    )
    .with_block_check(|_, _, identifier, _| identifier.contains("shulker_box"));
    BlockTranslator {
        closes_with_packet: true,
        ..BlockTranslator::new(block, Updater::Container, storage_slots(ContainerSlotType::ShulkerBox, 27))
    }
}
