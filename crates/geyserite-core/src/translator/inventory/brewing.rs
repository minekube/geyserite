//! The brewing stand
//!
//! Ported from: org/geysermc/geyser/translator/inventory/BrewingInventoryTranslator.java
//! Ported from: org/geysermc/geyser/inventory/BrewingContainer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/BrewingInventoryTranslator.java

use bedrock_protocol_rs::packet::{ContainerSetDataPacket, ContainerType};

use super::block::{named_slots, BlockTranslator};
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::ContainerSlotType::{BrewingFuel, BrewingInput, BrewingResult};
use crate::inventory::InventoryHolder;
use crate::session::GeyserSession;

const DEFAULT_TOTAL_BREW_TIME: f64 = 400.0;

const JAVA_BREW_TIME: i32 = 0;
const JAVA_TOTAL_BREW_TIME: i32 = 2;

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
        numbered_slots: &[BrewingFuel],
        update_property,
        ..BlockTranslator::new(block, Updater::Container, slots)
    }
}

fn update_property(session: &GeyserSession, holder: &InventoryHolder, key: i32, value: i32) {
    let (property, value) = match key {
        JAVA_BREW_TIME => {
            let mut inventory = holder.inventory_mut();
            inventory.set_property(key, value);
            let total = inventory.properties().get(&JAVA_TOTAL_BREW_TIME).copied();
            (BREW_TIME, bedrock_brew_time(value, total))
        }
        1 => (FUEL_AMOUNT, value),
        JAVA_TOTAL_BREW_TIME => {
            // Java also goes through the next case here, which makes it the total fuel. The new
            // brew time is shown with the next change of it
            holder.inventory_mut().set_property(key, value);
            (FUEL_TOTAL, value)
        }
        3 => (FUEL_TOTAL, value),
        _ => return,
    };
    send_data(session, holder, property, value);
}

/// Brewing always takes 400 ticks on Bedrock. Java can have other times, so this is the same
/// fraction of 400.
///
/// Ported from: `BrewingContainer.calculateBedrockBrewTime`
fn bedrock_brew_time(brew_time: i32, total: Option<i32>) -> i32 {
    match total.map(f64::from) {
        None | Some(DEFAULT_TOTAL_BREW_TIME) => brew_time,
        Some(total) => (f64::from(brew_time) / total * DEFAULT_TOTAL_BREW_TIME).ceil() as i32,
    }
}

fn send_data(session: &GeyserSession, holder: &InventoryHolder, property: i32, value: i32) {
    session.send_packet(&ContainerSetDataPacket::new(holder.bedrock_id() as i8, property, value));
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::inventory::{ContainerType as JavaContainerType, Inventory};
    use crate::registry::Registries;

    #[tokio::test]
    async fn custom_brew_times_fill_the_whole_bar() {
        Registries::load();
        let session = GeyserSession::for_test().await;
        let inventory = Inventory::new(1, 5, Some(JavaContainerType::BrewingStand));
        let holder = InventoryHolder::new(inventory, Arc::new(translator()));
        let sent = |key, value| {
            update_property(&session, &holder, key, value);
            let packets = session.take_sent::<ContainerSetDataPacket>();
            packets.iter().map(|packet| (packet.property, packet.value)).collect::<Vec<_>>()
        };

        assert_eq!(sent(0, 399), [(BREW_TIME, 399)], "without a total it is the one of Bedrock");
        assert_eq!(sent(1, 15), [(FUEL_AMOUNT, 15)]);
        assert_eq!(sent(2, 100), [(FUEL_TOTAL, 100)]);
        assert_eq!(sent(3, 20), [(FUEL_TOTAL, 20)]);
        assert_eq!(sent(0, 100), [(BREW_TIME, 400)]);
        assert_eq!(sent(0, 33), [(BREW_TIME, 132)]);
        assert_eq!(sent(4, 1), []);
    }
}
