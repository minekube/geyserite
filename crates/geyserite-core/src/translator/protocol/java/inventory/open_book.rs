//! Java open book translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaOpenBookTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaOpenBookTranslator.java

use std::sync::Arc;

use geyserite_protocol_java::data::DataComponentType;
pub use geyserite_protocol_java::packets::ClientboundOpenBookPacket;

use crate::inventory::{ContainerType, InventoryHolder, InventoryHolderRef};
use crate::session::GeyserSession;
use crate::translator::inventory::RequestInfo;
use crate::translator::PacketTranslator;
use crate::util::inventory_utils;

/// Unlike other fake inventories that rely on placing blocks in the world, the virtual lectern
/// workaround for books isn't triggered the same way. Specifically, we don't get a window id -
/// hence, we just use our own!
const FAKE_LECTERN_WINDOW_ID: i32 = -69;

/// Shows books that the server opens in a virtual lectern
pub struct JavaOpenBookTranslator;

impl PacketTranslator<ClientboundOpenBookPacket> for JavaOpenBookTranslator {
    fn translate(&self, session: &GeyserSession, _: ClientboundOpenBookPacket) {
        let _turn = session.inventory_turn();
        let book = session.player_inventory().read().item_in_hand().clone();
        // Don't spawn a fake lectern for books already opened "normally" by the client.
        if session.take_current_book(&book) {
            return;
        }

        // The item doesn't need to be a book; just needs to have either of these components.
        let is_book = session.identifier(&book).is_some_and(|identifier| {
            let components = session.component_cache().read();
            [DataComponentType::WritableBookContent, DataComponentType::WrittenBookContent]
                .into_iter()
                .any(|kind| book.has_gathered_component(&identifier, &components, kind))
        });
        if !is_book {
            return;
        }
        let Some(translator) =
            session.inventory_translator_registry().get(ContainerType::Lectern)
        else {
            return;
        };

        if let Some(current) = session.current_inventory() {
            inventory_utils::send_java_container_close(session, &current);
            inventory_utils::close_inventory(session, Some(&current), true);
        }
        if session.form_cache().has_form_open() {
            session.close_form();
        }

        let mut lectern = translator.create_inventory(
            session,
            String::new(),
            FAKE_LECTERN_WINDOW_ID,
            Some(ContainerType::Lectern),
        );
        lectern.set_virtual_lectern(true);
        lectern.set_item(0, book);
        let holder = Arc::new(InventoryHolder::new(lectern, translator));
        inventory_utils::open_inventory(session, &InventoryHolderRef::Container(holder));
    }
}

impl JavaOpenBookTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaOpenBookTranslator {
    fn default() -> Self {
        Self::new()
    }
}
