//! What packets of a Java server need in memory at most, compared with their bytes

use bytes::{Bytes, BytesMut};
use geyserite_protocol_java::data::{CommandParser, DataComponentType, ParticleType};
use geyserite_protocol_java::memory::MAX_PACKET_MEMORY;
use geyserite_protocol_java::packet::write_varint;
use geyserite_protocol_java::packets::clientbound::*;
use geyserite_protocol_java::registry::MinecraftPacket;

use crate::test_allocator::peak;

/// The largest packet that a compressed connection has
const MAX_PACKET: usize = 8 << 20;

/// Reads a packet as the handlers do. Returns the memory that this needs, and whether it could be read.
fn read<P: MinecraftPacket>(data: Vec<u8>) -> (usize, bool) {
    let mut data = Bytes::from(data);
    let mut is_ok = false;
    let bytes = peak(|| is_ok = super::java_packet::read::<P>(&mut data).is_ok());
    (bytes as usize, is_ok)
}

/// A list of the elements, which have the same size, with their number in front
fn list(start: &[u8], elements: &[u8], size: usize, end: &[u8]) -> Vec<u8> {
    let mut count = BytesMut::new();
    write_varint(&mut count, (elements.len() / size) as i32);
    [start, &count, elements, end].concat()
}

/// Packets with as much as possible in few bytes
fn worst_packets(size: usize) -> Vec<(&'static str, (usize, bool))> {
    let same = |start: &[u8], element: &[u8], end: &[u8]| {
        list(start, &element.repeat((size - 64) / element.len()), element.len(), end)
    };
    // The keys of a map have to be different. There are no more of them than this.
    let count = (size / 6).min(1 << 20) as u32;
    let number = |index: u32| [index as u8 | 0x80, (index >> 7) as u8 | 0x80, (index >> 14) as u8];
    // Only of characters that a key can have
    let name =
        |index: u32| [0, 5, 10, 15].map(|shift| b"0123456789abcdefghijklmnopqrstuv"[(index >> shift & 31) as usize]);
    let tags: Vec<u8> = (0..count).flat_map(|index| [&[4][..], &name(index), &[0]].concat()).collect();
    let statistics: Vec<u8> = (0..count).flat_map(|index| [&[0][..], &number(index), &[0]].concat()).collect();
    // One item with a component that needs no data
    let glider = [1, 1, 1, 0, DataComponentType::Glider as u8];
    let banner = [1, 1, 1, 0, DataComponentType::BannerPatterns as u8];
    let bundle = [1, 1, 1, 0, DataComponentType::BundleContents as u8];
    let suggestions = [1, 0x12, 0, 1, b'a', CommandParser::GameProfile as u8, 4];
    let mut player = vec![1, 1];
    player.extend([0; 17]);
    vec![
        ("commands: nodes", read::<ClientboundCommandsPacket>(same(&[], &[0, 0], &[0]))),
        ("commands: suggestions", read::<ClientboundCommandsPacket>(same(&suggestions, &[0], &[0]))),
        ("container: empty items", read::<ClientboundContainerSetContentPacket>(same(&[0, 0], &[0], &[0]))),
        (
            "container: items with a component",
            read::<ClientboundContainerSetContentPacket>(same(&[0, 0], &glider, &[0])),
        ),
        (
            "slot: items in a bundle",
            read::<ClientboundContainerSetSlotPacket>(same(&[&[0, 0, 0, 0][..], &bundle].concat(), &[1, 1, 0, 0], &[])),
        ),
        (
            "slot: items with a component in a bundle",
            read::<ClientboundContainerSetSlotPacket>(same(&[&[0, 0, 0, 0][..], &bundle].concat(), &glider, &[])),
        ),
        (
            "slot: patterns of a banner",
            read::<ClientboundContainerSetSlotPacket>(same(&[&[0, 0, 0, 0][..], &banner].concat(), &[1, 0], &[])),
        ),
        ("recipes: item sets", read::<ClientboundUpdateRecipesPacket>(same(&[], &[0, 0], &[0]))),
        ("recipes: stonecutter", read::<ClientboundUpdateRecipesPacket>(same(&[0], &[1, 0], &[]))),
        ("recipe book: ingredients", read::<ClientboundRecipeBookAddPacket>(same(&[1, 0, 0], &[0], &[0; 7]))),
        (
            "recipe book: ingredients in each other",
            read::<ClientboundRecipeBookAddPacket>(same(&[1, 0, 0], &[9, 0, 0], &[0; 7])),
        ),
        (
            "entity data: numbers",
            read::<ClientboundSetEntityDataPacket>([[0].repeat(size / 3 * 3 + 1), vec![0xFF]].concat()),
        ),
        (
            "entity data: particles",
            read::<ClientboundSetEntityDataPacket>(same(&[0, 0, 17], &[ParticleType::Bubble.id() as u8], &[0xFF])),
        ),
        (
            "equipment",
            read::<ClientboundSetEquipmentPacket>([vec![0], [0x80, 0].repeat(size / 2 - 2), vec![0, 0]].concat()),
        ),
        (
            "advancements: requirements",
            read::<ClientboundUpdateAdvancementsPacket>(same(&[0, 1, 0, 0, 0], &[0], &[0; 12])),
        ),
        ("players: properties", read::<ClientboundPlayerInfoUpdatePacket>(same(&player, &[0, 0, 0], &[]))),
        ("players", read::<ClientboundPlayerInfoUpdatePacket>(same(&[0], &[0; 16], &[]))),
        ("tags", read::<ClientboundUpdateTagsPacket>(list(&[1, 1, b'a'], &tags, 6, &[]))),
        ("statistics", read::<ClientboundAwardStatsPacket>(list(&[], &statistics, 5, &[]))),
        ("chunk: light", read::<ClientboundLevelChunkWithLightPacket>(same(&[0; 15], &[0], &[0]))),
        ("blocks", read::<ClientboundSectionBlocksUpdatePacket>(same(&[0; 8], &[0], &[]))),
        ("chunk: block entities", read::<ClientboundLevelChunkWithLightPacket>(same(&[0; 10], &[0; 5], &[0; 6]))),
        ("map: icons", read::<ClientboundMapItemDataPacket>(same(&[0, 0, 0, 1], &[0; 5], &[0]))),
        ("team: players", read::<ClientboundSetPlayerTeamPacket>(same(&[0, 3], &[0], &[]))),
        (
            "chat: parameters",
            read::<ClientboundDisguisedChatPacket>(same(&[8, 0, 0, 0, 0], &[0], &[10, 0, 0, 0, 10, 0, 8, 0, 0, 0])),
        ),
        ("passengers", read::<ClientboundSetPassengersPacket>(same(&[0], &[0], &[]))),
    ]
}

/// The name of a field in NBT, or a text
fn name(text: &str) -> Vec<u8> {
    [&(text.len() as u16).to_be_bytes()[..], text.as_bytes()].concat()
}

/// An array or a list in NBT, for which the start has the type of its elements
fn nbt_list(start: &[u8], element: &[u8], count: usize) -> Vec<u8> {
    [start, &(count as i32).to_be_bytes(), &element.repeat(count)].concat()
}

/// Texts that become much more when they are read, or turned into JSON
fn worst_texts() -> Vec<(&'static str, Vec<u8>)> {
    // One tag has at most 2 MiB
    let fill = |start: &[u8], element: &[u8]| nbt_list(start, element, ((2 << 20) - 256) / element.len());
    let translate = [&[10, 8][..], &name("translate"), &[0, 0, 9], &name("with")].concat();
    let player = [&[10, 10][..], &name("player"), &[9], &name("properties")].concat();
    let dialog = [
        &[10, 8][..],
        &name("text"),
        &[0, 0, 10],
        &name("click_event"),
        &[8],
        &name("action"),
        &name("show_dialog"),
        &[10],
        &name("dialog"),
    ]
    .concat();
    let map = [&[8][..], &name("text"), &[0, 0, 0]].concat();
    let control_characters = name(&"\u{1}".repeat(60_000));
    vec![
        ("texts", fill(&[9, 8], &[0, 0])),
        ("bytes", fill(&[9, 1], &[0])),
        ("maps", fill(&[9, 10], &[0])),
        ("texts in maps", fill(&[9, 10], &map)),
        ("texts in lists", fill(&[9, 9], &[8, 0, 0, 0, 1, 0, 0])),
        ("long texts", fill(&[9, 8], &control_characters)),
        ("arguments", [fill(&[&translate[..], &[1]].concat(), &[0]), vec![0]].concat()),
        ("properties of a head", [fill(&[&player[..], &[10]].concat(), &[0]), vec![0, 0]].concat()),
        ("numbers of a dialog", [fill(&[&dialog[..], &[7, 0, 0]].concat(), &[0]), vec![0, 0, 0]].concat()),
        ("maps of a dialog", [fill(&[&dialog[..], &[9, 0, 0, 10]].concat(), &[1, 0, 0, 0, 0]), vec![0, 0, 0]].concat()),
    ]
}

#[test]
fn small_packets_with_much_in_them_can_be_read() {
    for (name, (_, is_ok)) in worst_packets(64 << 10) {
        assert!(is_ok, "{name}");
    }
}

#[test]
fn no_packet_needs_far_more_memory_than_it_has_bytes() {
    for (name, (bytes, _)) in worst_packets(MAX_PACKET) {
        // What a value of a list has on its own isn't counted, but only its bytes can be in there
        assert!(bytes < MAX_PACKET_MEMORY + 2 * MAX_PACKET, "{name} needs {bytes} bytes");
    }
}

#[test]
fn no_text_needs_far_more_memory_than_a_packet_may() {
    for (name, text) in worst_texts() {
        let (bytes, is_ok) = read::<ClientboundSystemChatPacket>([&text[..], &[0]].concat());
        // Not counted are the bytes of the texts themselves, which are in NBT, JSON and then the text of that
        assert!(bytes < 2 * MAX_PACKET_MEMORY, "{name} needs {bytes} bytes");
        assert_eq!(is_ok, name == "long texts", "{name}");
    }
}

#[test]
fn a_menu_full_of_colors_has_room() {
    // Each item has 20 lines, in which each of the 30 letters has another color
    let color = [&[8][..], &name("color"), &name("#12AB34"), &[1], &name("italic"), &[0]].concat();
    let letter = [&[8][..], &name("text"), &name("a"), &color, &[0]].concat();
    let line = [&[10, 8][..], &name("text"), &[0, 0, 9], &name("extra"), &nbt_list(&[10], &letter, 30), &[0]].concat();
    let item = [&[1, 1, 1, 0, DataComponentType::Lore as u8, 20][..], &line.repeat(20)].concat();
    let (bytes, is_ok) =
        read::<ClientboundContainerSetContentPacket>(list(&[0, 0], &item.repeat(90), item.len(), &[0]));
    assert!(is_ok, "{bytes} bytes");
}

#[test]
fn chests_full_of_shulker_boxes_have_room() {
    let text = |text: &str| [&[8][..], &name(text)].concat();
    let line = text(&"A long line of what this item can do. ".repeat(2));
    let components = [
        &[DataComponentType::CustomName as u8][..],
        &text("The sword of a hero"),
        &[DataComponentType::Lore as u8, 5],
        &line.repeat(5),
        &[DataComponentType::Enchantments as u8, 8],
        &(1..=8).flat_map(|id| [id, 5]).collect::<Vec<_>>(),
        &[DataComponentType::MaxDamage as u8, 100],
        &[DataComponentType::Damage as u8, 5],
        &[DataComponentType::Unbreakable as u8],
        &[DataComponentType::RepairCost as u8, 1],
        &[DataComponentType::EnchantmentGlintOverride as u8, 1],
        &[DataComponentType::CustomModelData as u8, 1, 0, 0, 0, 0, 0, 0, 0],
        &[DataComponentType::ItemModel as u8, 11],
        b"heroes:mace",
    ]
    .concat();
    let item = [&[1, 1, 1, 10, 0][..], &components].concat();
    let shulker_box = [&[1, 1, 1, 0, DataComponentType::Container as u8, 27][..], &item.repeat(27)].concat();
    // Twice as many as the slots of a double chest and the player
    let slots = shulker_box.repeat(2 * 90);
    let (bytes, is_ok) = read::<ClientboundContainerSetContentPacket>(list(&[0, 0], &slots, shulker_box.len(), &[0]));
    assert!(is_ok, "{bytes} bytes");
}

#[test]
fn large_command_trees_have_room() {
    // Fifty times as many nodes as vanilla has
    let node = [&[1, 3, 1, 1, 1, 8][..], b"teleport"].concat();
    let (bytes, is_ok) = read::<ClientboundCommandsPacket>(list(&[], &node.repeat(100_000), node.len(), &[0]));
    assert!(is_ok, "{bytes} bytes");
}
