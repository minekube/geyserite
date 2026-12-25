//! The clocks of the world and their time markers
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SyncWorldClocksPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SyncWorldClocksPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct WorldClockState {
    #[wire(VarUlong)]
    pub clock_id: u64,
    pub time: i32,
    pub paused: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct TimeMarker {
    #[wire(VarUlong)]
    pub id: u64,
    #[wire(MaxString<128>)]
    pub name: String,
    pub time: i32,
    #[wire(Opt<I32Le>)]
    pub period: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct WorldClock {
    #[wire(VarUlong)]
    pub id: u64,
    #[wire(MaxString<128>)]
    pub name: String,
    pub time: i32,
    pub paused: bool,
    #[wire(List<Own, 256>)]
    pub time_markers: Vec<TimeMarker>,
}

#[derive(Debug, Clone, PartialEq, Wire)]
#[tag(VarUint)]
pub enum WorldClocksData {
    #[id(0)]
    SyncState(#[wire(List<Own, 256>)] Vec<WorldClockState>),
    #[id(1)]
    InitializeRegistry(#[wire(List<Own, 256>)] Vec<WorldClock>),
    #[id(2)]
    AddTimeMarkers {
        #[wire(VarUlong)]
        clock_id: u64,
        #[wire(List<Own, 256>)]
        time_markers: Vec<TimeMarker>,
    },
    #[id(3)]
    RemoveTimeMarkers {
        #[wire(VarUlong)]
        clock_id: u64,
        #[wire(List<VarUlong, 256>)]
        time_marker_ids: Vec<u64>,
    },
}

impl Default for WorldClocksData {
    fn default() -> Self {
        Self::SyncState(Vec::new())
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 344, internal = true)]
pub struct SyncWorldClocksPacket {
    pub data: WorldClocksData,
}
