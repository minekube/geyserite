//! The furnace and its two relatives
//!
//! Ported from: org/geysermc/geyser/translator/inventory/furnace/AbstractFurnaceInventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/furnace/FurnaceInventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/furnace/BlastFurnaceInventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/furnace/SmokerInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/inventory/furnace

use bedrock_protocol_rs::packet::{ContainerSetDataPacket, ContainerType};

use super::block::BlockTranslator;
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::ContainerSlotType::{
    BlastFurnaceIngredient, FurnaceFuel, FurnaceIngredient, FurnaceResult, SmokerIngredient,
};
use crate::inventory::{BedrockContainerSlot, ContainerSlotType, SlotType};

pub fn furnace() -> BlockTranslator {
    translator(
        "minecraft:furnace[facing=north,lit=false]",
        &["minecraft:furnace"],
        ContainerType::Furnace,
        &[FurnaceIngredient, FurnaceFuel, FurnaceResult],
    )
}

pub fn blast_furnace() -> BlockTranslator {
    translator(
        "minecraft:blast_furnace[facing=north,lit=false]",
        &["minecraft:blast_furnace"],
        ContainerType::BlastFurnace,
        &[BlastFurnaceIngredient, FurnaceFuel, FurnaceResult],
    )
}

pub fn smoker() -> BlockTranslator {
    translator(
        "minecraft:smoker[facing=north,lit=false]",
        &["minecraft:smoker"],
        ContainerType::Smoker,
        &[SmokerIngredient, FurnaceFuel, FurnaceResult],
    )
}

fn translator(
    default_state: &'static str,
    valid_blocks: &'static [&'static str],
    container_type: ContainerType,
    containers: &'static [ContainerSlotType; 3],
) -> BlockTranslator {
    let slots = (0..).zip(containers).map(|(slot, container)| BedrockContainerSlot::new(*container, slot)).collect();
    BlockTranslator {
        closes_with_packet: true,
        output_type: SlotType::FurnaceOutput,
        numbered_slots: containers,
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
