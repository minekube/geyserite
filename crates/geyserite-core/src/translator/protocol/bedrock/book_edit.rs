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
use crate::translator::text::convert_incoming_to_plain_text;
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
        let page = packet.page_number as usize;
        if page >= MAXIMUM_PAGE_COUNT {
            tracing::warn!("Edited page is out of acceptable bounds!");
            return;
        }

        let _turn = session.inventory_turn();
        let (book, slot) = {
            let inventory = session.player_inventory().read();
            (inventory.item_in_hand().clone(), inventory.held_item_slot())
        };
        if book.is_empty() {
            return;
        }
        let mut components = book.component_patch().cloned().unwrap_or_default();
        let mut pages: Vec<String> = components.get_writable_book().map_or(vec![], |content| {
            content.pages.iter().map(|page| page.raw.clone()).collect()
        });

        let text = || convert_incoming_to_plain_text(&packet.text);
        match packet.action {
            BookEditAction::AddPage | BookEditAction::ReplacePage if page >= pages.len() => {
                // Add empty pages in between
                pages.resize(page, String::new());
                pages.push(text());
            }
            BookEditAction::AddPage => pages.insert(page, text()),
            BookEditAction::ReplacePage => pages[page] = text(),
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
    use super::*;
    use crate::translator::inventory::RequestInfo;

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
        let pages = pages.iter().map(|page| page.to_string()).collect();
        let packet = ServerboundEditBookPacket::new(2, pages, title.map(str::to_string));
        let mut buf = bytes::BytesMut::new();
        packet.encode(&mut buf);
        (ServerboundEditBookPacket::PACKET_ID, buf.freeze())
    }

    #[tokio::test]
    async fn edits_continue_what_is_in_the_book() {
        let session = GeyserSession::for_test().await;
        let id = (0..2000)
            .find(|id| {
                let item = GeyserItemStack::new(*id, 1);
                session.identifier(&item).as_deref() == Some("minecraft:writable_book")
            })
            .unwrap();
        let mut components = geyserite_protocol_java::data::DataComponents::default();
        let content = WritableBookContent {
            pages: ["one", "two"].map(|page| Filterable::new(page.to_string())).to_vec(),
        };
        components.put(
            DataComponentType::WritableBookContent,
            DataComponentValue::WritableBookContent(content),
        );
        let book = GeyserItemStack::with_data_components(id, 1, components);
        session.player_inventory_mut().set_held_item_slot(2);
        session.set_player_inventory_item(38, book);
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
