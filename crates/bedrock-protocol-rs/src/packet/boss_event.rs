//! The bar of a boss on the screen
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/BossEventPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/BossEventPacket.java

use bytes::{Bytes, BytesMut};

use super::VersionedPacket;
use crate::types::ProtocolResult;
use crate::wire::prelude::*;
use crate::wire::{Codec, I16Le, VarLong, VarUint, U8};

wire_enum! {
    pub enum BossEventAction {
        Create = 0,
        RegisterPlayer = 1,
        Remove = 2,
        UnregisterPlayer = 3,
        UpdatePercentage = 4,
        UpdateName = 5,
        /// Darkens the sky, and everything of `UpdateStyle`
        UpdateProperties = 6,
        UpdateStyle = 7,
        Query = 8,
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BossEventPacket {
    pub boss_unique_entity_id: i64,
    pub action: BossEventAction,
    /// Until 2192, for `RegisterPlayer`, `UnregisterPlayer` and `Query`
    pub player_unique_entity_id: i64,
    pub title: String,
    pub filtered_title: String,
    /// From 0 to 1
    pub health_percentage: f32,
    /// Until 1000
    pub darken_sky: i16,
    pub color: u32,
    pub overlay: u32,
}

impl BossEventPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 74;
}

/// The fields that an action has before 1001: player, texts, health, sky, style
fn has(action: BossEventAction) -> [bool; 5] {
    use BossEventAction::*;
    match action {
        RegisterPlayer | UnregisterPlayer | Query => [true, false, false, false, false],
        Create => [false, true, true, true, true],
        UpdateName => [false, true, false, false, false],
        UpdatePercentage => [false, false, true, false, false],
        UpdateProperties => [false, false, false, true, true],
        UpdateStyle => [false, false, false, false, true],
        Remove => [false; 5],
    }
}

impl VersionedPacket for BossEventPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        VarLong::write(&self.boss_unique_entity_id, buf, version)?;
        if version >= 1001 {
            if version < 2193 {
                VarLong::write(&self.player_unique_entity_id, buf, version)?;
            }
            U8::write(&self.action, buf, version)?;
            self.title.write(buf, version)?;
            self.filtered_title.write(buf, version)?;
            self.health_percentage.write(buf, version)?;
            U8::write(&self.color, buf, version)?;
            return U8::write(&self.overlay, buf, version);
        }

        VarUint::write(&self.action, buf, version)?;
        let [player, texts, health, sky, style] = has(self.action);
        if player {
            VarLong::write(&self.player_unique_entity_id, buf, version)?;
        }
        if texts {
            self.title.write(buf, version)?;
            self.filtered_title.write(buf, version)?;
        }
        if health {
            self.health_percentage.write(buf, version)?;
        }
        if sky {
            I16Le::write(&self.darken_sky, buf, version)?;
        }
        if style {
            VarUint::write(&self.color, buf, version)?;
            VarUint::write(&self.overlay, buf, version)?;
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let mut packet = Self { boss_unique_entity_id: VarLong::read(buf, version)?, ..Default::default() };
        if version >= 1001 {
            if version < 2193 {
                packet.player_unique_entity_id = VarLong::read(buf, version)?;
            }
            packet.action = U8::read(buf, version)?;
            packet.title = Wire::read(buf, version)?;
            packet.filtered_title = Wire::read(buf, version)?;
            packet.health_percentage = Wire::read(buf, version)?;
            packet.color = U8::read(buf, version)?;
            packet.overlay = U8::read(buf, version)?;
            return Ok(packet);
        }

        packet.action = VarUint::read(buf, version)?;
        let [player, texts, health, sky, style] = has(packet.action);
        if player {
            packet.player_unique_entity_id = VarLong::read(buf, version)?;
        }
        if texts {
            packet.title = Wire::read(buf, version)?;
            packet.filtered_title = Wire::read(buf, version)?;
        }
        if health {
            packet.health_percentage = Wire::read(buf, version)?;
        }
        if sky {
            packet.darken_sky = I16Le::read(buf, version)?;
        }
        if style {
            packet.color = VarUint::read(buf, version)?;
            packet.overlay = VarUint::read(buf, version)?;
        }
        Ok(packet)
    }
}
