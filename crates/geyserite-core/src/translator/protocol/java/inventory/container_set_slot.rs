//! Java container set slot translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetSlotTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetSlotTranslator.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{CraftingDataPacket, InventorySlotPacket, ItemData as BedrockItemData};
pub use geyserite_protocol_java::packets::ClientboundContainerSetSlotPacket;
use geyserite_protocol_java::packets::ItemStackJava;

use crate::inventory::recipe::{GeyserShapedRecipe, GeyserSmithingRecipe, RecipeData, SlotDisplay};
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
fn update_crafting_grid(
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
pub(super) fn update_smithing_table_output(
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
        // Technically we should probably also do this for custom items, but last I checked
        // Bedrock doesn't even support that.
        let is_netherite_template = session
            .item_mappings()
            .get_by_identifier("minecraft:netherite_upgrade_smithing_template")
            .map(|mapping| template.is(mapping.java_id))
            .unwrap_or(false);
        if !is_netherite_template {
            return;
        }

        let input = holder.item(&session, smithing::INPUT);
        let material = holder.item(&session, smithing::MATERIAL);

        let registries = session.java_registries();
        for recipe in session.recipe_cache().smithing_recipes() {
            if inventory_utils::accepts_as_input(&registries, &recipe.output, &output_item)
                && inventory_utils::accepts_as_input(&registries, &recipe.base, &input)
                && inventory_utils::accepts_as_input(&registries, &recipe.addition, &material)
                && inventory_utils::accepts_as_input(&registries, &recipe.template, &template)
            {
                // The client already recognizes this item.
                return;
            }
        }

        let new_recipe_id = session.next_recipe_net_id();
        let geyser_recipe = GeyserSmithingRecipe::new(
            rand::random::<i32>(),
            new_recipe_id,
            template.as_ingredient(),
            input.as_ingredient(),
            material.as_ingredient(),
            output_item.as_result_display(),
        );
        let recipe_data = geyser_recipe.as_recipe_data(&session);
        session.recipe_cache().add_smithing_recipe(geyser_recipe);

        let Some(first_recipe) = recipe_data.into_iter().next() else {
            return;
        };

        let mut craft_packet = CraftingDataPacket::new();
        craft_packet.crafting_data.push(first_recipe);
        session.send_packet(&craft_packet);

        // Just set one of the slots to air, then right back to its proper item.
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
