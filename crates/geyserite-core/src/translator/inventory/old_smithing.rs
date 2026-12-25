//! The smithing table of servers before 1.20, which ViaVersion shows as an anvil
//!
//! Ported from: org/geysermc/geyser/translator/inventory/OldSmithingTableTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/OldSmithingTableTranslator.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    ContainerType, InventorySlotPacket, ItemStackRequest, ItemStackRequestAction,
};
use bedrock_protocol_rs::types::ItemData;

use super::base::Outcome;
use super::block::{named_slots, BlockTranslator};
use super::request::{container_of, Rejected};
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::{container_id, Updater};
use crate::inventory::ContainerSlotType::{
    SmithingTableInput, SmithingTableMaterial, SmithingTableResult, SmithingTableTemplate,
};
use crate::inventory::InventoryHolder;
use crate::session::GeyserSession;

const TEMPLATE: u32 = 53;

pub fn translator() -> BlockTranslator {
    let block = BlockInventoryHolder::new(
        "minecraft:smithing_table",
        ContainerType::SmithingTable,
        &["minecraft:smithing_table"],
    );
    let slots =
        named_slots([(SmithingTableInput, 51), (SmithingTableMaterial, 52), (SmithingTableResult, 50)]);
    BlockTranslator {
        output: Some(2),
        opened: show_template,
        special_request: keep_template,
        ..BlockTranslator::new(block, Updater::Ui, slots)
    }
}

/// These servers don't have templates, but without one the client doesn't see a valid recipe
fn show_template(session: &GeyserSession, _: &InventoryHolder) {
    let mappings = session.item_mappings();
    if let Some(template) = mappings.get_by_identifier("minecraft:netherite_upgrade_smithing_template") {
        let item = ItemData::new(template.bedrock_runtime_id, 1, 0);
        session.send_packet(&InventorySlotPacket::new(container_id::UI, TEMPLATE, item));
    }
}

/// The template isn't real, so it can't be moved
fn keep_template(_: &GeyserSession, _: &Arc<InventoryHolder>, request: &ItemStackRequest) -> Option<Outcome> {
    use ItemStackRequestAction::{Drop, Place, Swap, Take};

    let moves_template = request.actions.iter().any(|action| match action {
        Drop { source, .. } => container_of(source) == SmithingTableTemplate,
        Take { source, destination, .. }
        | Place { source, destination, .. }
        | Swap { source, destination } => {
            [source, destination].into_iter().any(|slot| container_of(slot) == SmithingTableTemplate)
        }
        _ => false,
    });
    moves_template.then_some(Err(Rejected::Expected))
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::ItemStackRequestSlotData;

    use super::*;
    use crate::inventory::{ContainerSlotType, Inventory};
    use crate::translator::inventory::base::{InventoryTranslator, SlotTranslator};

    #[test]
    fn the_slots_are_those_of_an_anvil() {
        let table = translator();
        for (slot, container, bedrock) in
            [(0, SmithingTableInput, 51), (1, SmithingTableMaterial, 52), (2, SmithingTableResult, 50)]
        {
            assert_eq!(table.java_slot_to_bedrock(slot), bedrock);
            assert_eq!(table.bedrock_slot_to_java(container, bedrock), slot);
        }
        assert_eq!(table.bedrock_slot_to_java(ContainerSlotType::CreatedOutput, 50), 2);
        assert!(!table.is_smithing(), "it isn't filled from the recipes of 1.20");
        assert!(super::super::smithing::translator().is_smithing());
    }

    #[tokio::test]
    async fn the_client_gets_a_template_that_it_can_not_move() {
        let session = GeyserSession::for_test().await;
        let holder = Arc::new(InventoryHolder::new(Inventory::new(1, 3, None), Arc::new(translator())));

        show_template(&session, &holder);
        let [shown] = &session.take_sent::<InventorySlotPacket>()[..] else { panic!("one packet") };
        assert_eq!((shown.container_id, shown.slot, shown.item.count), (container_id::UI, 53, 1));
        let template = shown.item.runtime_id;
        let mappings = session.item_mappings();
        let expected = mappings.get_by_identifier("minecraft:netherite_upgrade_smithing_template").unwrap();
        assert_eq!(template, expected.bedrock_runtime_id);

        let slot = |container| ItemStackRequestSlotData::new(container, 0, 0);
        let answer = |action| keep_template(&session, &holder, &ItemStackRequest::new(1, vec![action]));
        let template = || slot(SmithingTableTemplate);
        let cursor = || slot(ContainerSlotType::Cursor);
        for action in [
            ItemStackRequestAction::Take { count: 1, source: template(), destination: cursor() },
            ItemStackRequestAction::Place { count: 1, source: cursor(), destination: template() },
            ItemStackRequestAction::Swap { source: cursor(), destination: template() },
            ItemStackRequestAction::Drop { count: 1, source: template(), randomly: false },
        ] {
            assert!(matches!(answer(action), Some(Err(Rejected::Expected))));
        }
        let input = slot(SmithingTableInput);
        let take = ItemStackRequestAction::Take { count: 1, source: input, destination: cursor() };
        assert!(answer(take).is_none());
    }
}
