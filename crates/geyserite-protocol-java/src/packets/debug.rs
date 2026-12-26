//! Packets for the debug renderers of the Java client
//!
//! Ported from:
//! - org/geysermc/mcprotocollib/protocol/data/game/debug/
//! - org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/debug/ClientboundDebugSamplePacket.java
//! - org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/debug/
//! - org/geysermc/mcprotocollib/protocol/packet/ingame/serverbound/ServerboundDebugSubscriptionRequestPacket.java

use bytes::{Bytes, BytesMut};

use super::clientbound::BlockPos;
use super::plain::ChunkPosition;
use super::wire::{
    fields, ordinal, packet, Bool, Float, Int, List, Long, Nullable, Text, VarInt, Wire,
};
use crate::error::Result;
use crate::packet::{read_bool, read_varint, write_bool, write_varint};

ordinal! {
    enum DebugSubscription {
        DedicatedServerTickTime,
        Bees,
        Brains,
        Breezes,
        GoalSelectors,
        EntityPaths,
        EntityBlockIntersections,
        BeeHives,
        Pois,
        RedstoneWireOrientations,
        VillageSections,
        Raids,
        Structures,
        GameEventListeners,
        NeighborUpdates,
        GameEvents,
    }

    enum RemoteDebugSampleType { TickTime }

    enum PathType {
        Blocked,
        Open,
        Walkable,
        WalkableDoor,
        DropDown,
        PowderSnow,
        DangerPowderSnow,
        Fence,
        Lava,
        Water,
        WaterBorder,
        Rail,
        UnpassableRail,
        DangerFire,
        DamageFire,
        DangerOther,
        DamageOther,
        DoorOpen,
        DoorWoodClosed,
        DoorIronClosed,
        Breach,
        Leaves,
        Sticky,
        AvoidInAir,
        DamageCautious,
        OnTopOfDropDown,
        BigMobsCloseToDanger,
    }
}

/// Where an entity is
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityBlockIntersection {
    InBlock,
    InFluid,
    InAir,
}

impl Wire for EntityBlockIntersection {
    type Value = Self;

    fn read(buf: &mut Bytes) -> Result<Self> {
        // Java takes unknown ids as the first value
        Ok(match read_varint(buf)? {
            1 => Self::InFluid,
            2 => Self::InAir,
            _ => Self::InBlock,
        })
    }

    fn write(buf: &mut BytesMut, value: &Self) {
        write_varint(buf, *value as i32);
    }
}

fields! {
    struct DebugBee {
        hive_pos: Nullable<BlockPos>,
        flower_pos: Nullable<BlockPos>,
        travel_ticks: VarInt,
        blacklisted_hives: List<BlockPos>,
    }

    struct DebugBrain {
        name: Text,
        profession: Text,
        xp: Int,
        health: Float,
        max_health: Float,
        inventory: Text,
        wants_golem: Bool,
        anger_level: Int,
        activities: List<Text>,
        behaviors: List<Text>,
        memories: List<Text>,
        gossips: List<Text>,
        pois: List<BlockPos>,
        potential_pois: List<BlockPos>,
    }

    struct DebugBreeze { attack_target: Nullable<VarInt>, jump_target: Nullable<BlockPos> }

    struct DebugGoal { priority: VarInt, is_running: Bool, name: Text<255> }

    struct DebugPath {
        reached: Bool,
        next_node_index: Int,
        target: BlockPos,
        nodes: List<PathNode>,
        target_nodes: List<PathNode>,
        open_set: List<PathNode>,
        closed_set: List<PathNode>,
        max_node_distance: Float,
    }

    struct PathNode {
        x: Int,
        y: Int,
        z: Int,
        walked_distance: Float,
        cost_malus: Float,
        closed: Bool,
        path_type: PathType,
        f: Float,
    }

    struct DebugHive {
        block_type: VarInt,
        occupant_count: VarInt,
        honey_level: VarInt,
        sedated: Bool,
    }

    struct DebugPoi { pos: BlockPos, poi_type: VarInt, free_ticket_count: VarInt }

    struct DebugStructure { min: BlockPos, max: BlockPos, pieces: List<StructurePiece> }

    struct StructurePiece { min: BlockPos, max: BlockPos, is_start: Bool }

    struct DebugGameEvent { event_id: VarInt, pos: BlockPos }
}

macro_rules! debug_info {
    ($($name:ident($format:ty),)*) => {
        /// The data of a debug subscription
        #[derive(Debug, Clone)]
        pub enum DebugInfo {
            DedicatedServerTickTime,
            VillageSections,
            $($name(<$format as Wire>::Value),)*
        }

        impl DebugInfo {
            pub fn subscription(&self) -> DebugSubscription {
                match self {
                    Self::DedicatedServerTickTime => DebugSubscription::DedicatedServerTickTime,
                    Self::VillageSections => DebugSubscription::VillageSections,
                    $(Self::$name(_) => DebugSubscription::$name,)*
                }
            }

            /// Ported from: `MinecraftTypes.readDebugSubscription`
            fn read_data(buf: &mut Bytes, subscription: DebugSubscription) -> Result<Self> {
                Ok(match subscription {
                    DebugSubscription::DedicatedServerTickTime => Self::DedicatedServerTickTime,
                    DebugSubscription::VillageSections => Self::VillageSections,
                    $(DebugSubscription::$name => Self::$name(<$format as Wire>::read(buf)?),)*
                })
            }

            /// Ported from: `MinecraftTypes.writeDebugSubscription`
            fn write_data(&self, buf: &mut BytesMut) {
                match self {
                    Self::DedicatedServerTickTime | Self::VillageSections => {}
                    $(Self::$name(data) => <$format as Wire>::write(buf, data),)*
                }
            }
        }
    };
}

debug_info! {
    Bees(DebugBee),
    Brains(DebugBrain),
    Breezes(DebugBreeze),
    GoalSelectors(List<DebugGoal>),
    EntityPaths(DebugPath),
    EntityBlockIntersections(EntityBlockIntersection),
    BeeHives(DebugHive),
    Pois(DebugPoi),
    RedstoneWireOrientations(VarInt),
    Raids(List<BlockPos>),
    Structures(List<DebugStructure>),
    GameEventListeners(VarInt),
    NeighborUpdates(BlockPos),
    GameEvents(DebugGameEvent),
}

impl Wire for DebugInfo {
    type Value = Self;

    fn read(buf: &mut Bytes) -> Result<Self> {
        let subscription = DebugSubscription::read(buf)?;
        Self::read_data(buf, subscription)
    }

    fn write(buf: &mut BytesMut, value: &Self) {
        DebugSubscription::write(buf, &value.subscription());
        value.write_data(buf);
    }
}

/// New data of a subscription, or none if it was removed
#[derive(Debug, Clone)]
pub enum DebugUpdate {
    Set(Box<DebugInfo>),
    Removed(DebugSubscription),
}

impl Wire for DebugUpdate {
    type Value = Self;

    /// Ported from: `MinecraftTypes.readDebugSubscriptionUpdate`
    fn read(buf: &mut Bytes) -> Result<Self> {
        let subscription = DebugSubscription::read(buf)?;
        // The tick time has no data and also no flag for it
        if subscription == DebugSubscription::DedicatedServerTickTime || read_bool(buf)? {
            DebugInfo::read_data(buf, subscription).map(|info| Self::Set(Box::new(info)))
        } else {
            Ok(Self::Removed(subscription))
        }
    }

    fn write(buf: &mut BytesMut, value: &Self) {
        let (subscription, info) = match value {
            Self::Set(info) => (info.subscription(), Some(info)),
            Self::Removed(subscription) => (*subscription, None),
        };
        DebugSubscription::write(buf, &subscription);
        if subscription != DebugSubscription::DedicatedServerTickTime {
            write_bool(buf, info.is_some());
        }
        if let Some(info) = info {
            info.write_data(buf);
        }
    }
}

packet! {
    struct ClientboundDebugBlockValuePacket { block_pos: BlockPos, update: DebugUpdate }

    struct ClientboundDebugChunkValuePacket { chunk: ChunkPosition, update: DebugUpdate }

    struct ClientboundDebugEntityValuePacket { entity_id: VarInt, update: DebugUpdate }

    struct ClientboundDebugEventPacket { info: DebugInfo }

    struct ClientboundDebugSamplePacket {
        sample: List<Long>,
        sample_type: RemoteDebugSampleType,
    }

    struct ServerboundDebugSubscriptionRequestPacket { subscriptions: List<DebugSubscription, 32> }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packets::exact::{fails, packet, POS};

    const ONE: [u8; 4] = [0x3F, 0x80, 0, 0];

    fn entity_value(data: &[&[u8]]) -> DebugInfo {
        let bytes = [&[7][..], &data.concat()].concat();
        let read: ClientboundDebugEntityValuePacket = packet(&bytes);
        assert_eq!(read.entity_id, 7);
        match read.update {
            DebugUpdate::Set(info) => *info,
            DebugUpdate::Removed(subscription) => panic!("{subscription:?} was removed"),
        }
    }

    #[test]
    fn tick_time_has_no_flag() {
        assert!(matches!(
            entity_value(&[&[0]]),
            DebugInfo::DedicatedServerTickTime
        ));
    }

    #[test]
    fn removed_subscription() {
        let read: ClientboundDebugBlockValuePacket = packet(&[&POS[..], &[7, 0]].concat());
        assert_eq!(read.block_pos, BlockPos::new(1, 2, 3));
        assert!(matches!(
            read.update,
            DebugUpdate::Removed(DebugSubscription::BeeHives)
        ));
        fails::<ClientboundDebugBlockValuePacket>(&[&POS[..], &[16, 0]].concat());
    }

    #[test]
    fn chunk_value() {
        let read: ClientboundDebugChunkValuePacket = packet(&[0, 0, 0, 2, 0, 0, 0, 1, 10, 1]);
        assert_eq!(read.chunk, ChunkPosition { x: 1, z: 2 });
        assert!(matches!(
            read.update,
            DebugUpdate::Set(info) if matches!(*info, DebugInfo::VillageSections)
        ));
    }

    #[test]
    fn events_have_no_flag() {
        let read: ClientboundDebugEventPacket = packet(&[&[15, 4][..], &POS].concat());
        let DebugInfo::GameEvents(event) = read.info else {
            panic!()
        };
        assert_eq!((event.event_id, event.pos), (4, BlockPos::new(1, 2, 3)));
        packet::<ClientboundDebugEventPacket>(&[&[14][..], &POS].concat());
    }

    #[test]
    fn mobs() {
        let DebugInfo::Bees(bee) = entity_value(&[&[1, 1, 1], &POS, &[0, 9, 1], &POS]) else {
            panic!()
        };
        assert!(bee.hive_pos.is_some() && bee.flower_pos.is_none());
        assert_eq!((bee.travel_ticks, bee.blacklisted_hives.len()), (9, 1));

        let DebugInfo::Brains(brain) = entity_value(&[
            &[2, 1, 1, b'n', 1, b'p', 0, 0, 0, 3],
            &ONE,
            &ONE,
            &[1, b'i', 1, 0, 0, 0, 5],
            &[1, 1, b'a', 0, 0, 1, 1, b'g', 0, 1],
            &POS,
        ]) else {
            panic!()
        };
        assert_eq!(
            (brain.name.as_str(), brain.xp, brain.anger_level),
            ("n", 3, 5)
        );
        assert_eq!(
            (brain.activities, brain.gossips),
            (vec!["a".into()], vec!["g".into()])
        );
        assert_eq!((brain.pois.len(), brain.potential_pois.len()), (0, 1));

        let DebugInfo::Breezes(breeze) = entity_value(&[&[3, 1, 1, 8, 0]]) else {
            panic!()
        };
        assert_eq!((breeze.attack_target, breeze.jump_target), (Some(8), None));

        let DebugInfo::GoalSelectors(goals) = entity_value(&[&[4, 1, 1, 2, 1, 1, b'g']]) else {
            panic!()
        };
        assert_eq!(
            (
                goals[0].priority,
                goals[0].is_running,
                goals[0].name.as_str()
            ),
            (2, true, "g")
        );
    }

    #[test]
    fn entity_path() {
        let node = [
            &[0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3][..],
            &ONE,
            &ONE,
            &[1, 25],
            &ONE,
        ]
        .concat();
        let DebugInfo::EntityPaths(path) = entity_value(&[
            &[5, 1, 1, 0, 0, 0, 4],
            &POS,
            &[1],
            &node,
            &[0, 0, 1],
            &node,
            &ONE,
        ]) else {
            panic!()
        };
        assert_eq!(
            (path.reached, path.next_node_index, path.max_node_distance),
            (true, 4, 1.0)
        );
        assert_eq!((path.nodes.len(), path.target_nodes.len()), (1, 0));
        assert_eq!((path.open_set.len(), path.closed_set.len()), (0, 1));
        assert_eq!(path.nodes[0].path_type, PathType::OnTopOfDropDown);
    }

    #[test]
    fn blocks_and_structures() {
        let info = entity_value(&[&[6, 1, 2]]);
        assert!(matches!(
            info,
            DebugInfo::EntityBlockIntersections(EntityBlockIntersection::InAir)
        ));
        let DebugInfo::BeeHives(hive) = entity_value(&[&[7, 1, 1, 2, 3, 1]]) else {
            panic!()
        };
        assert_eq!(
            (
                hive.block_type,
                hive.occupant_count,
                hive.honey_level,
                hive.sedated
            ),
            (1, 2, 3, true)
        );
        let DebugInfo::Pois(poi) = entity_value(&[&[8, 1], &POS, &[4, 5]]) else {
            panic!()
        };
        assert_eq!((poi.poi_type, poi.free_ticket_count), (4, 5));
        assert!(matches!(
            entity_value(&[&[9, 1, 6]]),
            DebugInfo::RedstoneWireOrientations(6)
        ));
        assert!(
            matches!(entity_value(&[&[11, 1, 1], &POS]), DebugInfo::Raids(raids) if raids.len() == 1)
        );
        let DebugInfo::Structures(structures) =
            entity_value(&[&[12, 1, 1], &POS, &POS, &[1], &POS, &POS, &[1]])
        else {
            panic!()
        };
        assert!(structures[0].pieces[0].is_start);
        assert!(matches!(
            entity_value(&[&[13, 1, 16]]),
            DebugInfo::GameEventListeners(16)
        ));
    }

    #[test]
    fn samples_and_requests() {
        let read: ClientboundDebugSamplePacket = packet(&[1, 0, 0, 0, 0, 0, 0, 0, 5, 0]);
        assert_eq!(read.sample, [5]);
        fails::<ClientboundDebugSamplePacket>(&[0, 1]);

        let read: ServerboundDebugSubscriptionRequestPacket = packet(&[2, 0, 15]);
        assert_eq!(
            read.subscriptions,
            [
                DebugSubscription::DedicatedServerTickTime,
                DebugSubscription::GameEvents
            ]
        );
        fails::<ServerboundDebugSubscriptionRequestPacket>(&[&[33][..], &[0; 33]].concat());
    }
}
