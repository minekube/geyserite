//! Java container set slot translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetSlotTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetSlotTranslator.java

use crate::inventory::GeyserItemStack;
use crate::registry::Registries;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

use super::container_set_content::JavaItemStack;

/// Packet for setting a single slot in a container
#[derive(Debug, Clone)]
pub struct ClientboundContainerSetSlotPacket {
    /// The container ID
    pub container_id: i32,
    /// The state ID for this inventory update
    pub state_id: i32,
    /// The slot to update
    pub slot: i32,
    /// The new item for this slot
    pub item: JavaItemStack,
}

/// Translator for Java container set slot packets
pub struct JavaContainerSetSlotTranslator;

impl PacketTranslator<ClientboundContainerSetSlotPacket> for JavaContainerSetSlotTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundContainerSetSlotPacket) {
        // Get the inventory holder for this container
        let inventory_holder = session.get_inventory(packet.container_id);
        if inventory_holder.is_none() {
            return;
        }

        let holder = inventory_holder.unwrap();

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
        let is_bundle = Registries::instance().is_bundle_item(packet.item.id);
        session.bundle_cache().write().initialize(&mut item, is_bundle);

        holder.set_item(slot, item);

        // Update the slot display
        holder.update_slot(session, slot);

        // Update state ID
        holder.set_state_id(packet.state_id);
    }
}

/// Convert a Java ItemStack to GeyserItemStack
fn convert_item_stack(java_item: &JavaItemStack) -> GeyserItemStack {
    if java_item.amount <= 0 || java_item.id == 0 {
        GeyserItemStack::EMPTY
    } else {
        GeyserItemStack::from_item_stack(java_item.id, java_item.amount)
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
