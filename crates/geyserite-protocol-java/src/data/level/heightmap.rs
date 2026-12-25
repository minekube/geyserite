//! Heightmap types for Java protocol
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/HeightmapTypes.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/level/HeightmapTypes.java

/// Heightmap types sent in chunk data
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum HeightmapTypes {
    WorldSurfaceWg = 0,
    WorldSurface = 1,
    OceanFloorWg = 2,
    OceanFloor = 3,
    MotionBlocking = 4,
    MotionBlockingNoLeaves = 5,
}

impl HeightmapTypes {
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::WorldSurfaceWg),
            1 => Some(Self::WorldSurface),
            2 => Some(Self::OceanFloorWg),
            3 => Some(Self::OceanFloor),
            4 => Some(Self::MotionBlocking),
            5 => Some(Self::MotionBlockingNoLeaves),
            _ => None,
        }
    }

    pub fn id(&self) -> i32 {
        *self as i32
    }

    /// Whether only the world generation uses it
    pub fn is_world_gen(self) -> bool {
        matches!(self, Self::WorldSurfaceWg | Self::OceanFloorWg)
    }
}
