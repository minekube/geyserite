//! The stonecutter
//!
//! Ported from: org/geysermc/geyser/translator/inventory/StonecutterInventoryTranslator.java
//! Ported from: org/geysermc/geyser/inventory/StonecutterContainer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/StonecutterInventoryTranslator.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{ContainerType, ItemStackRequest, ItemStackRequestAction};

use super::base::Outcome;
use super::block::{named_slots, BlockTranslator};
use super::request::{container_of, Rejected, RequestPlan};
use crate::inventory::click::Click;
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::ContainerSlotType::{
    CreatedOutput, Hotbar, HotbarAndInventory, Inventory, StonecutterInput, StonecutterResult,
};
use crate::inventory::{GeyserItemStack, InventoryHolder, InventoryHolderRef, SlotType};
use crate::session::GeyserSession;

const INPUT: i32 = 0;
const OUTPUT: i32 = 1;

pub fn translator() -> BlockTranslator {
    let block = BlockInventoryHolder::new(
        "minecraft:stonecutter[facing=north]",
        ContainerType::Stonecutter,
        &["minecraft:stonecutter"],
    );
    BlockTranslator {
        output: Some(OUTPUT),
        output_type: SlotType::Output,
        closes_with_packet: true,
        special_request,
        ..BlockTranslator::new(
            block,
            Updater::Ui,
            named_slots([(StonecutterInput, 3), (StonecutterResult, 50)]),
        )
    }
}

fn special_request(
    session: &GeyserSession,
    holder: &Arc<InventoryHolder>,
    request: &ItemStackRequest,
) -> Option<Outcome> {
    let Some(ItemStackRequestAction::CraftRecipe { recipe_network_id, number_of_requested_crafts }) =
        request.actions.first()
    else {
        return None;
    };
    let crafts = *number_of_requested_crafts;
    Some(cut(session, holder, *recipe_network_id as i32, crafts, &request.actions))
}

fn cut(
    session: &GeyserSession,
    holder: &Arc<InventoryHolder>,
    recipe: i32,
    crafts: u8,
    actions: &[ItemStackRequestAction],
) -> Outcome {
    // Get the ID of the item we are cutting
    let recipe = session.recipe_cache().get_stonecutter_recipe(recipe).ok_or(Rejected::Invalid)?;
    let button = recipe.button_id;
    if holder.inventory().stonecutter_button != button {
        // Getting the index of the item in the Java stonecutter list
        session.send_container_button_click(holder.java_id(), button);
        holder.inventory_mut().stonecutter_button = button;
    }

    // We don't know there is an output here, so we tell ourselves that there is
    if let Some(output) = &recipe.output {
        if holder.item(session, OUTPUT).java_id() != output.item_id {
            let output = GeyserItemStack::from_item_stack(output.item_id, output.count);
            holder.set_item(session, OUTPUT, output);
        }
    }
    if holder.item(session, INPUT).is_empty() {
        // Common when the player keeps clicking while Java is still busy with the last request
        return Err(Rejected::Expected);
    }

    let window = InventoryHolderRef::Container(holder.clone());
    if crafts > 1 && actions.iter().any(moves_output_to_player) {
        let affected = session.carry_out(&window, |window| {
            let mut request = RequestPlan::new(window);
            request.plan.add(Click::LeftShift, OUTPUT);
            request.affected.insert(INPUT);
            request.refresh = true;
            Ok(request)
        })?;
        // Assume that all input was used. The server will resync
        holder.set_item(session, INPUT, GeyserItemStack::EMPTY);
        return Ok(affected);
    }
    session.carry_out_request(&window, actions)
}

fn moves_output_to_player(action: &ItemStackRequestAction) -> bool {
    match action {
        ItemStackRequestAction::Take { source, destination, .. }
        | ItemStackRequestAction::Place { source, destination, .. } => {
            container_of(source) == CreatedOutput
                && matches!(container_of(destination), Hotbar | HotbarAndInventory | Inventory)
        }
        _ => false,
    }
}
