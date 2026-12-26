//! The player writes in a book
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockBookEditTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockBookEditTranslator.java

use bedrock_protocol_rs::packet::{BookEditAction, BookEditPacket};
use geyserite_protocol_java::data::{
    DataComponentType, DataComponentValue, Filterable, WritableBookContent,
};
use geyserite_protocol_java::packets::serverbound::ServerboundEditBookPacket;

use crate::inventory::{GeyserItemStack, InventoryHolderRef};
use crate::session::GeyserSession;
use crate::translator::inventory::RequestInfo;
use crate::translator::item::item_translator::bounded_page;
use crate::translator::text::{convert_incoming_to_plain_text, convert_legacy_message};
use crate::translator::PacketTranslator;

/// The limits of the server, from `WrittenBookItem`
const MAXIMUM_PAGE_EDIT_LENGTH: usize = 1024;
/// Java edition limit. Bedrock edition has a limit of 50 pages.
const MAXIMUM_PAGE_COUNT: usize = 100;
const MAXIMUM_TITLE_LENGTH: usize = 16;

pub struct BedrockBookEditTranslator;

impl PacketTranslator<BookEditPacket> for BedrockBookEditTranslator {
    fn translate(&self, session: &GeyserSession, packet: BookEditPacket) {
        if packet.text.encode_utf16().count() > MAXIMUM_PAGE_EDIT_LENGTH {
            tracing::warn!("Page length greater than server allowed!");
            return;
        }

        let (book, slot) = {
            let inventory = session.player_inventory().read();
            (inventory.item_in_hand().clone(), inventory.held_item_slot())
        };
        if session.identifier(&book).as_deref() != Some("minecraft:writable_book") {
            return;
        }
        let page = packet.page_number as usize;
        if page >= MAXIMUM_PAGE_COUNT {
            tracing::warn!("Edited page is out of acceptable bounds!");
            return;
        }
        if book.has_lost_components() {
            // The server would forget all pages but this one
            InventoryHolderRef::Player.update_slot(session, (36 + slot) as i32);
            return;
        }
        let mut components = book.component_patch().unwrap_or_default();
        let mut pages: Vec<String> = components.get_writable_book().map_or(vec![], |content| {
            content.pages.iter().map(|page| page.raw.clone()).collect()
        });

        let text = || convert_incoming_to_plain_text(&packet.text);
        match packet.action {
            // Inserting shifts every later page along, so the book can only grow up to the limit
            BookEditAction::AddPage if pages.len() >= MAXIMUM_PAGE_COUNT => return,
            BookEditAction::AddPage | BookEditAction::ReplacePage if page >= pages.len() => {
                // Add empty pages in between
                pages.resize(page, String::new());
                pages.push(text());
            }
            BookEditAction::AddPage => pages.insert(page, text()),
            BookEditAction::ReplacePage => {
                let (_, is_whole) = bounded_page(&convert_legacy_message(&pages[page]));
                if !is_whole {
                    // The client only knows the start of this page, so its edit would drop the
                    // rest. It gets the item again instead.
                    InventoryHolderRef::Player.update_slot(session, (36 + slot) as i32);
                    return;
                }
                pages[page] = text();
            }
            BookEditAction::DeletePage => {
                if page < pages.len() {
                    pages.remove(page);
                }
            }
            BookEditAction::SwapPages => {
                let other = packet.secondary_page_number as usize;
                if page < pages.len() && other < pages.len() {
                    pages.swap(page, other);
                }
            }
            // As of JE 1.20.5, client no longer adds title and author on its own
            BookEditAction::SignBook => {}
        }
        // Remove empty pages at the end
        while pages.last().is_some_and(String::is_empty) {
            pages.pop();
        }

        // Update local copy
        let content =
            WritableBookContent { pages: pages.iter().cloned().map(Filterable::new).collect() };
        components.put(
            DataComponentType::WritableBookContent,
            DataComponentValue::WritableBookContent(content),
        );
        let book = GeyserItemStack::with_data_components(book.java_id(), book.amount(), components);
        session.set_player_inventory_item(36 + slot, book);
        InventoryHolderRef::Player.update_inventory(session);

        // The title tells the server that we're signing
        let sign = packet.action == BookEditAction::SignBook;
        let title = sign.then(|| convert_incoming_to_plain_text(&packet.title));
        if title.as_ref().is_some_and(|it| it.encode_utf16().count() > MAXIMUM_TITLE_LENGTH) {
            tracing::warn!("Book title larger than server allows!");
            return;
        }
        let packet = ServerboundEditBookPacket::new(slot as i32, pages, title);
        session.book_edit_cache().set_packet(packet);
        if sign {
            // There won't be any more book updates after this, so we can try sending the edit
            // packet immediately
            session.book_edit_cache().check_for_send(session);
        }
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::InventoryContentPacket;

    use super::*;
    use crate::inventory::updater::container_id;

    fn edit(action: BookEditAction, page: i32, text: &str) -> BookEditPacket {
        BookEditPacket { action, page_number: page, text: text.to_string(), ..Default::default() }
    }

    fn pages(session: &GeyserSession) -> Vec<String> {
        let inventory = session.player_inventory().read();
        let components = inventory.item_in_hand().component_patch().unwrap();
        let book = components.get_writable_book().unwrap();
        book.pages.iter().map(|page| page.raw.clone()).collect()
    }

    fn encoded(pages: &[&str], title: Option<&str>) -> (i32, bytes::Bytes) {
        let pages = pages.iter().map(ToString::to_string).collect();
        let packet = ServerboundEditBookPacket::new(2, pages, title.map(str::to_string));
        let mut buf = bytes::BytesMut::new();
        packet.encode(&mut buf);
        (ServerboundEditBookPacket::PACKET_ID, buf.freeze())
    }

    /// A player who holds a book with these pages in the slot 2
    async fn with_book(pages: &[String]) -> GeyserSession {
        let session = GeyserSession::for_test().await;
        let id = (0..2000)
            .find(|id| {
                let item = GeyserItemStack::new(*id, 1);
                session.identifier(&item).as_deref() == Some("minecraft:writable_book")
            })
            .unwrap();
        let mut components = geyserite_protocol_java::data::DataComponents::default();
        let content =
            WritableBookContent { pages: pages.iter().cloned().map(Filterable::new).collect() };
        components.put(
            DataComponentType::WritableBookContent,
            DataComponentValue::WritableBookContent(content),
        );
        let book = GeyserItemStack::with_data_components(id, 1, components);
        session.player_inventory_mut().set_held_item_slot(2);
        session.set_player_inventory_item(38, book);
        session
    }

    #[tokio::test]
    async fn pages_are_only_changed_if_nothing_gets_lost() {
        // The client only has the start of the first page
        let mut book = vec!["page".to_string(); 100];
        book[0] = "ä".repeat(257);
        book[1] = "ä".repeat(256);
        let session = with_book(&book).await;
        let translate = |packet| BedrockBookEditTranslator.translate(&session, packet);
        session.sent_packets.lock().clear();
        translate(edit(BookEditAction::ReplacePage, 0, "short"));
        assert_eq!(pages(&session), book);
        assert_eq!(session.sent_packets.lock().len(), 1, "it gets the item again");
        translate(edit(BookEditAction::AddPage, 5, "one too many"));
        assert_eq!(pages(&session), book);
        translate(edit(BookEditAction::ReplacePage, 1, "short"));
        book[1] = "short".to_string();
        assert_eq!(pages(&session), book);

        // A book whose pages a broken disk lost
        let lost = session.player_inventory().read().item_in_hand().clone().with_lost_components();
        session.set_player_inventory_item(38, lost);
        let lost = session.player_inventory().read().item_in_hand().clone();
        translate(edit(BookEditAction::ReplacePage, 1, "other"));
        assert_eq!(session.player_inventory().read().item_in_hand(), &lost);

        // Other items have no pages
        session.set_player_inventory_item(38, GeyserItemStack::new(1, 1));
        translate(edit(BookEditAction::AddPage, 0, "text"));
        assert_eq!(session.player_inventory().read().item_in_hand().component_patch(), None);
    }

    #[tokio::test]
    async fn the_client_knows_all_of_a_page_it_can_change() {
        let shown = |session: &GeyserSession| {
            let sent = session.take_sent::<InventoryContentPacket>();
            let sent = sent.iter().rfind(|it| it.container_id == container_id::INVENTORY).unwrap();
            let tag: std::collections::HashMap<String, nbtx::Value> =
                nbtx::from_le_bytes(&mut std::io::Cursor::new(&sent.contents[2].nbt_data)).unwrap();
            format!("{:?}", tag["pages"])
        };
        let session = with_book(&["one".to_string()]).await;
        let full = "a".repeat(255) + "z";
        BedrockBookEditTranslator.translate(&session, edit(BookEditAction::ReplacePage, 0, &full));
        assert!(shown(&session).contains(&full));
        BedrockBookEditTranslator.translate(&session, edit(BookEditAction::ReplacePage, 0, "new"));
        assert_eq!(pages(&session), ["new"]);
        assert!(shown(&session).contains("\u{a7}rnew"));
        // What the client gets can be longer than the page, because every line has its codes
        let lines = "\u{a7}lbold".to_string() + &"\n".repeat(249);
        let session = with_book(std::slice::from_ref(&lines)).await;
        BedrockBookEditTranslator.translate(&session, edit(BookEditAction::ReplacePage, 0, "gone"));
        assert_eq!(pages(&session), [lines]);
    }

    #[tokio::test]
    async fn edits_continue_what_is_in_the_book() {
        let session = with_book(&["one".to_string(), "two".to_string()]).await;
        let translate = |packet| BedrockBookEditTranslator.translate(&session, packet);

        translate(edit(BookEditAction::ReplacePage, 1, "§lzwei"));
        assert_eq!(pages(&session), ["one", "zwei"]);
        translate(edit(BookEditAction::AddPage, 3, "vier"));
        assert_eq!(pages(&session), ["one", "zwei", "", "vier"]);
        translate(edit(BookEditAction::DeletePage, 3, ""));
        assert_eq!(pages(&session), ["one", "zwei"]);
        let swap = BookEditPacket {
            secondary_page_number: 1,
            ..edit(BookEditAction::SwapPages, 0, "")
        };
        translate(swap);
        assert_eq!(pages(&session), ["zwei", "one"]);
        translate(edit(BookEditAction::AddPage, 0, &"a".repeat(1025)));
        translate(edit(BookEditAction::AddPage, 100, "too far"));
        assert_eq!(pages(&session), ["zwei", "one"]);

        // The server only gets the last state
        assert!(session.sent_java_packets.lock().is_empty());
        session.check_book_edit_for_send();
        let sent = std::mem::take(&mut *session.sent_java_packets.lock());
        assert_eq!(sent, [encoded(&["zwei", "one"], None)]);

        // The next one has to wait, even the one that signs
        let title = |title: &str| BookEditPacket {
            title: title.to_string(),
            ..edit(BookEditAction::SignBook, 0, "")
        };
        translate(title("A title that is too long"));
        translate(title("§cNumbers"));
        assert!(session.sent_java_packets.lock().is_empty());
        tokio::time::sleep(std::time::Duration::from_millis(1010)).await;
        session.check_book_edit_for_send();
        assert_eq!(*session.sent_java_packets.lock(), [encoded(&["zwei", "one"], Some("Numbers"))]);
    }
}
