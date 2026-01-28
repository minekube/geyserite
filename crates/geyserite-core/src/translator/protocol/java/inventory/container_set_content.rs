//! Java container set content translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetContentTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetContentTranslator.java

use crate::inventory::GeyserItemStack;
use crate::registry::Registries;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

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
                tracing::warn!(
                    "ContainerSetContentPacket sent to {} exceeds inventory size! Slot {} >= Size {}",
                    session.username(),
                    i,
                    inventory_size
                );
                // Still update what we can
                holder.update_inventory(session);
                return;
            }

            let mut item = convert_item_stack(java_item);

            // Initialize bundle data if this is a bundle item
            let is_bundle = Registries::instance().is_bundle_item(java_item.item_id);
            session.bundle_cache().write().initialize(&mut item, is_bundle);

            holder.set_item(i, item);
        }

        // Update the inventory display
        holder.update_inventory(session);

        // Update state ID
        holder.set_state_id(packet.state_id);

        // Update cursor item if not empty
        if !packet.carried_item.is_empty() {
            let mut cursor = convert_item_stack(&packet.carried_item);

            // Initialize bundle data if cursor is a bundle
            let is_bundle = Registries::instance().is_bundle_item(packet.carried_item.item_id);
            session.bundle_cache().write().initialize(&mut cursor, is_bundle);

            session.player_inventory_mut().set_cursor(cursor);
        }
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
