//! Java container set content translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetContentTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaContainerSetContentTranslator.java

use crate::inventory::GeyserItemStack;
use crate::registry::Registries;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Packet for setting all contents of a container
#[derive(Debug, Clone)]
pub struct ClientboundContainerSetContentPacket {
    /// The container ID
    pub container_id: i32,
    /// The state ID for this inventory update
    pub state_id: i32,
    /// All items in the container
    pub items: Vec<JavaItemStack>,
    /// The item currently held by the cursor
    pub carried_item: Option<JavaItemStack>,
}

/// Java item stack (placeholder - will use real type from Java protocol)
#[derive(Debug, Clone)]
pub struct JavaItemStack {
    pub id: i32,
    pub amount: i32,
    pub nbt: Option<Vec<u8>>,
}

/// Translator for Java container set content packets
pub struct JavaContainerSetContentTranslator;

impl PacketTranslator<ClientboundContainerSetContentPacket> for JavaContainerSetContentTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundContainerSetContentPacket) {
        // Get the inventory holder for this container
        let inventory_holder = session.get_inventory(packet.container_id);
        if inventory_holder.is_none() {
            return;
        }

        let holder = inventory_holder.unwrap();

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
            let is_bundle = Registries::instance().is_bundle_item(java_item.id);
            session.bundle_cache().write().initialize(&mut item, is_bundle);

            holder.set_item(i, item);
        }

        // Update the inventory display
        holder.update_inventory(session);

        // Update state ID
        holder.set_state_id(packet.state_id);

        // Update cursor item
        if let Some(ref cursor_item) = packet.carried_item {
            let mut cursor = convert_item_stack(cursor_item);

            // Initialize bundle data if cursor is a bundle
            let is_bundle = Registries::instance().is_bundle_item(cursor_item.id);
            session.bundle_cache().write().initialize(&mut cursor, is_bundle);

            session.player_inventory_mut().set_cursor(cursor);
        }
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
