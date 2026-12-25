//! The player edits a command block, or a minecart with one
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CommandBlockUpdatePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CommandBlockUpdatePacket.java

use bytes::{Bytes, BytesMut};

use super::VersionedPacket;
use crate::types::ProtocolResult;
use crate::wire::prelude::*;
use crate::wire::{BlockPos, Codec, VarUint, VarUlong};

wire_enum! {
    pub enum CommandBlockMode {
        Impulse = 0,
        Repeat = 1,
        Chain = 2,
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CommandBlockUpdatePacket {
    pub is_block: bool,
    // Only for a block
    pub block_position: Vector3i,
    pub mode: CommandBlockMode,
    pub redstone_mode: bool,
    pub conditional: bool,
    /// Only for a minecart
    pub minecart_runtime_entity_id: u64,
    pub command: String,
    pub last_output: String,
    pub name: String,
    pub filtered_name: String,
    pub output_tracked: bool,
    pub tick_delay: u32,
    pub executing_on_first_tick: bool,
    /// Since 2259
    pub last_output_is_raw_message: bool,
}

impl CommandBlockUpdatePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 78;
}

impl VersionedPacket for CommandBlockUpdatePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        self.is_block.write(buf, version)?;
        if self.is_block {
            BlockPos::write(&self.block_position, buf, version)?;
            VarUint::write(&self.mode, buf, version)?;
            self.redstone_mode.write(buf, version)?;
            self.conditional.write(buf, version)?;
        } else {
            VarUlong::write(&self.minecart_runtime_entity_id, buf, version)?;
        }
        self.command.write(buf, version)?;
        self.last_output.write(buf, version)?;
        self.name.write(buf, version)?;
        self.filtered_name.write(buf, version)?;
        self.output_tracked.write(buf, version)?;
        self.tick_delay.write(buf, version)?;
        self.executing_on_first_tick.write(buf, version)?;
        if version >= 2259 {
            self.last_output_is_raw_message.write(buf, version)?;
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let mut packet = Self { is_block: Wire::read(buf, version)?, ..Default::default() };
        if packet.is_block {
            packet.block_position = BlockPos::read(buf, version)?;
            packet.mode = VarUint::read(buf, version)?;
            packet.redstone_mode = Wire::read(buf, version)?;
            packet.conditional = Wire::read(buf, version)?;
        } else {
            packet.minecart_runtime_entity_id = VarUlong::read(buf, version)?;
        }
        packet.command = Wire::read(buf, version)?;
        packet.last_output = Wire::read(buf, version)?;
        packet.name = Wire::read(buf, version)?;
        packet.filtered_name = Wire::read(buf, version)?;
        packet.output_tracked = Wire::read(buf, version)?;
        packet.tick_delay = Wire::read(buf, version)?;
        packet.executing_on_first_tick = Wire::read(buf, version)?;
        if version >= 2259 {
            packet.last_output_is_raw_message = Wire::read(buf, version)?;
        }
        Ok(packet)
    }
}
