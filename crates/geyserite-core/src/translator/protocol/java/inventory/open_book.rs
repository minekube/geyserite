//! Java open book translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaOpenBookTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaOpenBookTranslator.java

use std::sync::Arc;

use geyserite_protocol_java::data::DataComponentType;
pub use geyserite_protocol_java::packets::ClientboundOpenBookPacket;

use crate::inventory::{ContainerType, GeyserItemStack, InventoryHolder, InventoryHolderRef};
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
        let mut book = session.player_inventory().read().item_in_hand().clone();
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
        if session.has_form_open() {
            session.close_form();
        }

        let mut lectern = translator.create_inventory(
            session,
            String::new(),
            FAKE_LECTERN_WINDOW_ID,
            Some(ContainerType::Lectern),
        );
        lectern.set_virtual_lectern(true);
        session.track_item(&GeyserItemStack::EMPTY, &mut book);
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

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{InventoryTransactionPacket, InventoryTransactionType, ItemData};
    use geyserite_protocol_java::data::component::{Filterable, WrittenBookContent};
    use geyserite_protocol_java::data::DataComponents;

    use super::*;
    use crate::inventory::{GeyserItemStack, PlayerInventory};
    use crate::translator::protocol::bedrock::inventory_transaction::BedrockInventoryTransactionTranslator;

    async fn session_with_book(title: &str) -> GeyserSession {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        session.set_spawned(true);
        session.set_upstream_initialized(true);
        hold_book(&session, title);
        session
    }

    fn hold_book(session: &GeyserSession, title: &str) {
        let mut components = DataComponents::new();
        components.set_written_book(WrittenBookContent {
            title: Filterable::new(title.to_string()),
            author: "Alex".to_string(),
            generation: 1,
            pages: vec![Filterable::new(r#"{"text":"Hello"}"#.to_string())],
            resolved: true,
        });
        let id = session.item_mappings().get_by_identifier("minecraft:written_book").unwrap().java_id;
        let book = GeyserItemStack::with_data_components(id, 1, components);
        session.player_inventory_mut().set_item(PlayerInventory::HOTBAR_START, book);
    }

    fn shown(session: &GeyserSession) -> ItemData {
        let held = session.player_inventory().read().item_in_hand().clone();
        session.item_data(&held)
    }

    /// The client sends back what it holds
    fn use_book(session: &GeyserSession, item_in_hand: ItemData) {
        let packet = InventoryTransactionPacket {
            action_type: 1,
            item_in_hand,
            ..InventoryTransactionPacket::new(InventoryTransactionType::ItemUse)
        };
        BedrockInventoryTransactionTranslator.translate(session, packet);
    }

    #[tokio::test]
    async fn a_book_the_client_opened_is_not_opened_again() {
        let session = session_with_book("Diary").await;
        for _ in 0..20 {
            // The client writes the entries in any order, this one changes with every hash map
            let mut item = shown(&session);
            let tag = nbtx::from_le_bytes::<nbtx::Value, _>(&mut item.nbt_data.as_slice()).unwrap();
            item.nbt_data = nbtx::to_le_bytes(&tag).unwrap();
            item.net_id += 1;
            use_book(&session, item);
            JavaOpenBookTranslator.translate(&session, ClientboundOpenBookPacket { hand: 0 });
            assert!(session.current_inventory().is_none(), "the book is open twice");
        }
    }

    #[tokio::test]
    async fn the_same_book_always_has_the_same_bytes() {
        let session = session_with_book("Diary").await;
        let first = shown(&session);
        let tag = nbtx::from_le_bytes::<nbtx::Value, _>(&mut first.nbt_data.as_slice()).unwrap();
        let nbtx::Value::Compound(tag) = tag else { panic!("{tag:?}") };
        for name in ["title", "author", "generation", "pages"] {
            assert!(tag.contains_key(name), "{name} is missing in {tag:?}");
        }
        for _ in 0..1000 {
            assert_eq!(shown(&session), first);
        }
    }

    #[tokio::test]
    async fn a_book_the_client_did_not_open_is_shown_in_a_lectern() {
        let session = session_with_book("Diary").await;
        use_book(&session, shown(&session));
        // The server replaced it in the meantime
        hold_book(&session, "Another diary");
        JavaOpenBookTranslator.translate(&session, ClientboundOpenBookPacket { hand: 0 });
        let holder = session.current_inventory().expect("the book isn't shown");
        assert!(holder.container().is_some_and(|it| it.inventory().is_virtual_lectern()));
    }
}
