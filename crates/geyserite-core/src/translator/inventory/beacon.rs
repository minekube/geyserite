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
use super::request::Rejected;
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::{ContainerSlotType, InventoryHolder};
use crate::session::GeyserSession;
use crate::util::block_entity_utils::update_block_entity;

const LEVELS: i32 = 0;
const PRIMARY: i32 = 1;
const SECONDARY: i32 = 2;

// The ids of the effects on Java
const SPEED: i32 = 0;
const HASTE: i32 = 2;
const STRENGTH: i32 = 4;
const JUMP_BOOST: i32 = 7;
const REGENERATION: i32 = 9;
const RESISTANCE: i32 = 10;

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
        match key {
            // Bedrock works the level out itself, but Java checks a payment against its own
            LEVELS => inventory.set_property(key, value),
            PRIMARY | SECONDARY => inventory.set_property(key, if value == -1 { 0 } else { value }),
            _ => {}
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
    holder: &Arc<InventoryHolder>,
    request: &ItemStackRequest,
) -> Option<Outcome> {
    let Some(ItemStackRequestAction::BeaconPayment { primary_effect, secondary_effect }) =
        request.actions.first()
    else {
        return None;
    };
    let (primary, secondary) = (to_java(*primary_effect), to_java(*secondary_effect));
    if !valid_effects(primary, secondary, holder.inventory().get_property(LEVELS)) {
        // Java stops updating the level while the beam is obstructed, so Bedrock can offer effects
        // that Java still thinks the beacon is too small for
        return Some(Err(Rejected::Expected));
    }
    let packet = ServerboundSetBeaconPacket::new(primary, secondary);
    session.send_java(ServerboundSetBeaconPacket::PACKET_ID, |buf| packet.encode(buf));
    Some(Ok(BTreeSet::new()))
}

/// Bedrock starts to count effects from 1
fn to_java(effect: i32) -> Option<i32> {
    (effect != 0).then_some(effect - 1)
}

/// The level a beacon needs before Java hands out an effect. Everything else is no effect of a
/// beacon, so no beacon can reach its level.
///
/// Ported from: `BeaconInventoryTranslator.EFFECT_LEVELS`, by the ids of the effects
fn required_levels(effect: Option<i32>) -> i32 {
    match effect {
        None => 0,
        Some(SPEED | HASTE) => 1,
        Some(RESISTANCE | JUMP_BOOST) => 2,
        Some(STRENGTH) => 3,
        Some(REGENERATION) => 4,
        Some(_) => i32::MAX,
    }
}

/// Java disconnects players who ask for effects that it doesn't allow.
fn valid_effects(primary: Option<i32>, secondary: Option<i32>, levels: i32) -> bool {
    if secondary.is_some() && levels < 4 {
        return false;
    }
    let primary_levels = required_levels(primary);
    let secondary_levels = required_levels(secondary);
    primary_levels <= levels
        && secondary_levels <= levels
        && primary_levels < 4
        && (secondary_levels == 0 || secondary_levels >= 4 || primary == secondary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::{ContainerType as JavaContainerType, Inventory};
    use crate::registry::Registries;

    #[test]
    fn effects_are_checked_like_java_does() {
        assert!(valid_effects(None, None, 0));
        assert!(valid_effects(Some(SPEED), None, 1));
        assert!(!valid_effects(Some(RESISTANCE), None, 1), "too small");
        assert!(!valid_effects(Some(SPEED), Some(SPEED), 3), "no secondary effect below 4 levels");
        assert!(valid_effects(Some(SPEED), Some(SPEED), 4));
        assert!(valid_effects(Some(STRENGTH), Some(REGENERATION), 4));
        assert!(!valid_effects(Some(STRENGTH), Some(SPEED), 4), "a second primary effect");
        assert!(!valid_effects(Some(REGENERATION), None, 4), "only a secondary effect");
        assert!(!valid_effects(Some(12), None, 4), "water breathing is not from a beacon");
    }

    #[tokio::test]
    async fn a_payment_the_server_would_kick_for_is_rejected() {
        Registries::load();
        let session = GeyserSession::for_test().await;
        let translator = Arc::new(translator());
        let inventory = Inventory::new(1, 1, Some(JavaContainerType::Beacon));
        let holder = Arc::new(InventoryHolder::new(inventory, translator));
        update_property(&session, &holder, LEVELS, 1);

        // Bedrock counts from 1
        let pay = |primary_effect| {
            let action =
                ItemStackRequestAction::BeaconPayment { primary_effect, secondary_effect: 0 };
            let request = ItemStackRequest { actions: vec![action], ..Default::default() };
            special_request(&session, &holder, &request).expect("a payment")
        };
        assert!(matches!(pay(RESISTANCE + 1), Err(Rejected::Expected)));
        assert!(session.sent_java_packets.lock().is_empty());
        assert!(pay(SPEED + 1).is_ok());
        assert_eq!(session.sent_java_packets.lock().len(), 1);
    }
}
