//! Java container set slot translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetSlotTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetSlotTranslator.java
//!
//! TODO: this translator does not yet port `JavaContainerSetSlotTranslator`'s
//! `updateCraftingGrid`/`updateSmithingTableOutput` - the logic that watches the crafting-grid
//! or smithing-table result slot and, when the Java server reports an output the Bedrock client
//! doesn't already recognize, builds a fresh `GeyserShapedRecipe`/`GeyserSmithingRecipe` from the
//! player's *live* inventory contents and sends it as a `CraftingDataPacket` so Bedrock's
//! recipe book accepts it.
//!
//! (Re-checked against the recipe infrastructure added since this note was first written -
//! `ItemDescriptorWithCount`/`RecipeUnlockingRequirement` in bedrock-protocol-rs and the real
//! item translation in `recipe_book_add.rs`/`update_recipes.rs` - the root cause is not what was
//! previously noted here (a CraftingData wire-format gap; that's actually already handled by
//! those two files). See `GeyserSmithingRecipe`'s doc comment in `inventory/recipe.rs` for the
//! current, precise list of what's still missing: `GeyserItemStack::as_ingredient()` (small,
//! not yet added), `InventoryUtils.getValidRecipe`/`acceptsAsInput` grid-matching (not ported),
//! a live-item `GeyserRecipe -> Bedrock RecipeData` conversion (doesn't exist - `RecipeCache`'s
//! `crafting_recipes`/`smithing_recipes` maps have no caller), and cancelable delayed-task
//! scheduling matching `session.getContainerOutputFuture()` (`GeyserSession::
//! schedule_in_event_loop` isn't cancelable). `GeyserSmithingRecipe`/`SlotDisplay` types already
//! exist in `inventory/recipe.rs` in a compatible shape - the gap is entirely in the
//! matching/conversion pipeline that builds and sends them, not the type representation.

use crate::inventory::GeyserItemStack;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundContainerSetSlotPacket;
pub use geyserite_protocol_java::packets::ItemStackJava;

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
                session.username(),
                packet.slot,
                holder.size()
            );
            return;
        }

        // Convert and set the item
        let mut item = convert_item_stack(&packet.item);

        // Initialize bundle data if this is a bundle item
        let is_bundle = session.tag_cache().is_bundle(packet.item.item_id);
        session.bundle_cache().write().initialize(&mut item, is_bundle);

        holder.set_item(slot, item);

        // Update the slot display
        holder.update_slot(session, slot);

        // Update state ID
        holder.set_state_id(packet.state_id);
    }
}

/// Convert a Java ItemStack to GeyserItemStack
fn convert_item_stack(java_item: &ItemStackJava) -> GeyserItemStack {
    if java_item.is_empty() {
        GeyserItemStack::EMPTY
    } else {
        GeyserItemStack::from_item_stack(java_item.item_id, java_item.count)
    }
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
