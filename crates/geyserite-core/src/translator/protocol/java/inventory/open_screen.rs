//! Java open screen translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaOpenScreenTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaOpenScreenTranslator.java

use std::sync::Arc;

pub use geyserite_protocol_java::packets::ClientboundOpenScreenPacket;

use crate::inventory::{ContainerType, InventoryHolder, InventoryHolderRef};
use crate::session::GeyserSession;
use crate::translator::text::convert_message;
use crate::translator::PacketTranslator;
use crate::util::inventory_utils;

/// Translator for Java open screen packets
pub struct JavaOpenScreenTranslator;

impl PacketTranslator<ClientboundOpenScreenPacket> for JavaOpenScreenTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundOpenScreenPacket) {
        log_open_screen(packet.container_id, packet.container_type, packet.title.len());
        if packet.container_id == 0 {
            return;
        }
        let _turn = session.inventory_turn();

        let container_type = ContainerType::from_id(packet.container_type);
        let translator =
            container_type.and_then(|kind| session.inventory_translator_registry().get(kind));
        let current = session.current_inventory();
        if session.form_cache().has_form_open() {
            session.close_form();
        }

        // No translator exists for this window type. Close all windows and return.
        let Some(translator) = translator else {
            if current.is_some() {
                inventory_utils::close_inventory(session, current.as_ref(), true);
            }
            session.send_container_close(packet.container_id);
            return;
        };

        let title = convert_message(&packet.title, &session.locale());
        let inventory =
            translator.create_inventory(session, title, packet.container_id, container_type);
        // Attempt to re-use existing open inventories, if possible. Pending inventories are also
        // considered, as a Java server can re-request the same inventory.
        let reusable = current.as_ref().and_then(InventoryHolderRef::container).filter(|current| {
            translator.can_reuse_inventory(session, &inventory, &current.inventory())
        });
        let holder = Arc::new(InventoryHolder::new(inventory, translator));
        let new = InventoryHolderRef::Container(holder.clone());
        if let Some(reusable) = reusable {
            holder.inherit_from(reusable);
            session.set_current_inventory(Some(new.clone()));
            // If the current inventory is still pending, it'll be updated once open
            if new.is_displayed(session) {
                new.update_inventory(session);
            }
            return;
        }

        if current.is_some() {
            inventory_utils::close_inventory(session, current.as_ref(), true);
        }
        inventory_utils::open_inventory(session, &new);
    }
}

/// Inventory titles are free-form components and must not be rendered in diagnostics.
pub(crate) fn log_open_screen(container_id: i32, container_type: i32, title_len: usize) {
    tracing::debug!(
        "OpenScreen container_id={container_id} container_type={container_type} title_len={title_len}"
    );
}

impl JavaOpenScreenTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaOpenScreenTranslator {
    fn default() -> Self {
        Self::new()
    }
}
