//! The furnace and its two relatives
//!
//! Ported from: org/geysermc/geyser/translator/inventory/furnace/AbstractFurnaceInventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/furnace/FurnaceInventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/furnace/BlastFurnaceInventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/furnace/SmokerInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/inventory/furnace

use bedrock_protocol_rs::packet::{ContainerSetDataPacket, ContainerType};

use super::block::{named_slots, BlockTranslator};
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::{ContainerSlotType, SlotType};

pub fn furnace() -> BlockTranslator {
    translator(
        "minecraft:furnace[facing=north,lit=false]",
        &["minecraft:furnace"],
        ContainerType::Furnace,
        ContainerSlotType::FurnaceIngredient,
    )
}

pub fn blast_furnace() -> BlockTranslator {
    translator(
        "minecraft:blast_furnace[facing=north,lit=false]",
        &["minecraft:blast_furnace"],
        ContainerType::BlastFurnace,
        ContainerSlotType::BlastFurnaceIngredient,
    )
}

pub fn smoker() -> BlockTranslator {
    translator(
        "minecraft:smoker[facing=north,lit=false]",
        &["minecraft:smoker"],
        ContainerType::Smoker,
        ContainerSlotType::SmokerIngredient,
    )
}

fn translator(
    default_state: &'static str,
    valid_blocks: &'static [&'static str],
    container_type: ContainerType,
    ingredient: ContainerSlotType,
) -> BlockTranslator {
    let slots = named_slots([
        (ingredient, 0),
        (ContainerSlotType::FurnaceFuel, 1),
        (ContainerSlotType::FurnaceResult, 2),
    ]);
    BlockTranslator {
        closes_with_packet: true,
        output_type: SlotType::FurnaceOutput,
        update_property: |session, holder, key, value| {
            let id = holder.bedrock_id() as i8;
            let packet = match key {
                0 => ContainerSetDataPacket::furnace_lit_time(id, value),
                1 => ContainerSetDataPacket::furnace_lit_duration(id, value),
                2 => ContainerSetDataPacket::furnace_tick_count(id, value),
                _ => return,
            };
            session.send_packet(&packet);
        },
        ..BlockTranslator::new(
            BlockInventoryHolder::new(default_state, container_type, valid_blocks),
            Updater::Container,
            slots,
        )
    }
}
