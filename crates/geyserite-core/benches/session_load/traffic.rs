//! What a Java server sends

#[path = "real.rs"]
pub mod real;

use std::sync::OnceLock;

use bytes::{BufMut, BytesMut};
use geyserite_core::level::block::java_block::JavaBlock;
use geyserite_core::level::block::BlockState;
use geyserite_protocol_java::data::chunk::BitStorage;
use geyserite_protocol_java::data::EntityType;
use geyserite_protocol_java::packet::{write_varint, RawPacket};
use geyserite_protocol_java::packets::clientbound::{
    BlockChangeEntry, BlockPos, ClientboundAddEntityPacket, ClientboundBlockEventPacket, ClientboundBlockUpdatePacket,
    ClientboundLevelChunkWithLightPacket, ClientboundMoveEntityPosRotPacket, ClientboundRemoveEntitiesPacket,
    ClientboundRotateHeadPacket, ClientboundSectionBlocksUpdatePacket, ClientboundSetDisplayObjectivePacket,
    ClientboundSetEntityDataPacket, ClientboundSetEntityMotionPacket, ClientboundSetObjectivePacket,
    ClientboundSetPassengersPacket, ClientboundSetScorePacket, EntityDelta, EntityMetadataEntry, EntityMetadataValue,
    ObjectiveAction, ScoreType, ScoreboardPosition,
};
use geyserite_protocol_java::{MinecraftPacket, ProtocolState, MINECRAFT_CODEC};
use uuid::Uuid;

use super::peer::Place;

const SECTIONS: i32 = 24;
const BLOCKS: usize = 4096;
/// The entities have the ids after this one
const FIRST_ENTITY: i32 = 1000;
const BOAT: i32 = 900;
const SCORES: i32 = 15;

#[derive(Clone, Copy)]
pub enum Terrain {
    /// Stone with ores, a surface and then air, only of blocks that are there in nature
    Surface,
    /// Many different blocks everywhere, as in a city
    Mixed,
}

pub fn packet<P: MinecraftPacket>(packet: P) -> RawPacket {
    let codec = MINECRAFT_CODEC.get_registry(ProtocolState::Game).expect("the packets of the game");
    let id = codec.get_clientbound_id::<P>().expect("a packet of the server");
    let mut data = BytesMut::new();
    packet.serialize(&mut data);
    RawPacket::new(id, data.freeze())
}

/// The world around a chunk, its mobs and a sidebar
pub fn join(place: Place, view_distance: i32, mobs: i32) -> Vec<RawPacket> {
    let mut packets = Vec::new();
    for x in place.0 - view_distance..=place.0 + view_distance {
        for z in -view_distance..=view_distance {
            let terrain = if (x + z) % 4 == 0 { Terrain::Mixed } else { Terrain::Surface };
            packets.push(chunk(x, z, terrain));
        }
    }
    packets.push(packet(ClientboundRemoveEntitiesPacket { entity_ids: entities(mobs).collect() }));
    packets.extend(entities(mobs).map(|entity_id| spawn(place, entity_id)));
    packets.extend(metadata(0, mobs));
    packets.push(packet(ClientboundSetObjectivePacket {
        name: "sidebar".into(),
        action: ObjectiveAction::Add,
        display_name: Some(r#"{"text":"Sidebar"}"#.into()),
        score_type: Some(ScoreType::Integer),
        number_format: None,
    }));
    packets.push(packet(ClientboundSetDisplayObjectivePacket {
        position: ScoreboardPosition::Sidebar,
        name: "sidebar".into(),
    }));
    packets.extend(scores(0));
    packets
}

/// A tick in which all the mobs move
pub fn tick(place: Place, tick: i32, mobs: i32) -> Vec<RawPacket> {
    let mut packets = moves(tick, mobs);
    packets.extend(
        entities(mobs).map(|entity_id| packet(ClientboundRotateHeadPacket { entity_id, head_yaw: (tick * 3) as i8 })),
    );
    packets.extend(metadata(tick, mobs / 6));
    packets.extend(block_updates(place, tick));
    if tick % 5 == 0 {
        packets.extend(scores(tick));
    }
    // Mobs come and go
    if tick % 5 == 0 && mobs > 0 {
        let entity_id = FIRST_ENTITY + tick / 5 % mobs;
        packets.push(packet(ClientboundRemoveEntitiesPacket { entity_ids: vec![entity_id] }));
        packets.push(spawn(place, entity_id));
    }
    if tick % 20 == 0 {
        packets.push(section_update(place, tick));
        packets.push(chunk(place.0 + tick / 20 % 8, 4, Terrain::Surface));
    }
    packets
}

/// Boats that the player gets in and out of, and pistons that push next to it. Not a usual tick, but
/// the locks of the vehicle, the pistons and the player's input meet here.
pub fn stress(place: Place, tick: i32, player_id: i32) -> Vec<RawPacket> {
    let position = BlockPos::new(place.block(9), 64, 8);
    let mut packets = Vec::new();
    match tick % 40 {
        0 => {
            packets.push(spawn_as(
                BOAT,
                EntityType::OakBoat,
                (place.position(8.5), 65.0, 8.5),
                Uuid::from_u128(BOAT as u128),
            ));
            packets.push(packet(ClientboundSetPassengersPacket { entity_id: BOAT, passenger_ids: vec![player_id] }));
        }
        20 => packets.push(packet(ClientboundSetPassengersPacket { entity_id: BOAT, passenger_ids: vec![] })),
        30 => packets.push(packet(ClientboundRemoveEntitiesPacket { entity_ids: vec![BOAT] })),
        _ => {}
    }
    if tick % 5 == 0 {
        let piston = JavaBlock::by_identifier("minecraft:sticky_piston").expect("a block");
        let extends = tick % 10 == 0;
        let state = piston
            .states()
            .find(|state| state.value("facing") == Some("up") && state.is_true("extended") != extends)
            .expect("a piston that looks up");
        packets.push(packet(ClientboundBlockUpdatePacket {
            entry: BlockChangeEntry { position, block: state.java_id() },
        }));
        packets.push(packet(ClientboundBlockEventPacket {
            position,
            raw_type: u8::from(!extends),
            // Up
            raw_value: 1,
            block_id: piston.registry_id(),
        }));
    }
    packets
}

fn entities(mobs: i32) -> std::ops::Range<i32> {
    FIRST_ENTITY..FIRST_ENTITY + mobs
}

fn spawn(place: Place, entity_id: i32) -> RawPacket {
    let types = [EntityType::Zombie, EntityType::Cow, EntityType::Skeleton, EntityType::Villager];
    let position = (place.position(f64::from(entity_id % 16)), 65.0, f64::from(entity_id / 16 % 16));
    spawn_as(entity_id, types[entity_id as usize % types.len()], position, Uuid::from_u128(entity_id as u128))
}

pub fn spawn_as(entity_id: i32, entity_type: EntityType, (x, y, z): (f64, f64, f64), uuid: Uuid) -> RawPacket {
    packet(ClientboundAddEntityPacket {
        entity_id,
        uuid,
        entity_type: entity_type as i32,
        x,
        y,
        z,
        velocity_x: 0.0,
        velocity_y: 0.0,
        velocity_z: 0.0,
        pitch: 0.0,
        yaw: 0.0,
        head_yaw: 0.0,
        data: geyserite_protocol_java::packets::clientbound::ObjectData::None,
    })
}

pub fn moves(tick: i32, mobs: i32) -> Vec<RawPacket> {
    moves_every(tick, mobs, 1)
}

/// Each mob moves in one of so many ticks, the others in the ones between
pub fn moves_every(tick: i32, mobs: i32, ticks: i32) -> Vec<RawPacket> {
    let mut packets = Vec::new();
    for entity_id in entities(mobs).filter(|entity_id| (tick + entity_id) % ticks == 0) {
        let angle = f64::from(tick + entity_id) / 10.0;
        packets.push(packet(ClientboundMoveEntityPosRotPacket {
            entity_id,
            // 4096 of these are a block
            delta: EntityDelta::Move([angle.cos(), 0.0, angle.sin()].map(|it| (it * 0.2 * 4096.0) as i16)),
            yaw: angle.to_degrees() as f32 % 180.0,
            pitch: 0.0,
            on_ground: true,
        }));
        if (tick + entity_id) % 10 == 0 {
            packets.push(packet(ClientboundSetEntityMotionPacket {
                entity_id,
                velocity_x: 0.1,
                velocity_y: 0.0,
                velocity_z: 0.1,
            }));
        }
    }
    packets
}

pub fn metadata(tick: i32, mobs: i32) -> Vec<RawPacket> {
    entities(mobs)
        .map(|entity_id| {
            let entry = |id, value| EntityMetadataEntry { id, value };
            packet(ClientboundSetEntityDataPacket {
                entity_id,
                metadata: vec![
                    entry(0, EntityMetadataValue::Byte((tick % 2) as i8)),
                    entry(2, EntityMetadataValue::OptionalComponent(Some(r#"{"text":"A mob"}"#.into()))),
                    entry(9, EntityMetadataValue::Float(20.0 - (tick % 20) as f32)),
                ],
            })
        })
        .collect()
}

pub fn block_updates(place: Place, tick: i32) -> Vec<RawPacket> {
    (0..5)
        .map(|index| {
            let position = BlockPos::new(place.block((tick + index) % 16), 64, tick / 16 % 16);
            packet(ClientboundBlockUpdatePacket { entry: BlockChangeEntry { position, block: 1 + tick % 2 } })
        })
        .collect()
}

pub fn section_update(place: Place, tick: i32) -> RawPacket {
    let entries = (0..64)
        .map(|index| BlockChangeEntry {
            position: BlockPos::new(place.block(index % 16), 64 + index / 16, 3),
            block: 1 + (tick + index) % 5,
        })
        .collect();
    packet(ClientboundSectionBlocksUpdatePacket { section_x: place.0, section_y: 4, section_z: 0, entries })
}

pub fn scores(tick: i32) -> Vec<RawPacket> {
    (0..SCORES)
        .map(|line| {
            packet(ClientboundSetScorePacket {
                owner: format!("line {line}"),
                objective: "sidebar".into(),
                value: tick + line,
                display: Some(format!(r#"{{"text":"Line {line} of the sidebar"}}"#)),
                number_format: None,
            })
        })
        .collect()
}

/// The one of a real world if there is one, and this terrain otherwise
pub fn chunk(x: i32, z: i32, terrain: Terrain) -> RawPacket {
    packet(real::chunk(x, z).unwrap_or_else(|| made_up(x, z, terrain)))
}

fn made_up(x: i32, z: i32, terrain: Terrain) -> ClientboundLevelChunkWithLightPacket {
    let mut data = BytesMut::new();
    for section in 0..SECTIONS {
        let palette_size = match terrain {
            Terrain::Surface => [12, 12, 10, 8, 6, 8, 14, 24, 40].get(section as usize).copied().unwrap_or(1),
            // Up to the global palette
            Terrain::Mixed => [1, 16, 60, 200, 500, 200, 60, 16][section as usize % 8],
        };
        write_section(&mut data, x * 31 + z * 17 + section, palette_size, terrain);
    }
    ClientboundLevelChunkWithLightPacket {
        x,
        z,
        chunk_data: data.to_vec(),
        heightmaps: Default::default(),
        block_entities: Vec::new(),
        light_data: Default::default(),
    }
}

fn natural_states() -> &'static [i32] {
    static STATES: OnceLock<Vec<i32>> = OnceLock::new();
    STATES.get_or_init(|| {
        let names = [
            "stone",
            "deepslate",
            "granite",
            "diorite",
            "andesite",
            "tuff",
            "dirt",
            "grass_block",
            "gravel",
            "sand",
            "clay",
            "coal_ore",
            "iron_ore",
            "copper_ore",
            "gold_ore",
            "deepslate_redstone_ore",
            "deepslate_iron_ore",
            "water",
            "lava",
            "oak_log",
            "oak_leaves",
            "short_grass",
            "tall_grass",
            "glow_lichen",
            "seagrass",
            "cave_vines",
            "pointed_dripstone",
        ];
        let blocks = names.map(|name| JavaBlock::by_identifier(&format!("minecraft:{name}")).expect("a block"));
        blocks.iter().flat_map(|block| block.states().take(12)).map(|state| state.java_id()).collect()
    })
}

/// Without the blocks that need NBT for the client. A section never consists of them.
fn building_states() -> &'static [i32] {
    static STATES: OnceLock<Vec<i32>> = OnceLock::new();
    STATES.get_or_init(|| {
        let rare = ["_bed", "piston", "cauldron", "flower_pot", "potted_", "lectern"];
        let states = (1..JavaBlock::total_states() as i32).map(BlockState::from_java_id);
        let usual = states.filter(|state| {
            state.block().is_some_and(|block| !rare.iter().any(|rare| block.identifier().contains(rare)))
        });
        usual.map(|state| state.java_id()).collect()
    })
}

fn write_section(data: &mut BytesMut, seed: i32, palette_size: usize, terrain: Terrain) {
    if palette_size == 1 {
        // Air in one biome
        data.put_slice(&[0, 0, 0, 0, 0, 0, 0, 0]);
        return;
    }
    // Always the same, but not regular
    let random = |index: usize| (index as u32 ^ seed as u32).wrapping_mul(0x9E37_79B9) as usize >> 8;
    let known = match terrain {
        Terrain::Surface => natural_states(),
        Terrain::Mixed => building_states(),
    };
    let states: Vec<i32> = (0..palette_size).map(|index| known[random(index) % known.len()]).collect();
    // Most of the blocks are the same few ones
    let block = |index: usize| {
        let random = random(index / 4 + palette_size);
        if random % 4 == 0 {
            random / 4 % palette_size
        } else {
            random % 3
        }
    };

    data.put_i16(BLOCKS as i16);
    data.put_i16(0);
    let global = palette_size > 256;
    let bits = if global {
        (u32::BITS - (JavaBlock::total_states() as u32 - 1).leading_zeros()) as usize
    } else {
        ((usize::BITS - (palette_size - 1).leading_zeros()) as usize).max(4)
    };
    data.put_u8(bits as u8);
    if !global {
        write_varint(data, palette_size as i32);
        states.iter().for_each(|state| write_varint(data, *state));
    }
    let mut storage = BitStorage::new(bits as u8, BLOCKS);
    for index in 0..BLOCKS {
        let id = block(index);
        storage.set(index, if global { states[id] } else { id as i32 });
    }
    storage.data().iter().for_each(|word| data.put_i64(*word));

    // Two biomes, one for every block
    data.put_u8(1);
    write_varint(data, 2);
    write_varint(data, 0);
    write_varint(data, 1);
    (0..BLOCKS / 64).for_each(|_| data.put_i64(0x0F0F_0F0F_00FF_00FF));
}
