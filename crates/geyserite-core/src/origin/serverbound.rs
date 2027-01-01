//! The positions in the packets for the Java server
//!
//! They are moved in the finished bytes, as many places in the session send packets, and all of them end in
//! `send_raw_java`. The test `every_packet_is_decided` has a list of all others.
//!
//! No Java counterpart: Geyser always shows the client the real positions.

use std::sync::LazyLock;

use bytes::{Bytes, BytesMut};
use geyserite_protocol_java::packet::{read_varint, RawPacket};
use geyserite_protocol_java::packets::serverbound::*;
use geyserite_protocol_java::packets::*;
use geyserite_protocol_java::{ProtocolState, MINECRAFT_CODEC};

use super::Shift;

/// What is a place in the world in a packet
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// Three doubles at the start
    Point,
    /// The same after a VarInt
    PointAfterNumber,
    /// A block at the start
    Block,
    /// The same after a VarInt
    BlockAfterNumber,
    /// The same, but only if the action is about a block. It is 0 0 0 otherwise, as Java sends it.
    BlockOfAction,
}

macro_rules! places {
    ($($packet:ident: $place:ident),* $(,)?) => {
        /// By the id of the packet
        static PLACES: LazyLock<Vec<Option<Place>>> = LazyLock::new(|| {
            let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).expect("there is a game");
            let mut places = Vec::new();
            $(
                let id = registry.get_serverbound_id::<$packet>().expect("the packet is one of the game") as usize;
                places.resize(places.len().max(id + 1), None);
                places[id] = Some(Place::$place);
            )*
            places
        });
    };
}

places! {
    ServerboundAcceptTeleportationPacket: PointAfterNumber,
    ServerboundMovePlayerPosPacket: Point,
    ServerboundMovePlayerPosRotPacket: Point,
    ServerboundMoveVehiclePacket: Point,
    ServerboundPlayerActionPacket: BlockOfAction,
    ServerboundUseItemOnPacket: BlockAfterNumber,
    ServerboundBlockEntityTagQueryPacket: BlockAfterNumber,
    ServerboundPickItemFromBlockPacket: Block,
    ServerboundSignUpdatePacket: Block,
    ServerboundSetCommandBlockPacket: Block,
    ServerboundSetStructureBlockPacket: Block,
    ServerboundSetJigsawBlockPacket: Block,
    ServerboundJigsawGeneratePacket: Block,
    ServerboundSetTestBlockPacket: Block,
    ServerboundTestInstanceBlockActionPacket: Block,
}

pub(super) fn place(id: i32) -> Option<Place> {
    PLACES.get(usize::try_from(id).ok()?).copied().flatten()
}

/// Moves the position in a packet of the game
pub fn shift(packet: &mut RawPacket, by: Shift) {
    let Some(place) = place(packet.id) else { return };
    let mut rest = packet.data.clone();
    if matches!(place, Place::PointAfterNumber | Place::BlockAfterNumber | Place::BlockOfAction) {
        let Ok(number) = read_varint(&mut rest) else { return };
        if place == Place::BlockOfAction && !is_about_a_block(number) {
            return;
        }
    }
    let start = packet.data.len() - rest.len();
    let moved = match place {
        Place::Point | Place::PointAfterNumber => shift_point(&rest, by),
        Place::Block | Place::BlockAfterNumber | Place::BlockOfAction => shift_block(&rest, by),
    };
    // One that is too short is as wrong as before
    let Some(moved) = moved else { return };
    let mut data = BytesMut::from(&*packet.data);
    data[start..start + moved.len()].copy_from_slice(&moved);
    packet.data = data.freeze();
}

/// Starting, ending or finishing to break a block, or its next side
fn is_about_a_block(action: i32) -> bool {
    [
        PlayerActionStatus::StartedDigging,
        PlayerActionStatus::ChangeDigDirection,
        PlayerActionStatus::CancelledDigging,
        PlayerActionStatus::FinishedDigging,
    ]
    .iter()
    .any(|it| *it as i32 == action)
}

fn shift_point(data: &Bytes, by: Shift) -> Option<Vec<u8>> {
    let (numbers, _) = data.first_chunk::<24>()?.as_chunks::<8>();
    let point = by.point([numbers[0], numbers[1], numbers[2]].map(f64::from_be_bytes));
    Some(point.into_iter().flat_map(f64::to_be_bytes).collect())
}

/// 26 bits for x, 26 for z and 12 for y
fn shift_block(data: &Bytes, by: Shift) -> Option<Vec<u8>> {
    let packed = i64::from_be_bytes(*data.first_chunk()?);
    let (x, y, z) = ((packed >> 38) as i32, (packed << 52 >> 52) as i32, (packed << 26 >> 38) as i32);
    let (x, y, z) = by.block((x, y, z));
    let packed = (i64::from(x) & 0x3FF_FFFF) << 38 | (i64::from(z) & 0x3FF_FFFF) << 12 | i64::from(y) & 0xFFF;
    Some(packed.to_be_bytes().to_vec())
}
