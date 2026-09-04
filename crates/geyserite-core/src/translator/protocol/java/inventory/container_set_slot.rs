//! Java container set slot translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetSlotTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetSlotTranslator.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{CraftingDataPacket, ItemData as BedrockItemData, InventorySlotPacket};

use crate::inventory::recipe::{GeyserShapedRecipe, GeyserSmithingRecipe, RecipeData, SlotDisplay};
use crate::inventory::GeyserItemStack;
use crate::session::{GeyserSession, InventoryHolderRef};
use crate::translator::item::ItemTranslator;
use crate::translator::PacketTranslator;
use crate::util::inventory_utils;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundContainerSetSlotPacket;
pub use geyserite_protocol_java::packets::ItemStackJava;

/// Bedrock's fixed "UI" container ID - used for the virtual crafting-grid/smithing-table slots
/// that live outside the block's own container (matches Java's `ContainerId.UI`).
const CONTAINER_ID_UI: u32 = 124;

/// Java slot indices within `SmithingInventoryTranslator`'s 4-slot inventory.
const SMITHING_TEMPLATE: usize = 0;
const SMITHING_INPUT: usize = 1;
const SMITHING_MATERIAL: usize = 2;
const SMITHING_OUTPUT: usize = 3;

/// Translator for Java container set slot packets
pub struct JavaContainerSetSlotTranslator;

impl PacketTranslator<ClientboundContainerSetSlotPacket> for JavaContainerSetSlotTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundContainerSetSlotPacket) {
        tracing::debug!(
            "ContainerSetSlot: container_id={}, slot={}, state_id={}, item_id={}, count={}",
            packet.container_id, packet.slot, packet.state_id,
            packet.item.item_id, packet.item.count
        );

        // Get the inventory holder for this container
        let inventory_holder = session.get_inventory(packet.container_id);
        if inventory_holder.is_none() {
            tracing::warn!(
                "[INVENTORY] No inventory for container_id={}, dropping ContainerSetSlot",
                packet.container_id
            );
            return;
        }

        let mut holder = inventory_holder.unwrap();

        // Validate slot bounds
        let slot = packet.slot as usize;
        if slot >= holder.size() {
            tracing::warn!(
                "ContainerSetSlotPacket sent to {} with slot {} out of bounds (size: {})",
                crate::privacy::runtime_detail(&session.username()),
                packet.slot,
                holder.size()
            );
            return;
        }

        // Checks for a changed crafting/smithing output slot, and ensures Bedrock's recipe book
        // recognizes it (schedules a delayed check - see `update_crafting_grid`/
        // `update_smithing_table_output`). Must run *before* the new item is written into the
        // inventory below, matching Java's ordering: the "old" grid-scan closure re-reads
        // `holder.inventory().getItem(...)` at execution time (150ms later), by which point any
        // ingredient slot updates will have already landed through their own translate() calls.
        //
        // `update_crafting_grid` needs `holder`'s grid size for its synchronous pre-check; it's
        // passed in rather than re-fetched via `session.get_inventory(...)` because `holder` is
        // still held here (a `parking_lot::RwLock` guard, not reentrant) - re-fetching would
        // deadlock when `packet.container_id == 0` (the player inventory, held with a write
        // lock). The *delayed* closures inside both functions fetch fresh afterward, once this
        // `holder` guard has been dropped at the end of this `translate` call.
        if holder.is_smithing() {
            update_smithing_table_output(session, packet.container_id, slot, &packet.item);
        } else {
            update_crafting_grid(session, &holder, packet.container_id, slot, &packet.item);
        }

        // Convert and set the item
        let mut item = convert_item_stack(&packet.item);

        // Initialize bundle data if this is a bundle item
        let is_bundle = session.tag_cache().is_bundle(packet.item.item_id);
        session.bundle_cache().write().initialize(&mut item, is_bundle);

        holder.set_item(session, slot, item);

        // Update the slot display
        holder.update_slot(session, slot);

        // Update state ID
        holder.set_state_id(packet.state_id);
    }
}

/// Convert a Java ItemStack to GeyserItemStack
///
/// Ported from: `GeyserItemStack.from(session, packet.getItem())` in
/// `JavaContainerSetSlotTranslator.translate` (upstream). Java always passes the item's
/// `DataComponentsPatch` (possibly `null`) straight through; here that patch is
/// `java_item.data_components` (parsed by `read_data_component_patch` - see
/// `geyserite-protocol-java/src/data/component.rs`), converted to the session-independent
/// `ItemComponents` representation this port uses in place of Java's raw `DataComponents` map.
fn convert_item_stack(java_item: &ItemStackJava) -> GeyserItemStack {
    if java_item.is_empty() {
        GeyserItemStack::EMPTY
    } else if java_item.data_components.is_empty() {
        // No component patch on the wire (matches Java's `getDataComponentsPatch() == null`) -
        // keep the bare constructor so `has_non_base_components()` stays false, same as Java's
        // `hasNonBaseComponents()` (`components != null`) would for a null patch.
        GeyserItemStack::from_item_stack(java_item.item_id, java_item.count)
    } else {
        GeyserItemStack::with_data_components(
            java_item.item_id,
            java_item.count,
            java_item.data_components.clone(),
        )
    }
}

/// Checks for a changed output slot in the crafting grid, and ensures Bedrock sees the recipe.
///
/// `holder` is the *already-held* `InventoryHolderRef` for `container_id` from the caller
/// (`JavaContainerSetSlotTranslator::translate`) - used only for the synchronous grid-size
/// pre-check here; see the doc comment at that call site for why this isn't re-fetched via
/// `session.get_inventory(container_id)` instead.
///
/// Ported from: `JavaContainerSetSlotTranslator.updateCraftingGrid`.
fn update_crafting_grid(
    session: &GeyserSession,
    holder: &InventoryHolderRef<'_>,
    container_id: i32,
    slot: usize,
    item: &ItemStackJava,
) {
    // Check if it's the crafting grid result slot.
    if slot != 0 {
        return;
    }

    // Check if there is any crafting grid.
    let grid_size = holder.grid_size();
    if grid_size == -1 {
        return;
    }

    if item.is_empty() {
        return;
    }
    let item = convert_item_stack(item);

    session.schedule_container_output_check(move |session: Arc<GeyserSession>| {
        let Some(holder) = session.get_inventory(container_id) else {
            return;
        };

        let grid_dimensions: i32 = if grid_size == 4 { 2 } else { 3 };
        let offset: i32 = if grid_size == 4 { 28 } else { 32 };

        let mut first_row = -1i32;
        let mut first_col = -1i32;
        let mut height = -1i32;
        let mut width = -1i32;
        for row in 0..grid_dimensions {
            for col in 0..grid_dimensions {
                let candidate_slot = (col + (row * grid_dimensions) + 1) as usize;
                if !holder.get_item(candidate_slot).is_empty() {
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

        let inventory_getter = |s: i32| holder.get_item(s as usize);

        if inventory_utils::get_valid_recipe(
            session.recipe_cache(),
            session.tag_cache(),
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
                let candidate_slot = (col + (row * grid_dimensions) + 1) as usize;
                let geyser_item_stack = holder.get_item(candidate_slot);
                let bedrock_item = ItemTranslator::translate_to_bedrock(&session, &geyser_item_stack);
                ingredients_bedrock.push(bedrock_item.to_item_data());
                java_ingredients.push(geyser_item_stack.as_ingredient());

                let slot_packet = InventorySlotPacket::new(
                    CONTAINER_ID_UI,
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
                    CONTAINER_ID_UI,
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
fn update_smithing_table_output(session: &GeyserSession, container_id: i32, slot: usize, output: &ItemStackJava) {
    if slot != SMITHING_OUTPUT {
        return;
    }

    if output.is_empty() {
        return;
    }
    let output_item = convert_item_stack(output);

    session.schedule_container_output_check(move |session: Arc<GeyserSession>| {
        let Some(holder) = session.get_inventory(container_id) else {
            return;
        };

        let template = holder.get_item(SMITHING_TEMPLATE);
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

        let input = holder.get_item(SMITHING_INPUT);
        let material = holder.get_item(SMITHING_MATERIAL);

        for recipe in session.recipe_cache().smithing_recipes() {
            if inventory_utils::accepts_as_input(session.tag_cache(), &recipe.output, &output_item)
                && inventory_utils::accepts_as_input(session.tag_cache(), &recipe.base, &input)
                && inventory_utils::accepts_as_input(session.tag_cache(), &recipe.addition, &material)
                && inventory_utils::accepts_as_input(session.tag_cache(), &recipe.template, &template)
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
        let bedrock_slot = holder.java_slot_to_bedrock(SMITHING_MATERIAL as i32);
        let slot_packet = InventorySlotPacket::new(CONTAINER_ID_UI, bedrock_slot as u32, BedrockItemData::air());
        session.send_packet(&slot_packet);

        holder.update_slot(&session, SMITHING_MATERIAL);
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
