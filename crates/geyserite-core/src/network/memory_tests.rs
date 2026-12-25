//! What packets of a Java server need in memory at most, compared with their bytes

use bytes::{Bytes, BytesMut};
use geyserite_protocol_java::data::{CommandParser, DataComponentType, ParticleType};
use geyserite_protocol_java::memory::MAX_PACKET_MEMORY;
use geyserite_protocol_java::packet::write_varint;
use geyserite_protocol_java::packets::clientbound::*;
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::state::ProtocolState;
use geyserite_protocol_java::MINECRAFT_CODEC;

use crate::test_allocator::peak;

/// The largest packet that a compressed connection has
const MAX_PACKET: usize = 8 << 20;

/// Reads a packet of the game. Returns the memory that this needs, and whether it could be read.
fn read<P: MinecraftPacket>(data: Vec<u8>) -> (usize, bool) {
    let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap();
    let id = registry.get_clientbound_id::<P>().expect("a packet of the game");
    let mut data = Bytes::from(data);
    let mut is_ok = false;
    let bytes = peak(|| is_ok = registry.create_clientbound_packet(id, &mut data).is_ok());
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
    let name = |index: u32| [0, 6, 12, 18].map(|shift| b'0' + (index >> shift & 63) as u8);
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
        ("container: items with a component", read::<ClientboundContainerSetContentPacket>(same(&[0, 0], &glider, &[0]))),
        ("slot: items in a bundle", read::<ClientboundContainerSetSlotPacket>(same(&[&[0, 0, 0, 0][..], &bundle].concat(), &[1, 1, 0, 0], &[]))),
        ("slot: items with a component in a bundle", read::<ClientboundContainerSetSlotPacket>(same(&[&[0, 0, 0, 0][..], &bundle].concat(), &glider, &[]))),
        ("slot: patterns of a banner", read::<ClientboundContainerSetSlotPacket>(same(&[&[0, 0, 0, 0][..], &banner].concat(), &[1, 0], &[]))),
        ("recipes: item sets", read::<ClientboundUpdateRecipesPacket>(same(&[], &[0, 0], &[0]))),
        ("recipes: stonecutter", read::<ClientboundUpdateRecipesPacket>(same(&[0], &[1, 0], &[]))),
        ("recipe book: ingredients", read::<ClientboundRecipeBookAddPacket>(same(&[1, 0, 0], &[0], &[0; 7]))),
        ("recipe book: ingredients in each other", read::<ClientboundRecipeBookAddPacket>(same(&[1, 0, 0], &[9, 0, 0], &[0; 7]))),
        ("entity data: numbers", read::<ClientboundSetEntityDataPacket>([[0].repeat(size / 3 * 3 + 1), vec![0xFF]].concat())),
        ("entity data: particles", read::<ClientboundSetEntityDataPacket>(same(&[0, 0, 17], &[ParticleType::Bubble.id() as u8], &[0xFF]))),
        ("equipment", read::<ClientboundSetEquipmentPacket>([vec![0], [0x80, 0].repeat(size / 2 - 2), vec![0, 0]].concat())),
        ("advancements: requirements", read::<ClientboundUpdateAdvancementsPacket>(same(&[0, 1, 0, 0, 0], &[0], &[0; 12]))),
        ("players: properties", read::<ClientboundPlayerInfoUpdatePacket>(same(&player, &[0, 0, 0], &[]))),
        ("players", read::<ClientboundPlayerInfoUpdatePacket>(same(&[0], &[0; 16], &[]))),
        ("tags", read::<ClientboundUpdateTagsPacket>(list(&[1, 1, b'a'], &tags, 6, &[]))),
        ("statistics", read::<ClientboundAwardStatsPacket>(list(&[], &statistics, 5, &[]))),
        ("chunk: light", read::<ClientboundLevelChunkWithLightPacket>(same(&[0; 15], &[0], &[0]))),
        ("blocks", read::<ClientboundSectionBlocksUpdatePacket>(same(&[0; 8], &[0], &[]))),
        ("chunk: block entities", read::<ClientboundLevelChunkWithLightPacket>(same(&[0; 10], &[0; 5], &[0; 6]))),
        ("map: icons", read::<ClientboundMapItemDataPacket>(same(&[0, 0, 0, 1], &[0; 5], &[0]))),
        ("team: players", read::<ClientboundSetPlayerTeamPacket>(same(&[0, 3], &[0], &[]))),
        ("passengers", read::<ClientboundSetPassengersPacket>(same(&[0], &[0], &[]))),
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
fn large_command_trees_have_room() {
    // Fifty times as many nodes as vanilla has
    let node = [&[1, 3, 1, 1, 1, 8][..], b"teleport"].concat();
    let (bytes, is_ok) = read::<ClientboundCommandsPacket>(list(&[], &node.repeat(100_000), node.len(), &[0]));
    assert!(is_ok, "{bytes} bytes");
}
