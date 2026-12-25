//! The beacon
//!
//! Ported from: org/geysermc/geyser/translator/inventory/BeaconInventoryTranslator.java
//! Ported from: org/geysermc/geyser/inventory/BeaconContainer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/BeaconInventoryTranslator.java

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use bedrock_protocol_rs::packet::{ContainerType, ItemStackRequest, ItemStackRequestAction};
use geyserite_protocol_java::packets::serverbound::ServerboundSetBeaconPacket;

use super::base::Outcome;
use super::block::{named_slots, BlockTranslator};
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::{ContainerSlotType, InventoryHolder};
use crate::session::GeyserSession;
use crate::util::block_entity_utils::update_block_entity;

const PRIMARY: i32 = 1;
const SECONDARY: i32 = 2;

pub fn translator() -> BlockTranslator {
    // A beacon reads its level from the blocks below, which a fake one doesn't have
    let block =
        BlockInventoryHolder::new("minecraft:beacon", ContainerType::Beacon, &["minecraft:beacon"])
            .real_block_only();
    BlockTranslator {
        update_property,
        special_request,
        ..BlockTranslator::new(block, Updater::Ui, named_slots([(ContainerSlotType::BeaconPayment, 27)]))
    }
}

fn update_property(session: &GeyserSession, holder: &InventoryHolder, key: i32, value: i32) {
    let (position, tag) = {
        let mut inventory = holder.inventory_mut();
        // The power level isn't used: Bedrock looks at the position of the beacon
        if key == PRIMARY || key == SECONDARY {
            inventory.set_property(key, if value == -1 { 0 } else { value });
        }
        let (x, y, z) = inventory.holder_position();
        let int = nbtx::Value::Int;
        let text = |text: &str| nbtx::Value::String(text.to_string());
        let tag = HashMap::from([
            ("id".to_string(), text("Beacon")),
            ("x".to_string(), int(x)),
            ("y".to_string(), int(y)),
            ("z".to_string(), int(z)),
            ("CustomName".to_string(), text(inventory.title())),
            ("primary".to_string(), int(inventory.get_property(PRIMARY))),
            ("secondary".to_string(), int(inventory.get_property(SECONDARY))),
        ]);
        ((x, y, z), nbtx::Value::Compound(tag))
    };
    update_block_entity(session, &tag, position);
}

fn special_request(
    session: &GeyserSession,
    _: &Arc<InventoryHolder>,
    request: &ItemStackRequest,
) -> Option<Outcome> {
    let Some(ItemStackRequestAction::BeaconPayment { primary_effect, secondary_effect }) =
        request.actions.first()
    else {
        return None;
    };
    let packet = ServerboundSetBeaconPacket::new(to_java(*primary_effect), to_java(*secondary_effect));
    session.send_java(ServerboundSetBeaconPacket::PACKET_ID, |buf| packet.encode(buf));
    Some(Ok(BTreeSet::new()))
}

/// Bedrock starts to count effects from 1
fn to_java(effect: i32) -> Option<i32> {
    (effect != 0).then_some(effect - 1)
}
