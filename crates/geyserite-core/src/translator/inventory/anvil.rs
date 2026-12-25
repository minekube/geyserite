//! The anvil
//!
//! Ported from: org/geysermc/geyser/translator/inventory/AnvilInventoryTranslator.java
//! Ported from: org/geysermc/geyser/inventory/AnvilContainer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/AnvilInventoryTranslator.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{ContainerType, ItemStackRequest, ItemStackRequestAction};

use super::base::Outcome;
use super::block::{named_slots, BlockTranslator};
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::ContainerSlotType::{AnvilInput, AnvilMaterial, AnvilResult};
use crate::inventory::InventoryHolder;
use crate::session::GeyserSession;
use crate::translator::text::{
    convert_component_to_plain_text, convert_incoming_to_plain_text, convert_message,
};

pub fn translator() -> BlockTranslator {
    let block = BlockInventoryHolder::new(
        "minecraft:anvil[facing=north]",
        ContainerType::Anvil,
        &["minecraft:anvil", "minecraft:chipped_anvil", "minecraft:damaged_anvil"],
    );
    let slots = named_slots([(AnvilInput, 1), (AnvilMaterial, 2), (AnvilResult, 50)]);
    BlockTranslator {
        output: Some(2),
        update_property,
        special_request,
        ..BlockTranslator::new(block, Updater::Anvil, slots)
    }
}

fn update_property(session: &GeyserSession, holder: &InventoryHolder, key: i32, value: i32) {
    // The only property sent by Java is key 0 which is the level cost
    if key != 0 {
        return;
    }
    {
        let inventory = holder.inventory();
        inventory.set_anvil_java_level_cost(value);
        inventory.set_anvil_use_java_level_cost(true);
    }
    holder.translator().update_slot(session, holder, 1);
}

/// Renames the item if the client took it before the name could be filtered
fn special_request(
    session: &GeyserSession,
    holder: &Arc<InventoryHolder>,
    request: &ItemStackRequest,
) -> Option<Outcome> {
    if let Some(ItemStackRequestAction::CraftRecipeOptional { filtered_string_index, .. }) =
        request.actions.first()
    {
        let name = request.filter_strings.get(*filtered_string_index as usize);
        if let Some(name) = name {
            if holder.inventory().anvil_rename_text().as_ref() != Some(name) {
                rename(session, holder, name);
            }
        }
    }
    None
}

/// Tells Java the new name of the item, and returns the one that the client should show.
///
/// Ported from: `AnvilContainer.checkForRename`
pub fn rename(session: &GeyserSession, holder: &InventoryHolder, name: &str) -> String {
    let locale = session.locale();
    let original = {
        let inventory = holder.inventory();
        inventory.set_anvil_rename_text(Some(name.to_string()));
        inventory.set_anvil_use_java_level_cost(false);
        inventory.get_item(0).custom_name().map(str::to_string)
    };
    let plain_original = original
        .as_deref()
        .map(|name| convert_component_to_plain_text(name, &locale))
        .unwrap_or_default();
    let plain_new = convert_incoming_to_plain_text(name);

    if plain_original == plain_new {
        // Restore formatting for item since we're not renaming. Java Edition sends the original
        // custom name then, or an empty string.
        session.send_rename_item(plain_original);
        original
            .map(|name| convert_message(&name, &locale))
            .unwrap_or_default()
    } else {
        // Strip out formatting since Java Edition does not allow it. It sends a packet every time
        // an item is renamed even slightly in the GUI, which works out for us.
        session.send_rename_item(plain_new.clone());
        plain_new
    }
}
