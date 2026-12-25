//! Java container set slot translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetSlotTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetSlotTranslator.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{CraftingDataPacket, InventorySlotPacket, ItemData as BedrockItemData};
pub use geyserite_protocol_java::packets::ClientboundContainerSetSlotPacket;
use geyserite_protocol_java::packets::ItemStackJava;

use crate::inventory::recipe::{GeyserShapedRecipe, RecipeData, SlotDisplay};
use crate::inventory::trim_recipe::add_discovered_recipe;
use crate::inventory::updater::container_id;
use crate::inventory::InventoryHolderRef;
use crate::session::GeyserSession;
use crate::translator::inventory::smithing;
use crate::translator::PacketTranslator;
use crate::util::inventory_utils;

/// Translator for Java container set slot packets
pub struct JavaContainerSetSlotTranslator;

impl PacketTranslator<ClientboundContainerSetSlotPacket> for JavaContainerSetSlotTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundContainerSetSlotPacket) {
        let _turn = session.inventory_turn();
        let Some(holder) = session.get_inventory(packet.container_id) else {
            return;
        };
        let slot = i32::from(packet.slot);
        if !(0..holder.size()).contains(&slot) {
            tracing::warn!(
                "Slot of ContainerSetSlotPacket sent to {} is out of bounds! Was: {} for container: {}",
                crate::privacy::runtime_detail(&session.username()),
                slot,
                packet.container_id
            );
            // 1.19.0 behavior: the state ID will not be set due to exception
            return;
        }

        if holder.is_smithing() {
            update_smithing_table_output(session, &holder, slot, &packet.item);
        } else {
            update_crafting_grid(session, &holder, slot, &packet.item);
        }

        holder.set_item(session, slot, session.item_from_java(&packet.item));
        holder.update_slot(session, slot);
        session.set_state_id(&holder, packet.state_id);
    }
}

/// Checks for a changed output slot in the crafting grid, and ensures Bedrock sees the recipe.
///
/// Ported from: `JavaContainerSetSlotTranslator.updateCraftingGrid`.
pub(crate) fn update_crafting_grid(
    session: &GeyserSession,
    holder: &InventoryHolderRef,
    slot: i32,
    item: &ItemStackJava,
) {
    // Check if it's the crafting grid result slot.
    if slot != 0 {
        return;
    }
    let grid_size = holder.slots().grid_size();
    if grid_size == -1 {
        return;
    }

    // Only process the most recent result
    session.cancel_container_output_check();
    if item.is_empty() {
        return;
    }
    let item = session.item_from_java(item);

    let holder = holder.clone();
    session.schedule_container_output_check(move |session: Arc<GeyserSession>| {
        let _turn = session.inventory_turn();

        let grid_dimensions: i32 = if grid_size == 4 { 2 } else { 3 };
        let offset: i32 = if grid_size == 4 { 28 } else { 32 };

        let mut first_row = -1i32;
        let mut first_col = -1i32;
        let mut height = -1i32;
        let mut width = -1i32;
        for row in 0..grid_dimensions {
            for col in 0..grid_dimensions {
                let candidate_slot = col + (row * grid_dimensions) + 1;
                if !holder.item(&session, candidate_slot).is_empty() {
                    if first_row == -1 {
                        first_row = row;
                        first_col = col;
                    } else {
                        first_col = first_col.min(col);
                    }
                    height = height.max(row);
                    width = width.max(col);
                }
            }
        }

        // empty grid
        if first_row == -1 {
            return;
        }

        height += -first_row + 1;
        width += -first_col + 1;

        let inventory_getter = |s: i32| holder.item(&session, s);

        if inventory_utils::get_valid_recipe(
            session.recipe_cache(),
            &session.java_registries(),
            Some(&item),
            &inventory_getter,
            grid_dimensions,
            first_row,
            height,
            first_col,
            width,
        )
        .is_some()
        {
            // Recipe is already present on the client; don't send packet
            return;
        }

        let new_recipe_id = session.next_recipe_net_id();

        // construct ingredient list and clear slots on client
        let mut ingredients_bedrock: Vec<BedrockItemData> = Vec::with_capacity((height * width) as usize);
        let mut java_ingredients: Vec<SlotDisplay> = Vec::with_capacity((height * width) as usize);
        for row in first_row..(height + first_row) {
            for col in first_col..(width + first_col) {
                let candidate_slot = col + (row * grid_dimensions) + 1;
                let geyser_item_stack = holder.item(&session, candidate_slot);
                ingredients_bedrock.push(session.item_data(&geyser_item_stack));
                java_ingredients.push(geyser_item_stack.as_ingredient());

                let slot_packet = InventorySlotPacket::new(
                    container_id::UI,
                    (col + (row * grid_dimensions) + offset) as u32,
                    BedrockItemData::air(),
                );
                session.send_packet(&slot_packet);
            }
        }

        let geyser_recipe = GeyserShapedRecipe::new(
            rand::random::<i32>(),
            new_recipe_id,
            width,
            height,
            java_ingredients,
            item.as_result_display(),
        );
        let recipe_data = geyser_recipe.as_recipe_data(&session);
        session.recipe_cache().add_crafting_recipe(new_recipe_id, RecipeData::Shaped(geyser_recipe));

        let Some(first_recipe) = recipe_data.into_iter().next() else {
            // Output couldn't be translated to a valid Bedrock item (e.g. a modded item) -
            // matches the practical effect of Java's `asRecipeData(session).get(0)` when the
            // list is empty, without reproducing the `IndexOutOfBoundsException` that would
            // throw there.
            return;
        };

        let mut craft_packet = CraftingDataPacket::new();
        craft_packet.crafting_data.push(first_recipe);
        session.send_packet(&craft_packet);

        let mut index = 0usize;
        for row in first_row..(height + first_row) {
            for col in first_col..(width + first_col) {
                let slot_packet = InventorySlotPacket::new(
                    container_id::UI,
                    (col + (row * grid_dimensions) + offset) as u32,
                    ingredients_bedrock[index].clone(),
                );
                session.send_packet(&slot_packet);
                index += 1;
            }
        }
    });
}

/// Checks for a changed output slot in the smithing table, and ensures Bedrock sees the recipe.
///
/// Ported from: `JavaContainerSetSlotTranslator.updateSmithingTableOutput`.
pub(crate) fn update_smithing_table_output(
    session: &GeyserSession,
    holder: &InventoryHolderRef,
    slot: i32,
    output: &ItemStackJava,
) {
    if slot != smithing::OUTPUT {
        return;
    }

    session.cancel_container_output_check();
    if output.is_empty() {
        return;
    }
    let output_item = session.item_from_java(output);

    let holder = holder.clone();
    session.schedule_container_output_check(move |session: Arc<GeyserSession>| {
        let _turn = session.inventory_turn();

        let template = holder.item(&session, smithing::TEMPLATE);
        let input = holder.item(&session, smithing::INPUT);
        let material = holder.item(&session, smithing::MATERIAL);
        if let Some(recipe) =
            add_discovered_recipe(&session, &template, &input, &material, &output_item)
        {
            let mut craft_packet = CraftingDataPacket::new();
            craft_packet.crafting_data = recipe.as_recipe_data(&session);
            session.send_packet(&craft_packet);
        }

        // The client only looks for a matching recipe when a slot changes, and it may have been sent
        // the recipe after the last change, here or by the recipe book. So set one of the slots to
        // air, then right back.
        let bedrock_slot = holder.slots().java_slot_to_bedrock(smithing::MATERIAL);
        let slot_packet = InventorySlotPacket::new(container_id::UI, bedrock_slot as u32, BedrockItemData::air());
        session.send_packet(&slot_packet);

        holder.update_slot(&session, smithing::MATERIAL);
    });
}

impl JavaContainerSetSlotTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaContainerSetSlotTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::inventory::{ContainerType, GeyserItemStack, Inventory, InventoryHolder};

    #[tokio::test(start_paused = true)]
    async fn the_smithing_table_learns_a_recipe_once_but_always_looks_again() {
        crate::registry::Registries::load();
        let session = GeyserSession::shared_for_test().await;
        let id = |name| session.item_mappings().get_by_identifier(name).unwrap().java_id;
        let mut inventory = Inventory::new(1, 4, Some(ContainerType::Smithing));
        for (slot, item) in [
            (smithing::TEMPLATE, "minecraft:coast_armor_trim_smithing_template"),
            (smithing::INPUT, "minecraft:iron_helmet"),
            (smithing::MATERIAL, "minecraft:quartz"),
        ] {
            inventory.set_item(slot as usize, GeyserItemStack::new(id(item), 1));
        }
        let holder = InventoryHolder::new(inventory, Arc::new(smithing::translator()));
        let holder = InventoryHolderRef::Container(Arc::new(holder));
        let output = GeyserItemStack::new(id("minecraft:iron_helmet"), 1).to_java(1);

        for recipes in [1, 0] {
            update_smithing_table_output(&session, &holder, smithing::OUTPUT, &output);
            assert!(session.take_sent::<InventorySlotPacket>().is_empty(), "only a moment later");
            tokio::time::sleep(Duration::from_millis(200)).await;
            assert_eq!(session.take_sent::<CraftingDataPacket>().len(), recipes);
            let material = session.take_sent::<InventorySlotPacket>();
            let material: Vec<_> = material.iter().map(|it| (it.slot, it.item.is_air())).collect();
            assert_eq!(material, [(52, true), (52, false)]);
        }
    }
}
