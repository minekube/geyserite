//! The brewing stand
//!
//! Ported from: org/geysermc/geyser/translator/inventory/BrewingInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/BrewingInventoryTranslator.java

use bedrock_protocol_rs::packet::{ContainerSetDataPacket, ContainerType};

use super::block::{named_slots, BlockTranslator};
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::ContainerSlotType::{BrewingFuel, BrewingInput, BrewingResult};
use crate::inventory::InventoryHolder;
use crate::session::GeyserSession;

const BREW_TIME: i32 = 0;
const FUEL_AMOUNT: i32 = 1;
const FUEL_TOTAL: i32 = 2;

pub fn translator() -> BlockTranslator {
    let block = BlockInventoryHolder::new(
        "minecraft:brewing_stand[has_bottle_0=false,has_bottle_1=false,has_bottle_2=false]",
        ContainerType::BrewingStand,
        &["minecraft:brewing_stand"],
    );
    // The bottles, the ingredient and the fuel
    let slots = named_slots([
        (BrewingResult, 1),
        (BrewingResult, 2),
        (BrewingResult, 3),
        (BrewingInput, 0),
        (BrewingFuel, 4),
    ]);
    BlockTranslator {
        closes_with_packet: true,
        opened: |session, holder| send_data(session, holder, FUEL_TOTAL, 20),
        update_property: |session, holder, key, value| match key {
            0 => send_data(session, holder, BREW_TIME, value),
            1 => send_data(session, holder, FUEL_AMOUNT, value),
            _ => {}
        },
        ..BlockTranslator::new(block, Updater::Container, slots)
    }
}

fn send_data(session: &GeyserSession, holder: &InventoryHolder, property: i32, value: i32) {
    session.send_packet(&ContainerSetDataPacket::new(holder.bedrock_id() as i8, property, value));
}
