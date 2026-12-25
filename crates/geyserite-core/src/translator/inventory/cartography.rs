//! The cartography table
//!
//! Ported from: org/geysermc/geyser/translator/inventory/CartographyInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/CartographyInventoryTranslator.java

use bedrock_protocol_rs::packet::ContainerType;

use super::base::Placement;
use super::block::{named_slots, BlockTranslator};
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::ContainerSlotType::{CartographyAdditional, CartographyInput, CartographyResult};

pub fn translator() -> BlockTranslator {
    let block = BlockInventoryHolder::new(
        "minecraft:cartography_table",
        ContainerType::Cartography,
        &["minecraft:cartography_table"],
    );
    let slots =
        named_slots([(CartographyInput, 12), (CartographyAdditional, 13), (CartographyResult, 50)]);
    BlockTranslator {
        output: Some(2),
        consumes_inputs: true,
        rejects_item_place,
        ..BlockTranslator::new(block, Updater::Ui, slots)
    }
}

fn rejects_item_place(placement: &Placement) -> bool {
    match placement.destination_slot {
        // Bedrock Edition can use paper as an input slot, and an empty map as well
        Some(0) => matches!(placement.item, Some("minecraft:paper" | "minecraft:map")),
        // Bedrock Edition can use a compass to create locator maps, or use a filled map
        Some(1) => matches!(placement.item, Some("minecraft:compass" | "minecraft:filled_map")),
        _ => false,
    }
}
