//! The deepest packets that a Java server can send, on threads as small as the real ones

use std::sync::Arc;

use bytes::Bytes;
use geyserite_protocol_java::data::DataComponentType::{self, *};
use geyserite_protocol_java::data::{BlockEntityType, EntityType, ParticleType};
use geyserite_protocol_java::nesting::MAX_NESTING;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::*;
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::state::ProtocolState;
use geyserite_protocol_java::MINECRAFT_CODEC;

use super::java_handler::JavaPacketHandler;
use crate::item::hashing::data_component_hashers::hash_stack;
use crate::level::block::java_block::state;
use crate::session::dialog::Dialog;
use crate::session::GeyserSession;
use crate::translator::level::block::entity::update_test_chunk;

/// What tokio gives to the threads that handle packets
const STACK: usize = 2 * 1024 * 1024;

/// Lists and compounds in the one of the packet
const MAX_NBT: usize = 512;

struct Server {
    session: Arc<GeyserSession>,
}

impl Server {
    /// Handles a packet of the game. Returns whether it could be read.
    fn send<P: MinecraftPacket + 'static>(&self, data: Vec<u8>) -> bool {
        let data = Bytes::from(data);
        let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap();
        let id = registry.get_clientbound_id::<P>().expect("a packet of the game");
        let mut rest = data.clone();
        let read = P::deserialize(&mut rest);
        assert!(read.is_err() || rest.is_empty(), "{} bytes too many", rest.len());
        JavaPacketHandler::new(self.session.clone()).handle_packet(&RawPacket::new(id, data));
        assert!(!self.session.is_closed(), "the packet is lost, but nobody has to leave");
        read.is_ok()
    }
}

/// An item with others in it. The last one has NBT that is as deep as possible.
fn item(around: DataComponentType, depth: usize) -> Vec<u8> {
    let custom_data = [&[1, 1, 1, 0, CustomData as u8][..], &compounds(MAX_NBT, &[])].concat();
    (1..depth).fold(custom_data, |item, _| {
        let value = match around {
            BundleContents => [&[1][..], &item].concat(),
            Container => [&[1, 1][..], &item].concat(),
            UseRemainder => item,
            other => panic!("{other:?} isn't tested"),
        };
        [&[1, 1, 1, 0, around as u8][..], &value].concat()
    })
}

/// Texts in each other, which are empty except for the last one with this content
fn compounds(depth: usize, content: &[u8]) -> Vec<u8> {
    let mut nbt = vec![10];
    nbt.extend(b"\x08\0\x04text\0\0\x0a\0\x05extra".repeat(depth - 1));
    nbt.extend(content);
    nbt.extend(vec![0; depth]);
    nbt
}

/// The test ends the process if the stack is too small
fn on_a_small_stack(test: impl FnOnce(&Server) + Send + 'static) {
    let run = async {
        let session = GeyserSession::shared_for_test().await;
        session.set_logged_in(true);
        session.connect();
        session.set_spawned(true);
        let server = Server { session };
        // The items are bundles
        let tag = b"\x01\x0eminecraft:item\x01\x11minecraft:bundles\x01\x01";
        assert!(server.send::<ClientboundUpdateTagsPacket>(tag.to_vec()));
        test(&server);
    };
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let thread = std::thread::Builder::new().stack_size(STACK);
    thread.spawn(move || runtime.block_on(run)).unwrap().join().unwrap();
}

#[test]
fn items_end_before_the_stack_does() {
    for around in [BundleContents, Container, UseRemainder] {
        on_a_small_stack(move |server| {
            let slot = |depth| {
                let packet = [&[0, 1, 0, 36][..], &item(around, depth)].concat();
                server.send::<ClientboundContainerSetSlotPacket>(packet)
            };
            assert!(slot(MAX_NESTING));
            {
                let inventory = server.session.player_inventory().read();
                let held = inventory.get_item(36);
                assert!(!held.is_empty());
                assert!(hash_stack(&server.session.java_registries(), held).is_some());
            }
            // The same again compares both
            assert!(slot(MAX_NESTING));
            assert!(!slot(MAX_NESTING + 1));
            assert!(!slot(5000));
            assert!(!server.session.player_inventory().read().get_item(36).is_empty());

            let cursor = |depth| server.send::<ClientboundSetCursorItemPacket>(item(around, depth));
            assert!(cursor(MAX_NESTING));
            assert!(!cursor(5000));
        });
    }
}

#[test]
fn entities_end_before_the_stack_does() {
    on_a_small_stack(|server| {
        let item = |depth| item(BundleContents, depth);
        for (id, (kind, metadata)) in
            [(EntityType::Item, 8), (EntityType::ItemFrame, 9), (EntityType::ItemDisplay, 23)].into_iter().enumerate()
        {
            let id = id as u8 + 5;
            let entity = [&[id][..], &[id; 16], &[kind as u8], &[0; 24 + 1 + 3 + 1]].concat();
            assert!(server.send::<ClientboundAddEntityPacket>(entity));
            let data = |depth| {
                let packet = [&[id, metadata, 7][..], &item(depth), &[0xff]].concat();
                server.send::<ClientboundSetEntityDataPacket>(packet)
            };
            assert!(data(MAX_NESTING), "{kind:?}");
            assert!(!data(5000), "{kind:?}");
        }
        let zombie = [&[20][..], &[20; 16], &[EntityType::Zombie as u8 | 0x80, 1], &[0; 24 + 1 + 3 + 1]].concat();
        assert!(server.send::<ClientboundAddEntityPacket>(zombie));
        for slot in 0..6 {
            let equipment = |depth| [&[20, slot][..], &item(depth)].concat();
            assert!(server.send::<ClientboundSetEquipmentPacket>(equipment(MAX_NESTING)));
            assert!(!server.send::<ClientboundSetEquipmentPacket>(equipment(5000)));
        }
        let particle = |depth| [&[ParticleType::Item as u8][..], &item(depth), &[0; 2 + 24 + 24], &[1, 0]].concat();
        assert!(server.send::<ClientboundLevelParticlesPacket>(particle(MAX_NESTING)));
        assert!(!server.send::<ClientboundLevelParticlesPacket>(particle(5000)));
    });
}

#[test]
fn recipes_and_trades_end_before_the_stack_does() {
    on_a_small_stack(|server| {
        // Composites in each other, and an item in the last one
        let display = |depth: usize, items: usize| {
            [&[10, 1].repeat(depth - 1)[..], &[5], &item(BundleContents, items)].concat()
        };
        let half = MAX_NESTING / 2;
        let limits = [(half, half, true), (half, half + 1, false), (MAX_NESTING - 1, 1, true), (5000, 1, false)];
        for (depth, items, readable) in limits {
            let display = display(depth, items);
            // Shapeless with one ingredient, result and station, or with the item as the result
            let entry = |ingredient: &[u8], result: &[u8]| {
                [&[1, 1, 0, 1][..], ingredient, result, &[0, 0, 0, 0, 0, 1]].concat()
            };
            for packet in [entry(&display, &[4, 1]), entry(&[4, 1], &display)] {
                assert_eq!(server.send::<ClientboundRecipeBookAddPacket>(packet), readable);
            }
            let stonecutter = [&[0, 1, 2, 1][..], &display].concat();
            assert_eq!(server.send::<ClientboundUpdateRecipesPacket>(stonecutter), readable);
        }

        let title = b"\x08\0\x01a";
        let screen = [&[1, 19][..], title].concat();
        assert!(server.send::<ClientboundOpenScreenPacket>(screen));
        for (depth, readable) in [(MAX_NESTING, true), (5000, false)] {
            let cost = [&[1, 1, 1][..], &item(BundleContents, depth)[4..]].concat();
            let numbers = [0; 1 + 4 * 6];
            let offers = [&[1, 1][..], &cost, &item(Container, depth), &[0], &numbers, &[1, 0, 0, 0]].concat();
            assert_eq!(server.send::<ClientboundMerchantOffersPacket>(offers), readable);

            let icon = item(BundleContents, depth);
            let advancement = [&[0, 1, 1, b'a', 0, 1][..], title, title, &icon, &[0; 1 + 4 + 8], &[0; 5]].concat();
            assert_eq!(server.send::<ClientboundUpdateAdvancementsPacket>(advancement), readable);
        }
    });
}

#[test]
fn texts_end_before_the_stack_does() {
    on_a_small_stack(|server| {
        let text = |depth| compounds(depth, b"\x08\0\x04text\0\x01a");
        for (text, readable) in [(text(MAX_NBT), true), (text(MAX_NBT + 2), false), (text(100_000), false)] {
            let chat = [&text[..], &[0]].concat();
            assert_eq!(server.send::<ClientboundSystemChatPacket>(chat), readable);
            let boss_bar = [&[1; 16][..], &[0], &text, &[0; 4 + 1 + 1 + 1]].concat();
            assert_eq!(server.send::<ClientboundBossEventPacket>(boss_bar), readable);
            let objective = [&[1, b'a', 0][..], &text, &[0, 0]].concat();
            assert_eq!(server.send::<ClientboundSetObjectivePacket>(objective), readable);
            let screen = [&[1, 2][..], &text].concat();
            assert_eq!(server.send::<ClientboundOpenScreenPacket>(screen), readable);
            // Every type of a block entity gets it
            for kind in 0..45 {
                let block_entity = [&[0; 8][..], &[kind], &text].concat();
                assert_eq!(server.send::<ClientboundBlockEntityDataPacket>(block_entity), readable);
            }
        }
    });
}

#[test]
fn dialogs_end_before_the_stack_does() {
    // Lists with one dialog, and the last one has a text
    let dialog = |depth: usize, text: usize| {
        let title = [&b"\x0a\0\x05title"[..], &compounds(text, b"\x08\0\x04text\0\x01a")[1..]].concat();
        let notice = [&title[..], b"\x08\0\x04type\0\x06notice\0"].concat();
        let list = b"\x08\0\x04type\0\x0bdialog_list\x09\0\x07dialogs\x0a\0\0\0\x01";
        let mut nbt = vec![0, 10];
        nbt.extend(list.repeat(depth - 1));
        nbt.extend(notice);
        nbt.extend(vec![0; depth - 1]);
        nbt
    };
    on_a_small_stack(move |server| {
        let registries = server.session.java_registries();
        // Each list takes two levels of the NBT
        let text = MAX_NBT - 2 * MAX_NESTING;
        assert!(server.send::<ClientboundShowDialogGamePacket>(dialog(MAX_NESTING, text)));
        let packet = ClientboundShowDialogGamePacket::deserialize(&mut dialog(MAX_NESTING, text).into()).unwrap();
        assert!(Dialog::from_holder(&registries, &packet.dialog).is_ok());
        let packet = ClientboundShowDialogGamePacket::deserialize(&mut dialog(MAX_NESTING + 1, 1).into()).unwrap();
        assert!(Dialog::from_holder(&registries, &packet.dialog).is_err());
        assert!(server.send::<ClientboundShowDialogGamePacket>(dialog(MAX_NESTING + 1, 1)));
        assert!(!server.send::<ClientboundShowDialogGamePacket>(dialog(5000, 1)));
    });
}

#[test]
fn a_page_with_many_decorations_is_only_empty() {
    on_a_small_stack(|server| {
        let book = server.session.item_mappings().get_by_identifier("minecraft:writable_book").unwrap().java_id;
        let mut packet = vec![0, 1, 0, 36, 1];
        packet.extend([book as u8 | 0x80, (book >> 7) as u8, 1, 0, WritableBookContent as u8, 1]);
        // With a space, or it is a single word for Gson
        let page = "§la ".repeat(8000);
        let length = page.len();
        packet.extend([length as u8 | 0x80, (length >> 7) as u8 | 0x80, (length >> 14) as u8]);
        packet.extend(page.as_bytes());
        packet.push(0);
        assert!(server.send::<ClientboundContainerSetSlotPacket>(packet));
        assert!(!server.session.player_inventory().read().get_item(36).is_empty());
    });
}

#[test]
fn items_in_nbt_end_before_the_stack_does() {
    let name = |tag: u8, name: &str| [&[tag, 0, name.len() as u8], name.as_bytes()].concat();
    // Without its end. The components are {charged_projectiles: [item]} or {pot_decorations: {back: item}}.
    let item = |id: &str| [name(8, "id"), name(0, id)[1..].to_vec(), name(3, "count"), vec![0, 0, 0, 1]].concat();
    let crossbow = [item("crossbow"), name(10, "components"), name(9, "charged_projectiles"), vec![10, 0, 0, 0, 1]];
    let pot = [item("decorated_pot"), name(10, "components"), name(10, "pot_decorations"), name(10, "back")];
    for (start, end) in [(crossbow.concat(), 2), (pot.concat(), 3)] {
        // As many levels as NBT may have, except for the ones around the item
        for depth in [2, (MAX_NBT - 4) / 3] {
            let items = [start.repeat(depth), item("arrow"), vec![0; depth * end + 1]].concat();
            on_a_small_stack(move |server| {
                let shelf = [&[10][..], &name(9, "Items"), &[10, 0, 0, 0, 1], &items, &[0]].concat();
                let vault = [&[10][..], &name(10, "shared_data"), &name(10, "display_item"), &items, &[0, 0]].concat();
                for (kind, block, nbt) in
                    [(BlockEntityType::Shelf, "oak_shelf", shelf), (BlockEntityType::Vault, "vault", vault)]
                {
                    update_test_chunk(&server.session, state(block, &[]), (0, 0, 0));
                    let packet = [&[0; 8][..], &[kind as u8], &nbt].concat();
                    server.session.sent_packets.lock().clear();
                    assert!(server.send::<ClientboundBlockEntityDataPacket>(packet));
                    assert_eq!(server.session.sent_packets.lock().len(), 1, "{kind:?} {depth}");
                }
            });
        }
    }
}
