//! The hopper
//!
//! Ported from: org/geysermc/geyser/translator/inventory/HopperInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/HopperInventoryTranslator.java

use bedrock_protocol_rs::packet::ContainerType;

use super::block::{storage_slots, BlockTranslator};
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::ContainerSlotType;

pub fn translator() -> BlockTranslator {
    let block = BlockInventoryHolder::new(
        "minecraft:hopper[enabled=true,facing=down]",
        ContainerType::Hopper,
        &["minecraft:hopper"],
    );
    BlockTranslator {
        closes_with_packet: true,
        ..BlockTranslator::new(block, Updater::Container, storage_slots(ContainerSlotType::LevelEntity, 5))
    }
}
