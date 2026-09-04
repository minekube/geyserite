//! Java container set content translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetContentTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetContentTranslator.java

use crate::inventory::GeyserItemStack;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use std::fmt::Display;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundContainerSetContentPacket;
pub use geyserite_protocol_java::packets::ItemStackJava;

/// Translator for Java container set content packets
pub struct JavaContainerSetContentTranslator;

impl PacketTranslator<ClientboundContainerSetContentPacket> for JavaContainerSetContentTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundContainerSetContentPacket) {
        // Get the inventory holder for this container
        let inventory_holder = session.get_inventory(packet.container_id);
        if inventory_holder.is_none() {
            return;
        }

        let mut holder = inventory_holder.unwrap();

        // Update each item slot
        let inventory_size = holder.size();
        for (i, java_item) in packet.items.iter().enumerate() {
            if i >= inventory_size {
                log_container_content_overflow(
                    crate::privacy::runtime_detail(&session.username()),
                    i,
                    inventory_size
                );
                // Still update what we can
                holder.update_inventory(session);
                return;
            }

            let mut item = convert_item_stack(java_item);

            // Initialize bundle data if this is a bundle item
            let is_bundle = session.tag_cache().is_bundle(java_item.item_id);
            session.bundle_cache().write().initialize(&mut item, is_bundle);

            holder.set_item(session, i, item);
        }

        // Update the inventory display
        holder.update_inventory(session);

        // Update state ID
        holder.set_state_id(packet.state_id);

        // Update cursor item if not empty
        if !packet.carried_item.is_empty() {
            let mut cursor = convert_item_stack(&packet.carried_item);

            // Initialize bundle data if cursor is a bundle
            let is_bundle = session.tag_cache().is_bundle(packet.carried_item.item_id);
            session.bundle_cache().write().initialize(&mut cursor, is_bundle);

            session.player_inventory_mut().set_cursor(cursor);
        }
    }
}

/// Production log boundary for the session identity in a malformed inventory update.
pub(crate) fn log_container_content_overflow(player: impl Display, slot: usize, inventory_size: usize) {
    tracing::warn!(
        "ContainerSetContentPacket sent to {} exceeds inventory size! Slot {} >= Size {}",
        player,
        slot,
        inventory_size
    );
}

/// Convert a Java ItemStack to GeyserItemStack
///
/// Ported from: `GeyserItemStack.from(session, ...)` in
/// `JavaContainerSetContentTranslator.translate` (upstream), applied to both each inventory
/// slot's item and the carried (cursor) item. Java always passes the item's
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

impl JavaContainerSetContentTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaContainerSetContentTranslator {
    fn default() -> Self {
        Self::new()
    }
}
