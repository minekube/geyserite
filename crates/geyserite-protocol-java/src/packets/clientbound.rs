//! Clientbound packets (Server → Client)
//!
//! These packets are sent from the Java server to the Geyser proxy,
//! then translated and forwarded to the Bedrock client.
//!
//! Packet IDs are NOT stored in packet structs - they are determined
//! by registration order in the MinecraftCodec. See minecraft_codec.rs.

use std::collections::{HashMap, HashSet};

use bytes::{Buf, BufMut, Bytes, BytesMut};
use nbtx::Value as NbtValue;

use crate::data::level::{BlockEntityInfo, BlockEntityType, HeightmapTypes, LightUpdateData};
use crate::error::Result;
use crate::packet::{read_string, read_varint, read_varlong, write_string, write_varint, write_varlong};
use crate::registry::MinecraftPacket;

// Re-export common types for backward compatibility
pub use crate::packets::common::{Direction, GameMode};

/// Read a Low-Precision Vector3d (LpVec3) from the buffer.
///
/// MCProtocolLib format: compact variable-length encoding for velocity vectors.
/// - If first byte is 0: zero vector (1 byte total)
/// - Otherwise: 6 bytes (byte + byte + u32) packed, with optional VarInt scale extension
///
/// Ported from: MinecraftTypes.readLpVec3 in MCProtocolLib
pub(crate) fn read_lp_vec3(buf: &mut Bytes) -> crate::error::Result<(f64, f64, f64)> {
    if buf.remaining() < 1 {
        return Err(crate::error::JavaProtocolError::Decoding("LpVec3: not enough data".to_string()));
    }
    let first = buf.get_u8() as u64;
    if first == 0 {
        return Ok((0.0, 0.0, 0.0));
    }

    if buf.remaining() < 5 {
        return Err(crate::error::JavaProtocolError::Decoding("LpVec3: not enough data for packed value".to_string()));
    }
    let second = buf.get_u8() as u64;
    let third = buf.get_u32() as u64;
    let packed = third << 16 | second << 8 | first;
    let mut magic_multiplier = first & 3;
    if (first & 4) == 4 {
        let extra = read_varint(buf)? as u64;
        magic_multiplier |= (extra & 0xFFFFFFFF) << 2;
    }

    let scale = magic_multiplier as f64;
    let x = unpack_lp_vec3_component(packed >> 3) * scale;
    let y = unpack_lp_vec3_component(packed >> 18) * scale;
    let z = unpack_lp_vec3_component(packed >> 33) * scale;
    Ok((x, y, z))
}

fn unpack_lp_vec3_component(packed: u64) -> f64 {
    let v = (packed & 32767).min(32766) as f64;
    v * 2.0 / 32766.0 - 1.0
}

/// Write a Low-Precision Vector3d (LpVec3) to the buffer - the inverse of `read_lp_vec3`.
///
/// Ported from: MinecraftTypes.writeLpVec3 in MCProtocolLib
pub(crate) fn write_lp_vec3(buf: &mut BytesMut, x: f64, y: f64, z: f64) {
    let sanitized_x = sanitize_lp_vec3_component(x);
    let sanitized_y = sanitize_lp_vec3_component(y);
    let sanitized_z = sanitize_lp_vec3_component(z);
    let max_val = sanitized_x.abs().max(sanitized_y.abs()).max(sanitized_z.abs());
    if max_val < 3.051_944_088_384_301E-5 {
        buf.put_u8(0);
        return;
    }

    let scale = max_val.ceil() as u64;
    let scale_too_large_for_bits = (scale & 3) != scale;
    let scale_bits = if scale_too_large_for_bits {
        (scale & 3) | 4
    } else {
        scale
    };

    let scale_f = scale as f64;
    let encoded_x = pack_lp_vec3_component(sanitized_x / scale_f) << 3;
    let encoded_y = pack_lp_vec3_component(sanitized_y / scale_f) << 18;
    let encoded_z = pack_lp_vec3_component(sanitized_z / scale_f) << 33;
    let packed = scale_bits | encoded_x | encoded_y | encoded_z;

    buf.put_u8((packed & 0xFF) as u8);
    buf.put_u8(((packed >> 8) & 0xFF) as u8);
    buf.put_u32((packed >> 16) as u32);

    if scale_too_large_for_bits {
        write_varint(buf, (scale >> 2) as i32);
    }
}

/// Matches MinecraftTypes.sanitizeLpVec3Component: NaN becomes 0, and magnitude is
/// hard-clamped so `scale` (derived from this value) never overflows the VarInt
/// written when the 2-bit inline scale isn't enough.
fn sanitize_lp_vec3_component(d: f64) -> f64 {
    if d.is_nan() {
        0.0
    } else if d < -1.717_986_918_3E10 {
        -1.717_986_918_3E10
    } else if d > 1.717_986_918_3E10 {
        1.717_986_918_3E10
    } else {
        d
    }
}

fn pack_lp_vec3_component(d: f64) -> u64 {
    ((d * 0.5 + 0.5) * 32766.0).round() as u64
}

// ============================================================================
// GAME State Clientbound Packets
// Registration order in MinecraftCodec determines packet IDs
// ============================================================================

/// Keep alive packet - server pings client periodically
///
/// Reference: https://wiki.vg/Protocol#Keep_Alive_.28clientbound.29
/// Game state packet ID: 43 (0x2B)
#[derive(Debug, Clone)]
pub struct ClientboundKeepAlivePacket {
    /// Keep alive ID to be echoed back
    pub id: i64,
}

impl MinecraftPacket for ClientboundKeepAlivePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i64(self.id);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 8 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "KeepAlive packet too short".to_string(),
            ));
        }
        Ok(Self { id: buf.get_i64() })
    }
}

/// Ping packet - server pings client (different from keep alive)
///
/// Reference: https://wiki.vg/Protocol#Ping_.28play.29
/// Game state packet ID: 47 (0x2F)
#[derive(Debug, Clone)]
pub struct ClientboundPingPacket {
    /// Ping ID to be echoed back as pong
    pub id: i32,
}

impl MinecraftPacket for ClientboundPingPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i32(self.id);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 4 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Ping packet too short".to_string(),
            ));
        }
        Ok(Self { id: buf.get_i32() })
    }
}

/// Disconnect packet - server disconnects client
///
/// Reference: https://wiki.vg/Protocol#Disconnect_.28play.29
/// Game state packet ID: 32 (0x20)
#[derive(Debug, Clone)]
pub struct ClientboundDisconnectPacket {
    /// Disconnect reason as JSON text component
    pub reason: String,
}

impl MinecraftPacket for ClientboundDisconnectPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.reason);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let reason = read_string(buf)?;
        Ok(Self { reason })
    }
}

/// Change difficulty packet
///
/// Reference: https://wiki.vg/Protocol#Change_Difficulty
/// Game state packet ID: 10 (0x0A)
#[derive(Debug, Clone, Copy)]
pub struct ClientboundChangeDifficultyPacket {
    /// Difficulty level (0=peaceful, 1=easy, 2=normal, 3=hard)
    pub difficulty: u8,
    /// Whether difficulty is locked
    pub locked: bool,
}

impl MinecraftPacket for ClientboundChangeDifficultyPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_u8(self.difficulty);
        buf.put_u8(if self.locked { 1 } else { 0 });
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 2 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "ChangeDifficulty packet too short".to_string(),
            ));
        }
        Ok(Self {
            difficulty: buf.get_u8(),
            locked: buf.get_u8() != 0,
        })
    }
}

/// Game event packet - various game state changes
///
/// Reference: https://wiki.vg/Protocol#Game_Event
/// Game state packet ID: 38 (0x26)
#[derive(Debug, Clone, Copy)]
pub struct ClientboundGameEventPacket {
    /// Event type
    pub event: u8,
    /// Event value (meaning depends on event type)
    pub value: f32,
}

impl MinecraftPacket for ClientboundGameEventPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_u8(self.event);
        buf.put_f32(self.value);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 5 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "GameEvent packet too short".to_string(),
            ));
        }
        Ok(Self {
            event: buf.get_u8(),
            value: buf.get_f32(),
        })
    }
}

/// Game rule values packet - sends the full set of game rule values to the client
///
/// New in protocol 775 (26.1).
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundGameRuleValuesPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundGameRuleValuesPacket.java
#[derive(Debug, Clone, Default)]
pub struct ClientboundGameRuleValuesPacket {
    /// Game rule key -> string value, e.g. ("minecraft:do_daylight_cycle", "true")
    pub values: HashMap<crate::data::ResourceKey, String>,
}

impl MinecraftPacket for ClientboundGameRuleValuesPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.values.len() as i32);
        for (key, value) in &self.values {
            key.write(buf);
            write_string(buf, value);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let size = read_varint(buf)? as usize;
        let mut values = HashMap::with_capacity(size);
        for _ in 0..size {
            let key = crate::data::ResourceKey::read(buf)?;
            let value = read_string(buf)?;
            values.insert(key, value);
        }
        Ok(Self { values })
    }
}

/// Low disk space warning packet - purely a marker, carries no payload
///
/// New in protocol 775 (26.1).
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundLowDiskSpaceWarningPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundLowDiskSpaceWarningPacket.java
#[derive(Debug, Clone, Copy, Default)]
pub struct ClientboundLowDiskSpaceWarningPacket;

impl MinecraftPacket for ClientboundLowDiskSpaceWarningPacket {
    fn serialize(&self, _buf: &mut BytesMut) {
        // No payload - marker packet per protocol spec
    }

    fn deserialize(_buf: &mut Bytes) -> Result<Self> {
        // No payload - marker packet per protocol spec
        Ok(Self)
    }
}

#[cfg(test)]
mod game_rule_values_and_low_disk_space_tests {
    use super::*;

    #[test]
    fn game_rule_values_round_trips() {
        let mut values = HashMap::new();
        values.insert(crate::data::ResourceKey::minecraft("do_daylight_cycle"), "true".to_string());
        values.insert(crate::data::ResourceKey::minecraft("random_tick_speed"), "3".to_string());
        let packet = ClientboundGameRuleValuesPacket { values };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        let mut frozen: Bytes = buf.freeze();
        let decoded = ClientboundGameRuleValuesPacket::deserialize(&mut frozen)
            .expect("should decode");
        assert_eq!(decoded.values.len(), 2);
        assert_eq!(
            decoded.values.get(&crate::data::ResourceKey::minecraft("do_daylight_cycle")),
            Some(&"true".to_string())
        );
        assert_eq!(
            decoded.values.get(&crate::data::ResourceKey::minecraft("random_tick_speed")),
            Some(&"3".to_string())
        );
    }

    #[test]
    fn game_rule_values_empty_map() {
        let packet = ClientboundGameRuleValuesPacket::default();
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        let mut frozen: Bytes = buf.freeze();
        let decoded = ClientboundGameRuleValuesPacket::deserialize(&mut frozen)
            .expect("should decode empty map");
        assert!(decoded.values.is_empty());
    }

    #[test]
    fn low_disk_space_warning_has_no_payload() {
        let packet = ClientboundLowDiskSpaceWarningPacket;
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        assert_eq!(buf.len(), 0);
        let mut frozen: Bytes = buf.freeze();
        ClientboundLowDiskSpaceWarningPacket::deserialize(&mut frozen)
            .expect("should decode empty marker packet");
    }
}

/// Ticking state packet - controls game tick rate
///
/// Added in 1.20.3 for tick freezing
/// Game state packet ID: 113 (0x71)
#[derive(Debug, Clone, Copy)]
pub struct ClientboundTickingStatePacket {
    /// Tick rate (default 20.0)
    pub tick_rate: f32,
    /// Whether ticking is frozen
    pub is_frozen: bool,
}

impl MinecraftPacket for ClientboundTickingStatePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_f32(self.tick_rate);
        buf.put_u8(if self.is_frozen { 1 } else { 0 });
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 5 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "TickingState packet too short".to_string(),
            ));
        }
        Ok(Self {
            tick_rate: buf.get_f32(),
            is_frozen: buf.get_u8() != 0,
        })
    }
}

/// Ticking step packet - for debug stepping through ticks
///
/// Game state packet ID: 126 (0x7E)
#[derive(Debug, Clone, Copy)]
pub struct ClientboundTickingStepPacket {
    /// Number of ticks to step (0 = stop stepping)
    pub tick_steps: i32,
}

impl MinecraftPacket for ClientboundTickingStepPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.tick_steps);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let tick_steps = read_varint(buf)?;
        Ok(Self { tick_steps })
    }
}

/// Transfer packet - server requests client transfer to another server
///
/// Ported from: ClientboundTransferPacket.java
/// Game state packet ID: 127 (0x7F)
#[derive(Debug, Clone)]
pub struct ClientboundTransferPacket {
    /// Host to transfer to
    pub host: String,
    /// Port to transfer to
    pub port: i32,
}

impl MinecraftPacket for ClientboundTransferPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.host);
        write_varint(buf, self.port);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let host = read_string(buf)?;
        let port = read_varint(buf)?;
        Ok(Self { host, port })
    }
}

/// Player rotation packet - updates player's rotation
///
/// Reference: https://wiki.vg/Protocol#Player_Rotation
/// Game state packet ID: 71 (0x47)
#[derive(Debug, Clone, Copy)]
pub struct ClientboundPlayerRotationPacket {
    /// Y rotation (yaw) in degrees
    pub y_rot: f32,
    /// Whether Y rotation is relative
    pub relative_y: bool,
    /// X rotation (pitch) in degrees
    pub x_rot: f32,
    /// Whether X rotation is relative
    pub relative_x: bool,
}

impl MinecraftPacket for ClientboundPlayerRotationPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_f32(self.y_rot);
        buf.put_u8(if self.relative_y { 1 } else { 0 });
        buf.put_f32(self.x_rot);
        buf.put_u8(if self.relative_x { 1 } else { 0 });
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 10 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "PlayerRotation packet too short".to_string(),
            ));
        }
        Ok(Self {
            y_rot: buf.get_f32(),
            relative_y: buf.get_u8() != 0,
            x_rot: buf.get_f32(),
            relative_x: buf.get_u8() != 0,
        })
    }
}

/// Set time packet - updates world time
///
/// Protocol 775 (26.1) rewrote this packet as part of Minecraft's client-side clock rework:
/// the old single `dayTime`/`tickDayTime` pair was replaced by a `Map<clockId,
/// ClockNetworkState>` (`clockUpdates`), letting the server drive multiple independent clocks
/// (e.g. per-dimension or custom HUD clocks) instead of just the day-night cycle.
///
/// Reference: https://wiki.vg/Protocol#Update_Time (pre-26.1 shape; see Java source for current)
/// Game state packet ID: 99 (0x63) in protocol 774; shifts under 775's registration order (see
/// `minecraft_codec.rs`).
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundSetTimePacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundSetTimePacket.java
#[derive(Debug, Clone, Default)]
pub struct ClientboundSetTimePacket {
    /// World age in ticks (always increasing)
    pub game_time: i64,
    /// Per-clock state, keyed by clock ID
    pub clock_updates: HashMap<i32, crate::data::ClockNetworkState>,
}

impl MinecraftPacket for ClientboundSetTimePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i64(self.game_time);
        write_varint(buf, self.clock_updates.len() as i32);
        for (clock_id, state) in &self.clock_updates {
            write_varint(buf, *clock_id);
            write_varlong(buf, state.total_ticks);
            buf.put_f32(state.partial_tick);
            buf.put_f32(state.rate);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 8 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SetTime packet too short".to_string(),
            ));
        }
        let game_time = buf.get_i64();

        let size = read_varint(buf)? as usize;
        let mut clock_updates = HashMap::with_capacity(size);
        for _ in 0..size {
            let clock_id = read_varint(buf)?;
            let total_ticks = read_varlong(buf)?;
            if buf.remaining() < 8 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "SetTime packet too short for clock state".to_string(),
                ));
            }
            let partial_tick = buf.get_f32();
            let rate = buf.get_f32();
            clock_updates.insert(clock_id, crate::data::ClockNetworkState { total_ticks, partial_tick, rate });
        }

        Ok(Self { game_time, clock_updates })
    }
}

#[cfg(test)]
mod set_time_tests {
    use super::*;

    #[test]
    fn round_trips_with_clock_updates() {
        let mut clock_updates = HashMap::new();
        clock_updates.insert(0, crate::data::ClockNetworkState { total_ticks: 6000, partial_tick: 0.5, rate: 1.0 });
        let packet = ClientboundSetTimePacket { game_time: 123456, clock_updates };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        let mut frozen: Bytes = buf.freeze();
        let decoded = ClientboundSetTimePacket::deserialize(&mut frozen).expect("should decode");

        assert_eq!(decoded.game_time, 123456);
        assert_eq!(decoded.clock_updates.len(), 1);
        let state = decoded.clock_updates.get(&0).expect("clock 0 present");
        assert_eq!(state.total_ticks, 6000);
        assert_eq!(state.partial_tick, 0.5);
        assert_eq!(state.rate, 1.0);
    }

    #[test]
    fn round_trips_with_no_clock_updates() {
        let packet = ClientboundSetTimePacket { game_time: 42, clock_updates: HashMap::new() };
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        let mut frozen: Bytes = buf.freeze();
        let decoded = ClientboundSetTimePacket::deserialize(&mut frozen).expect("should decode");
        assert_eq!(decoded.game_time, 42);
        assert!(decoded.clock_updates.is_empty());
    }

    #[test]
    fn rate_zero_means_frozen_clock() {
        // A rate of 0.0 signals a non-advancing clock - the wire-level analog of the old
        // `tickDayTime = false` semantics (see `ClockNetworkState` doc).
        let mut clock_updates = HashMap::new();
        clock_updates.insert(1, crate::data::ClockNetworkState { total_ticks: 18000, partial_tick: 0.0, rate: 0.0 });
        let packet = ClientboundSetTimePacket { game_time: 18000, clock_updates };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        let mut frozen: Bytes = buf.freeze();
        let decoded = ClientboundSetTimePacket::deserialize(&mut frozen).expect("should decode");
        assert_eq!(decoded.clock_updates.get(&1).unwrap().rate, 0.0);
    }
}

/// System chat packet - system messages (not player chat)
///
/// Reference: https://wiki.vg/Protocol#System_Chat_Message
/// Game state packet ID: 107 (0x6B)
#[derive(Debug, Clone)]
pub struct ClientboundSystemChatPacket {
    /// Chat message as JSON text component
    pub content: String,
    /// Whether this is an overlay/actionbar message
    pub overlay: bool,
}

impl MinecraftPacket for ClientboundSystemChatPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.content);
        buf.put_u8(if self.overlay { 1 } else { 0 });
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let content = read_string(buf)?;
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SystemChat packet too short".to_string(),
            ));
        }
        let overlay = buf.get_u8() != 0;
        Ok(Self { content, overlay })
    }
}

/// Player abilities packet - flight, creative mode, walk/fly speed
///
/// Reference: https://wiki.vg/Protocol#Player_Abilities_.28clientbound.29
/// Game state packet ID: 50 (0x32)
#[derive(Debug, Clone, Copy)]
pub struct ClientboundPlayerAbilitiesPacket {
    /// Whether the player is invincible (creative/spectator mode)
    pub invincible: bool,
    /// Whether the player can fly
    pub can_fly: bool,
    /// Whether the player is currently flying
    pub flying: bool,
    /// Whether in creative mode (instant break)
    pub creative: bool,
    /// Flying speed (default 0.05)
    pub fly_speed: f32,
    /// Walking speed (default 0.1)
    pub walk_speed: f32,
}

impl ClientboundPlayerAbilitiesPacket {
    const FLAG_INVINCIBLE: u8 = 0x01;
    const FLAG_FLYING: u8 = 0x02;
    const FLAG_CAN_FLY: u8 = 0x04;
    const FLAG_CREATIVE: u8 = 0x08;
}

impl MinecraftPacket for ClientboundPlayerAbilitiesPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        let mut flags: u8 = 0;
        if self.invincible {
            flags |= Self::FLAG_INVINCIBLE;
        }
        if self.can_fly {
            flags |= Self::FLAG_CAN_FLY;
        }
        if self.flying {
            flags |= Self::FLAG_FLYING;
        }
        if self.creative {
            flags |= Self::FLAG_CREATIVE;
        }
        buf.put_u8(flags);
        buf.put_f32(self.fly_speed);
        buf.put_f32(self.walk_speed);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 9 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "PlayerAbilities packet too short".to_string(),
            ));
        }
        let flags = buf.get_u8();
        Ok(Self {
            invincible: (flags & Self::FLAG_INVINCIBLE) != 0,
            can_fly: (flags & Self::FLAG_CAN_FLY) != 0,
            flying: (flags & Self::FLAG_FLYING) != 0,
            creative: (flags & Self::FLAG_CREATIVE) != 0,
            fly_speed: buf.get_f32(),
            walk_speed: buf.get_f32(),
        })
    }
}

/// Move entity position packet - relative position update
///
/// Reference: https://wiki.vg/Protocol#Update_Entity_Position
/// Game state packet ID: 51 (0x33)
#[derive(Debug, Clone, Copy)]
pub struct ClientboundMoveEntityPosPacket {
    /// Entity ID
    pub entity_id: i32,
    /// Relative X movement (already divided by 4096 for convenience)
    pub delta_x: f64,
    /// Relative Y movement
    pub delta_y: f64,
    /// Relative Z movement
    pub delta_z: f64,
    /// Whether entity is on ground
    pub on_ground: bool,
}

impl MinecraftPacket for ClientboundMoveEntityPosPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        buf.put_i16((self.delta_x * 4096.0) as i16);
        buf.put_i16((self.delta_y * 4096.0) as i16);
        buf.put_i16((self.delta_z * 4096.0) as i16);
        buf.put_u8(if self.on_ground { 1 } else { 0 });
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        if buf.remaining() < 7 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "MoveEntityPos packet too short".to_string(),
            ));
        }
        let delta_x = buf.get_i16() as f64 / 4096.0;
        let delta_y = buf.get_i16() as f64 / 4096.0;
        let delta_z = buf.get_i16() as f64 / 4096.0;
        let on_ground = buf.get_u8() != 0;
        Ok(Self {
            entity_id,
            delta_x,
            delta_y,
            delta_z,
            on_ground,
        })
    }
}

/// Move entity position and rotation packet
///
/// Reference: https://wiki.vg/Protocol#Update_Entity_Position_and_Rotation
/// Game state packet ID: 52 (0x34)
#[derive(Debug, Clone, Copy)]
pub struct ClientboundMoveEntityPosRotPacket {
    /// Entity ID
    pub entity_id: i32,
    /// Relative X movement (already divided by 4096)
    pub delta_x: f64,
    /// Relative Y movement
    pub delta_y: f64,
    /// Relative Z movement
    pub delta_z: f64,
    /// Yaw rotation (degrees)
    pub yaw: f32,
    /// Pitch rotation (degrees)
    pub pitch: f32,
    /// Whether entity is on ground
    pub on_ground: bool,
}

impl MinecraftPacket for ClientboundMoveEntityPosRotPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        buf.put_i16((self.delta_x * 4096.0) as i16);
        buf.put_i16((self.delta_y * 4096.0) as i16);
        buf.put_i16((self.delta_z * 4096.0) as i16);
        buf.put_i8((self.yaw * 256.0 / 360.0) as i8);
        buf.put_i8((self.pitch * 256.0 / 360.0) as i8);
        buf.put_u8(if self.on_ground { 1 } else { 0 });
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        if buf.remaining() < 9 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "MoveEntityPosRot packet too short".to_string(),
            ));
        }
        let delta_x = buf.get_i16() as f64 / 4096.0;
        let delta_y = buf.get_i16() as f64 / 4096.0;
        let delta_z = buf.get_i16() as f64 / 4096.0;
        let yaw = buf.get_i8() as f32 * 360.0 / 256.0;
        let pitch = buf.get_i8() as f32 * 360.0 / 256.0;
        let on_ground = buf.get_u8() != 0;
        Ok(Self {
            entity_id,
            delta_x,
            delta_y,
            delta_z,
            yaw,
            pitch,
            on_ground,
        })
    }
}

/// Move entity rotation packet - rotation only update
///
/// Reference: https://wiki.vg/Protocol#Update_Entity_Rotation
/// Game state packet ID: 54 (0x36)
#[derive(Debug, Clone, Copy)]
pub struct ClientboundMoveEntityRotPacket {
    /// Entity ID
    pub entity_id: i32,
    /// Yaw rotation (degrees)
    pub yaw: f32,
    /// Pitch rotation (degrees)
    pub pitch: f32,
    /// Whether entity is on ground
    pub on_ground: bool,
}

impl MinecraftPacket for ClientboundMoveEntityRotPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        buf.put_i8((self.yaw * 256.0 / 360.0) as i8);
        buf.put_i8((self.pitch * 256.0 / 360.0) as i8);
        buf.put_u8(if self.on_ground { 1 } else { 0 });
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        if buf.remaining() < 3 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "MoveEntityRot packet too short".to_string(),
            ));
        }
        let yaw = buf.get_i8() as f32 * 360.0 / 256.0;
        let pitch = buf.get_i8() as f32 * 360.0 / 256.0;
        let on_ground = buf.get_u8() != 0;
        Ok(Self {
            entity_id,
            yaw,
            pitch,
            on_ground,
        })
    }
}

/// Move vehicle packet - server updating client's vehicle position
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/ClientboundMoveVehiclePacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/ClientboundMoveVehiclePacket.java
///
/// Game state packet ID: 55 (0x37)
#[derive(Debug, Clone, Copy)]
pub struct ClientboundMoveVehiclePacket {
    /// X position
    pub x: f64,
    /// Y position
    pub y: f64,
    /// Z position
    pub z: f64,
    /// Yaw rotation
    pub y_rot: f32,
    /// Pitch rotation
    pub x_rot: f32,
}

impl MinecraftPacket for ClientboundMoveVehiclePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_f64(self.x);
        buf.put_f64(self.y);
        buf.put_f64(self.z);
        buf.put_f32(self.y_rot);
        buf.put_f32(self.x_rot);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 32 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Not enough bytes for MoveVehicle packet".to_string(),
            ));
        }
        let x = buf.get_f64();
        let y = buf.get_f64();
        let z = buf.get_f64();
        let y_rot = buf.get_f32();
        let x_rot = buf.get_f32();

        Ok(Self {
            x,
            y,
            z,
            y_rot,
            x_rot,
        })
    }
}

/// Remove entities packet - despawn entities
///
/// Reference: https://wiki.vg/Protocol#Remove_Entities
/// Game state packet ID: 63 (0x3F)
#[derive(Debug, Clone)]
pub struct ClientboundRemoveEntitiesPacket {
    /// Entity IDs to remove
    pub entity_ids: Vec<i32>,
}

impl MinecraftPacket for ClientboundRemoveEntitiesPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_ids.len() as i32);
        for &id in &self.entity_ids {
            write_varint(buf, id);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let count = read_varint(buf)?;
        let mut entity_ids = Vec::with_capacity(count as usize);
        for _ in 0..count {
            entity_ids.push(read_varint(buf)?);
        }
        Ok(Self { entity_ids })
    }
}

/// Remove mob effect packet - removes a potion effect from an entity
///
/// Reference: https://wiki.vg/Protocol#Remove_Entity_Effect
/// Game state packet ID: 76
#[derive(Debug, Clone)]
pub struct ClientboundRemoveMobEffectPacket {
    /// Entity ID
    pub entity_id: i32,
    /// The effect to remove
    pub effect: crate::data::Effect,
}

impl MinecraftPacket for ClientboundRemoveMobEffectPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        write_varint(buf, self.effect.ordinal());
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        let effect_id = read_varint(buf)?;
        let effect = crate::data::Effect::from_id(effect_id).ok_or_else(|| {
            crate::error::JavaProtocolError::Decoding(format!(
                "Unknown effect ID: {effect_id}"
            ))
        })?;
        Ok(Self { entity_id, effect })
    }
}

/// Set entity motion/velocity packet
///
/// Reference: https://wiki.vg/Protocol#Set_Entity_Velocity
/// Game state packet ID: 87 (0x57)
#[derive(Debug, Clone, Copy)]
pub struct ClientboundSetEntityMotionPacket {
    /// Entity ID
    pub entity_id: i32,
    /// Velocity X, in the same units read_lp_vec3 produces (MCProtocolLib's
    /// ClientboundSetEntityMotionPacket stores a raw Vector3d, not a fixed-point *8000 value)
    pub velocity_x: f64,
    /// Velocity Y
    pub velocity_y: f64,
    /// Velocity Z
    pub velocity_z: f64,
}

impl MinecraftPacket for ClientboundSetEntityMotionPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        write_lp_vec3(buf, self.velocity_x, self.velocity_y, self.velocity_z);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        // LP Vec3 (low precision velocity) - compact variable-length encoding
        let (velocity_x, velocity_y, velocity_z) = read_lp_vec3(buf)?;
        Ok(Self {
            entity_id,
            velocity_x,
            velocity_y,
            velocity_z,
        })
    }
}

/// Respawn packet - sent when player respawns or changes dimension
///
/// Reference: https://wiki.vg/Protocol#Respawn
/// Game state packet ID: 68 (0x44)
#[derive(Debug, Clone)]
pub struct ClientboundRespawnPacket {
    /// Dimension type (registry ID)
    pub dimension_type: i32,
    /// Dimension name (e.g., "minecraft:overworld")
    pub dimension_name: String,
    /// Hashed seed for biome noise
    pub hashed_seed: i64,
    /// Game mode (0=survival, 1=creative, 2=adventure, 3=spectator)
    pub game_mode: u8,
    /// Previous game mode (-1 if none)
    pub previous_game_mode: i8,
    /// Is debug world
    pub is_debug: bool,
    /// Is flat/superflat world
    pub is_flat: bool,
    /// Data kept flags
    pub data_kept: u8,
    /// Portal cooldown in ticks
    pub portal_cooldown: i32,
    /// Sea level
    pub sea_level: i32,
}

impl MinecraftPacket for ClientboundRespawnPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.dimension_type);
        write_string(buf, &self.dimension_name);
        buf.put_i64(self.hashed_seed);
        buf.put_u8(self.game_mode);
        buf.put_i8(self.previous_game_mode);
        buf.put_u8(if self.is_debug { 1 } else { 0 });
        buf.put_u8(if self.is_flat { 1 } else { 0 });
        buf.put_u8(self.data_kept);
        write_varint(buf, self.portal_cooldown);
        write_varint(buf, self.sea_level);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let dimension_type = read_varint(buf)?;
        let dimension_name = read_string(buf)?;
        if buf.remaining() < 8 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Respawn packet too short".to_string(),
            ));
        }
        let hashed_seed = buf.get_i64();
        let game_mode = buf.get_u8();
        let previous_game_mode = buf.get_i8();
        let is_debug = buf.get_u8() != 0;
        let is_flat = buf.get_u8() != 0;
        let data_kept = buf.get_u8();
        let portal_cooldown = read_varint(buf)?;
        let sea_level = read_varint(buf)?;

        Ok(Self {
            dimension_type,
            dimension_name,
            hashed_seed,
            game_mode,
            previous_game_mode,
            is_debug,
            is_flat,
            data_kept,
            portal_cooldown,
            sea_level,
        })
    }
}

// ============================================================================
// Title packets
// ============================================================================

/// Set title text packet
///
/// Game state packet ID: 100 (0x64)
#[derive(Debug, Clone)]
pub struct ClientboundSetTitleTextPacket {
    /// Title text as JSON text component
    pub text: String,
}

impl MinecraftPacket for ClientboundSetTitleTextPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.text);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            text: read_string(buf)?,
        })
    }
}

/// Set subtitle text packet
///
/// Game state packet ID: 98 (0x62)
#[derive(Debug, Clone)]
pub struct ClientboundSetSubtitleTextPacket {
    /// Subtitle text as JSON text component
    pub text: String,
}

impl MinecraftPacket for ClientboundSetSubtitleTextPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.text);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            text: read_string(buf)?,
        })
    }
}

/// Set action bar text packet
///
/// Game state packet ID: 73 (0x49)
#[derive(Debug, Clone)]
pub struct ClientboundSetActionBarTextPacket {
    /// Action bar text as JSON text component
    pub text: String,
}

impl MinecraftPacket for ClientboundSetActionBarTextPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.text);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            text: read_string(buf)?,
        })
    }
}

/// Set titles animation packet
///
/// Game state packet ID: 101 (0x65)
#[derive(Debug, Clone, Copy)]
pub struct ClientboundSetTitlesAnimationPacket {
    /// Fade in time in ticks
    pub fade_in: i32,
    /// Stay time in ticks
    pub stay: i32,
    /// Fade out time in ticks
    pub fade_out: i32,
}

impl MinecraftPacket for ClientboundSetTitlesAnimationPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i32(self.fade_in);
        buf.put_i32(self.stay);
        buf.put_i32(self.fade_out);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 12 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SetTitlesAnimation packet too short".to_string(),
            ));
        }
        Ok(Self {
            fade_in: buf.get_i32(),
            stay: buf.get_i32(),
            fade_out: buf.get_i32(),
        })
    }
}

/// Clear titles packet
///
/// Game state packet ID: 14 (0x0E)
#[derive(Debug, Clone, Copy)]
pub struct ClientboundClearTitlesPacket {
    /// Whether to reset animation times
    pub reset: bool,
}

impl MinecraftPacket for ClientboundClearTitlesPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_u8(if self.reset { 1 } else { 0 });
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "ClearTitles packet too short".to_string(),
            ));
        }
        Ok(Self {
            reset: buf.get_u8() != 0,
        })
    }
}

// ============================================================================
// Player combat packets
// ============================================================================

/// Player combat kill packet - sent when a player dies
///
/// Reference: https://wiki.vg/Protocol#Player_Combat_Kill
/// Game state packet ID: 66 (0x42)
#[derive(Debug, Clone)]
pub struct ClientboundPlayerCombatKillPacket {
    /// Entity ID of the player who died
    pub player_id: i32,
    /// Death message (Component serialized as JSON)
    pub message: String,
}

impl MinecraftPacket for ClientboundPlayerCombatKillPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.player_id);
        write_string(buf, &self.message);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let player_id = read_varint(buf)?;
        let message = read_string(buf)?;
        Ok(Self { player_id, message })
    }
}

// ============================================================================
// Entity spawn packets
// ============================================================================

/// Entity-specific spawn data
#[derive(Debug, Clone)]
pub enum ObjectData {
    /// No additional data
    None,
    /// Generic integer value
    Generic(i32),
    /// Falling block data (block state ID)
    FallingBlock { block_state: i32 },
    /// Projectile owner entity ID
    Projectile { owner_id: i32 },
    /// Direction for hanging entities (item frames, paintings)
    Direction(Direction),
    /// Warden emergence state
    Warden { emerging: bool },
}

/// Add entity packet - spawns a new entity
///
/// Reference: https://wiki.vg/Protocol#Spawn_Entity
/// Game state packet ID: 1 (0x01)
#[derive(Debug, Clone)]
pub struct ClientboundAddEntityPacket {
    /// Entity ID
    pub entity_id: i32,
    /// Entity UUID
    pub uuid: uuid::Uuid,
    /// Entity type ID
    pub entity_type: i32,
    /// X position
    pub x: f64,
    /// Y position
    pub y: f64,
    /// Z position
    pub z: f64,
    /// Velocity X
    pub velocity_x: f64,
    /// Velocity Y
    pub velocity_y: f64,
    /// Velocity Z
    pub velocity_z: f64,
    /// Pitch rotation (degrees)
    pub pitch: f32,
    /// Yaw rotation (degrees)
    pub yaw: f32,
    /// Head yaw rotation (degrees)
    pub head_yaw: f32,
    /// Entity-specific data
    pub data: ObjectData,
}

impl MinecraftPacket for ClientboundAddEntityPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        buf.put_u128(self.uuid.as_u128());
        write_varint(buf, self.entity_type);
        buf.put_f64(self.x);
        buf.put_f64(self.y);
        buf.put_f64(self.z);
        write_lp_vec3(buf, self.velocity_x, self.velocity_y, self.velocity_z);
        buf.put_i8((self.pitch * 256.0 / 360.0) as i8);
        buf.put_i8((self.yaw * 256.0 / 360.0) as i8);
        buf.put_i8((self.head_yaw * 256.0 / 360.0) as i8);

        let data_value = match &self.data {
            ObjectData::None => 0,
            ObjectData::Generic(v) => *v,
            ObjectData::FallingBlock { block_state } => *block_state,
            ObjectData::Projectile { owner_id } => *owner_id,
            ObjectData::Direction(d) => *d as i32,
            ObjectData::Warden { emerging } => if *emerging { 1 } else { 0 },
        };
        write_varint(buf, data_value);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;

        if buf.remaining() < 16 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "AddEntity packet too short for UUID".to_string(),
            ));
        }
        let uuid = uuid::Uuid::from_u128(buf.get_u128());

        let entity_type = read_varint(buf)?;

        if buf.remaining() < 24 {
            return Err(crate::error::JavaProtocolError::Decoding(
                format!("AddEntity packet too short for position: entity_id={}, entity_type={}, remaining={}", entity_id, entity_type, buf.remaining()),
            ));
        }

        let x = buf.get_f64();
        let y = buf.get_f64();
        let z = buf.get_f64();

        // LP Vec3 (low precision velocity) - compact variable-length encoding
        let (velocity_x, velocity_y, velocity_z) = read_lp_vec3(buf)?;

        let pitch = buf.get_i8() as f32 * 360.0 / 256.0;
        let yaw = buf.get_i8() as f32 * 360.0 / 256.0;
        let head_yaw = buf.get_i8() as f32 * 360.0 / 256.0;

        let data_value = read_varint(buf)?;

        // Parse data based on entity type
        // Entity type IDs from MCProtocolLib EntityType enum (alphabetical ordering)
        // See: geyserite-protocol-java/src/data/entity_type.rs
        const FALLING_BLOCK: i32 = 51;
        const ITEM_FRAME: i32 = 73;
        const GLOW_ITEM_FRAME: i32 = 60;
        const PAINTING: i32 = 93;
        const WARDEN: i32 = 142;
        // Projectile types
        const ARROW: i32 = 6;
        const SPECTRAL_ARROW: i32 = 123;
        const TRIDENT: i32 = 135;
        const FIREBALL: i32 = 52;
        const SMALL_FIREBALL: i32 = 118;
        const DRAGON_FIREBALL: i32 = 37;
        const WITHER_SKULL: i32 = 147;
        const FISHING_BOBBER: i32 = 156;

        let data = if entity_type == FALLING_BLOCK {
            ObjectData::FallingBlock {
                block_state: data_value,
            }
        } else if entity_type == ITEM_FRAME
            || entity_type == GLOW_ITEM_FRAME
            || entity_type == PAINTING
        {
            ObjectData::Direction(
                Direction::from_id(data_value).unwrap_or(Direction::South),
            )
        } else if entity_type == WARDEN {
            ObjectData::Warden {
                emerging: data_value != 0,
            }
        } else if matches!(
            entity_type,
            ARROW | SPECTRAL_ARROW
                | TRIDENT
                | FIREBALL
                | SMALL_FIREBALL
                | DRAGON_FIREBALL
                | WITHER_SKULL
                | FISHING_BOBBER
        ) {
            ObjectData::Projectile {
                owner_id: data_value,
            }
        } else if data_value == 0 {
            ObjectData::None
        } else {
            ObjectData::Generic(data_value)
        };

        Ok(Self {
            entity_id,
            uuid,
            entity_type,
            x,
            y,
            z,
            velocity_x,
            velocity_y,
            velocity_z,
            pitch,
            yaw,
            head_yaw,
            data,
        })
    }
}

// ============================================================================
// Login/Game join packets
// ============================================================================

/// Global position (dimension + block position)
#[derive(Debug, Clone)]
pub struct GlobalPos {
    /// Dimension identifier (e.g., "minecraft:overworld")
    pub dimension: String,
    /// Block position (packed x, y, z)
    pub position: BlockPos,
}

/// Block position
#[derive(Debug, Clone, Copy)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    /// Create a new BlockPos from coordinates
    pub fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// Decode from packed long format (Java's BlockPos encoding)
    pub fn from_packed(packed: i64) -> Self {
        // Java BlockPos encoding:
        // x: bits 38-63 (26 bits, signed)
        // z: bits 12-37 (26 bits, signed)
        // y: bits 0-11 (12 bits, signed)
        let x = (packed >> 38) as i32;
        let y = ((packed << 52) >> 52) as i32; // Sign-extend the 12-bit value
        let z = ((packed << 26) >> 38) as i32;
        Self { x, y, z }
    }

    /// Encode to packed long format
    pub fn to_packed(&self) -> i64 {
        ((self.x as i64 & 0x3FFFFFF) << 38)
            | ((self.z as i64 & 0x3FFFFFF) << 12)
            | (self.y as i64 & 0xFFF)
    }
}

/// Player spawn info (common spawn information)
#[derive(Debug, Clone)]
pub struct PlayerSpawnInfo {
    /// Dimension ID (registry index)
    pub dimension: i32,
    /// World name (resource location)
    pub world_name: String,
    /// Hashed seed for biome noise
    pub hashed_seed: i64,
    /// Player game mode
    pub game_mode: GameMode,
    /// Previous game mode (None if not set)
    pub previous_gamemode: Option<GameMode>,
    /// Is debug world
    pub is_debug: bool,
    /// Is flat/superflat world
    pub is_flat: bool,
    /// Last death position (if any)
    pub last_death_pos: Option<GlobalPos>,
    /// Portal cooldown in ticks
    pub portal_cooldown: i32,
    /// Sea level Y coordinate
    pub sea_level: i32,
}

impl PlayerSpawnInfo {
    pub fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let dimension = read_varint(buf)?;

        // Read world name (resource location / identifier)
        let world_name = read_string(buf)?;

        if buf.remaining() < 8 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "PlayerSpawnInfo too short for hashed_seed".to_string(),
            ));
        }
        let hashed_seed = buf.get_i64();

        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "PlayerSpawnInfo too short for game_mode".to_string(),
            ));
        }
        let game_mode_id = buf.get_i8();
        let game_mode = GameMode::from_id(game_mode_id).unwrap_or(GameMode::Survival);

        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "PlayerSpawnInfo too short for previous_gamemode".to_string(),
            ));
        }
        let previous_gamemode_id = buf.get_i8();
        let previous_gamemode = GameMode::from_nullable_id(previous_gamemode_id);

        if buf.remaining() < 2 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "PlayerSpawnInfo too short for flags".to_string(),
            ));
        }
        let is_debug = buf.get_u8() != 0;
        let is_flat = buf.get_u8() != 0;

        // Read optional last death position
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "PlayerSpawnInfo too short for death_pos presence".to_string(),
            ));
        }
        let has_death_pos = buf.get_u8() != 0;
        let last_death_pos = if has_death_pos {
            let dimension = read_string(buf)?;
            if buf.remaining() < 8 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "PlayerSpawnInfo too short for death_pos position".to_string(),
                ));
            }
            let packed = buf.get_i64();
            Some(GlobalPos {
                dimension,
                position: BlockPos::from_packed(packed),
            })
        } else {
            None
        };

        let portal_cooldown = read_varint(buf)?;
        let sea_level = read_varint(buf)?;

        Ok(Self {
            dimension,
            world_name,
            hashed_seed,
            game_mode,
            previous_gamemode,
            is_debug,
            is_flat,
            last_death_pos,
            portal_cooldown,
            sea_level,
        })
    }
}

/// Login packet - sent when player joins the game (GAME state)
///
/// This is the "Join Game" packet that initializes the player in the world.
/// It contains dimension info, game mode, and world settings.
///
/// Reference: https://wiki.vg/Protocol#Login_.28play.29
/// Game state packet ID: 48 (0x30)
#[derive(Debug, Clone)]
pub struct ClientboundLoginPacket {
    /// The player's entity ID
    pub entity_id: i32,
    /// Whether hardcore mode is enabled
    pub is_hardcore: bool,
    /// List of dimension/world names the server has
    pub world_names: Vec<String>,
    /// Maximum players shown in tab list
    pub max_players: i32,
    /// Render distance (chunks)
    pub view_distance: i32,
    /// Simulation distance (entity/block ticking)
    pub simulation_distance: i32,
    /// Whether to show reduced debug info
    pub reduced_debug_info: bool,
    /// Whether to show respawn screen on death
    pub enable_respawn_screen: bool,
    /// Whether crafting requires recipes
    pub do_limited_crafting: bool,
    /// Common spawn info (dimension, game mode, etc.)
    pub spawn_info: PlayerSpawnInfo,
    /// Whether the server is running in online (Mojang-authenticated) mode.
    ///
    /// New in protocol 776 (26.2) - read/written between `spawn_info` and
    /// `enforces_secure_chat`.
    pub online_mode: bool,
    /// Whether server enforces secure chat
    pub enforces_secure_chat: bool,
}

impl MinecraftPacket for ClientboundLoginPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i32(self.entity_id);
        buf.put_u8(if self.is_hardcore { 1 } else { 0 });
        write_varint(buf, self.world_names.len() as i32);
        for name in &self.world_names {
            write_string(buf, name);
        }
        write_varint(buf, self.max_players);
        write_varint(buf, self.view_distance);
        write_varint(buf, self.simulation_distance);
        buf.put_u8(if self.reduced_debug_info { 1 } else { 0 });
        buf.put_u8(if self.enable_respawn_screen { 1 } else { 0 });
        buf.put_u8(if self.do_limited_crafting { 1 } else { 0 });
        // spawn_info serialization would go here
        buf.put_u8(if self.online_mode { 1 } else { 0 });
        buf.put_u8(if self.enforces_secure_chat { 1 } else { 0 });
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 5 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Login packet too short".to_string(),
            ));
        }

        let entity_id = buf.get_i32();
        let is_hardcore = buf.get_u8() != 0;

        // Read world names array
        let world_count = read_varint(buf)?;
        let mut world_names = Vec::with_capacity(world_count as usize);
        for _ in 0..world_count {
            world_names.push(read_string(buf)?);
        }

        let max_players = read_varint(buf)?;
        let view_distance = read_varint(buf)?;
        let simulation_distance = read_varint(buf)?;

        if buf.remaining() < 3 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Login packet too short for flags".to_string(),
            ));
        }
        let reduced_debug_info = buf.get_u8() != 0;
        let enable_respawn_screen = buf.get_u8() != 0;
        let do_limited_crafting = buf.get_u8() != 0;

        // Read player spawn info
        let spawn_info = PlayerSpawnInfo::deserialize(buf)?;

        if buf.remaining() < 2 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Login packet too short for online_mode/secure_chat".to_string(),
            ));
        }
        // New in protocol 776 (26.2): online_mode was inserted between spawn_info and
        // enforces_secure_chat.
        let online_mode = buf.get_u8() != 0;
        let enforces_secure_chat = buf.get_u8() != 0;

        Ok(Self {
            entity_id,
            is_hardcore,
            world_names,
            max_players,
            view_distance,
            simulation_distance,
            reduced_debug_info,
            enable_respawn_screen,
            do_limited_crafting,
            spawn_info,
            online_mode,
            enforces_secure_chat,
        })
    }
}

#[cfg(test)]
mod login_online_mode_tests {
    use super::*;

    /// Builds a minimal wire-valid `PlayerSpawnInfo` payload.
    fn write_minimal_spawn_info(buf: &mut BytesMut) {
        write_varint(buf, 0); // dimension
        write_string(buf, "minecraft:overworld"); // world_name
        buf.put_i64(0); // hashed_seed
        buf.put_i8(0); // game_mode = Survival
        buf.put_i8(-1); // previous_gamemode = None
        buf.put_u8(0); // is_debug
        buf.put_u8(0); // is_flat
        buf.put_u8(0); // has_death_pos = false
        write_varint(buf, 0); // portal_cooldown
        write_varint(buf, 63); // sea_level
    }

    /// New in protocol 776 (26.2): `online_mode` sits between `spawn_info` and
    /// `enforces_secure_chat` on the wire. Uses distinct true/false values for the two flags
    /// so a field-order swap would be caught.
    #[test]
    fn login_packet_reads_online_mode_before_enforces_secure_chat() {
        let mut buf = BytesMut::new();
        buf.put_i32(42); // entity_id
        buf.put_u8(0); // is_hardcore = false
        write_varint(&mut buf, 0); // world_names count
        write_varint(&mut buf, 20); // max_players
        write_varint(&mut buf, 10); // view_distance
        write_varint(&mut buf, 10); // simulation_distance
        buf.put_u8(0); // reduced_debug_info
        buf.put_u8(1); // enable_respawn_screen
        buf.put_u8(0); // do_limited_crafting
        write_minimal_spawn_info(&mut buf);
        buf.put_u8(1); // online_mode = true
        buf.put_u8(0); // enforces_secure_chat = false

        let mut frozen: Bytes = buf.freeze();
        let packet =
            ClientboundLoginPacket::deserialize(&mut frozen).expect("should decode Login packet");

        assert_eq!(packet.entity_id, 42);
        assert!(packet.online_mode);
        assert!(!packet.enforces_secure_chat);
        assert_eq!(frozen.remaining(), 0);
    }

    #[test]
    fn login_packet_reads_online_mode_false() {
        let mut buf = BytesMut::new();
        buf.put_i32(1);
        buf.put_u8(0);
        write_varint(&mut buf, 0);
        write_varint(&mut buf, 20);
        write_varint(&mut buf, 10);
        write_varint(&mut buf, 10);
        buf.put_u8(0);
        buf.put_u8(1);
        buf.put_u8(0);
        write_minimal_spawn_info(&mut buf);
        buf.put_u8(0); // online_mode = false
        buf.put_u8(1); // enforces_secure_chat = true

        let mut frozen: Bytes = buf.freeze();
        let packet =
            ClientboundLoginPacket::deserialize(&mut frozen).expect("should decode Login packet");

        assert!(!packet.online_mode);
        assert!(packet.enforces_secure_chat);
    }
}

// ============================================================================
// Player Position Packet (0x46 = 70)
// ============================================================================

/// Position element flags - which components are relative vs absolute
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionElement {
    X,
    Y,
    Z,
    YRot,
    XRot,
    DeltaX,
    DeltaY,
    DeltaZ,
    RotateDelta,
}

impl PositionElement {
    pub const ALL: &'static [PositionElement] = &[
        PositionElement::X,
        PositionElement::Y,
        PositionElement::Z,
        PositionElement::YRot,
        PositionElement::XRot,
        PositionElement::DeltaX,
        PositionElement::DeltaY,
        PositionElement::DeltaZ,
        PositionElement::RotateDelta,
    ];

    pub fn bit(self) -> u32 {
        1 << (self as u32)
    }
}

/// Relative/absolute position flags
#[derive(Debug, Clone, Default)]
pub struct PositionFlags {
    pub flags: u32,
}

impl PositionFlags {
    pub fn new(flags: u32) -> Self {
        Self { flags }
    }

    pub fn contains(&self, element: PositionElement) -> bool {
        (self.flags & element.bit()) != 0
    }

    pub fn is_x_relative(&self) -> bool {
        self.contains(PositionElement::X)
    }

    pub fn is_y_relative(&self) -> bool {
        self.contains(PositionElement::Y)
    }

    pub fn is_z_relative(&self) -> bool {
        self.contains(PositionElement::Z)
    }

    pub fn is_y_rot_relative(&self) -> bool {
        self.contains(PositionElement::YRot)
    }

    pub fn is_x_rot_relative(&self) -> bool {
        self.contains(PositionElement::XRot)
    }

    pub fn is_delta_x_relative(&self) -> bool {
        self.contains(PositionElement::DeltaX)
    }

    pub fn is_delta_y_relative(&self) -> bool {
        self.contains(PositionElement::DeltaY)
    }

    pub fn is_delta_z_relative(&self) -> bool {
        self.contains(PositionElement::DeltaZ)
    }

    pub fn is_rotate_delta(&self) -> bool {
        self.contains(PositionElement::RotateDelta)
    }
}

/// 3D vector (f64)
#[derive(Debug, Clone, Copy, Default)]
pub struct Vec3d {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3d {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn add(&self, x: f64, y: f64, z: f64) -> Self {
        Self {
            x: self.x + x,
            y: self.y + y,
            z: self.z + z,
        }
    }

    pub fn to_f32(&self) -> (f32, f32, f32) {
        (self.x as f32, self.y as f32, self.z as f32)
    }
}

/// Player position/teleport packet - synchronizes player position from Java server
///
/// This is critical for teleportation and initial spawn positioning.
#[derive(Debug, Clone)]
pub struct ClientboundPlayerPositionPacket {
    /// Teleport ID - must be confirmed by client
    pub id: i32,
    /// Position (can be relative or absolute based on flags)
    pub position: Vec3d,
    /// Delta movement/velocity
    pub delta_movement: Vec3d,
    /// Yaw rotation (horizontal)
    pub y_rot: f32,
    /// Pitch rotation (vertical)
    pub x_rot: f32,
    /// Which position/rotation elements are relative vs absolute
    pub relatives: PositionFlags,
}

impl MinecraftPacket for ClientboundPlayerPositionPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.id);
        buf.put_f64(self.position.x);
        buf.put_f64(self.position.y);
        buf.put_f64(self.position.z);
        buf.put_f64(self.delta_movement.x);
        buf.put_f64(self.delta_movement.y);
        buf.put_f64(self.delta_movement.z);
        buf.put_f32(self.y_rot);
        buf.put_f32(self.x_rot);
        buf.put_i32(self.relatives.flags as i32);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let id = read_varint(buf)?;

        let x = buf.get_f64();
        let y = buf.get_f64();
        let z = buf.get_f64();
        let position = Vec3d::new(x, y, z);

        let dx = buf.get_f64();
        let dy = buf.get_f64();
        let dz = buf.get_f64();
        let delta_movement = Vec3d::new(dx, dy, dz);

        let y_rot = buf.get_f32();
        let x_rot = buf.get_f32();

        let flags = buf.get_i32() as u32;
        let relatives = PositionFlags::new(flags);

        Ok(Self {
            id,
            position,
            delta_movement,
            y_rot,
            x_rot,
            relatives,
        })
    }
}

// ============================================================================
// Chunk-related packets
// ============================================================================

/// Chunk batch finished packet - signals end of a chunk batch
///
/// The client should respond with ServerboundChunkBatchReceivedPacket.
/// Game state packet ID: 11
#[derive(Debug, Clone, Copy)]
pub struct ClientboundChunkBatchFinishedPacket {
    /// Number of chunks in the batch
    pub batch_size: i32,
}

impl MinecraftPacket for ClientboundChunkBatchFinishedPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.batch_size);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let batch_size = read_varint(buf)?;
        Ok(Self { batch_size })
    }
}

/// Chunk batch start packet - signals start of a chunk batch
///
/// This is an empty packet that signals the start of a new chunk batch.
/// Game state packet ID: 12
#[derive(Debug, Clone, Copy, Default)]
pub struct ClientboundChunkBatchStartPacket;

impl MinecraftPacket for ClientboundChunkBatchStartPacket {
    fn serialize(&self, _: &mut BytesMut) {
        // No payload - marker packet per protocol spec
    }

    fn deserialize(_: &mut Bytes) -> Result<Self> {
        // No payload - marker packet per protocol spec
        Ok(Self)
    }
}

/// Explode packet - handles explosion effects (TNT, creepers, etc)
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundExplodePacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundExplodePacket.java
///
/// Game state packet ID: 36
#[derive(Debug, Clone)]
pub struct ClientboundExplodePacket {
    /// Explosion center X
    pub center_x: f64,
    /// Explosion center Y
    pub center_y: f64,
    /// Explosion center Z
    pub center_z: f64,
    /// Explosion power/radius
    pub radius: f32,
    /// Number of blocks affected (not actually used by Geyser, but in protocol)
    pub block_count: i32,
    /// Player knockback (if affected)
    pub player_knockback: Option<(f64, f64, f64)>,
    /// The particle to show for the explosion
    pub explosion_particle: crate::data::Particle,
    /// The sound to play for the explosion
    pub explosion_sound: crate::data::Sound,
    /// Weighted list of block particles
    pub block_particles: crate::data::WeightedList<crate::data::BlockParticleInfo>,
}

impl MinecraftPacket for ClientboundExplodePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_f64(self.center_x);
        buf.put_f64(self.center_y);
        buf.put_f64(self.center_z);
        buf.put_f32(self.radius);
        buf.put_i32(self.block_count);
        // Optional knockback
        if let Some((kx, ky, kz)) = self.player_knockback {
            buf.put_u8(1); // present
            buf.put_f64(kx);
            buf.put_f64(ky);
            buf.put_f64(kz);
        } else {
            buf.put_u8(0); // not present
        }
        self.explosion_particle.write(buf);
        self.explosion_sound.write(buf);
        self.block_particles.write(buf, |buf, info| info.write(buf));
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let center_x = buf.get_f64();
        let center_y = buf.get_f64();
        let center_z = buf.get_f64();
        let radius = buf.get_f32();
        let block_count = buf.get_i32();

        // Optional knockback
        let has_knockback = buf.get_u8() != 0;
        let player_knockback = if has_knockback {
            Some((buf.get_f64(), buf.get_f64(), buf.get_f64()))
        } else {
            None
        };

        let explosion_particle = crate::data::Particle::read(buf)?;
        let explosion_sound = crate::data::Sound::read(buf)?;
        let block_particles = crate::data::WeightedList::read(buf, crate::data::BlockParticleInfo::read)?;

        Ok(Self {
            center_x,
            center_y,
            center_z,
            radius,
            block_count,
            player_knockback,
            explosion_particle,
            explosion_sound,
            block_particles,
        })
    }
}

/// Forget level chunk packet - tells client to unload a chunk
///
/// The chunk position is encoded as a single long.
/// Game state packet ID: 37
#[derive(Debug, Clone, Copy)]
pub struct ClientboundForgetLevelChunkPacket {
    /// Chunk X coordinate
    pub x: i32,
    /// Chunk Z coordinate
    pub z: i32,
}

impl MinecraftPacket for ClientboundForgetLevelChunkPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        // Encode x and z into a single long (x in lower 32 bits, z in upper 32 bits)
        let chunk_pos = (self.x as i64 & 0xFFFFFFFF) | ((self.z as i64 & 0xFFFFFFFF) << 32);
        buf.put_i64(chunk_pos);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 8 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "ForgetLevelChunk packet too short".to_string(),
            ));
        }
        let chunk_pos = buf.get_i64();
        let x = chunk_pos as i32;
        let z = (chunk_pos >> 32) as i32;
        Ok(Self { x, z })
    }
}

/// Set chunk cache center packet - updates the center of the client's chunk loading
///
/// This tells the client where to center its chunk loading around.
/// Game state packet ID: 92
#[derive(Debug, Clone, Copy)]
pub struct ClientboundSetChunkCacheCenterPacket {
    /// Chunk X coordinate
    pub chunk_x: i32,
    /// Chunk Z coordinate
    pub chunk_z: i32,
}

impl MinecraftPacket for ClientboundSetChunkCacheCenterPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.chunk_x);
        write_varint(buf, self.chunk_z);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let chunk_x = read_varint(buf)?;
        let chunk_z = read_varint(buf)?;
        Ok(Self { chunk_x, chunk_z })
    }
}

/// Set chunk cache radius packet - updates the client's view distance
///
/// This tells the client the server's render distance.
/// Game state packet ID: 93
#[derive(Debug, Clone, Copy)]
pub struct ClientboundSetChunkCacheRadiusPacket {
    /// View distance in chunks
    pub view_distance: i32,
}

impl MinecraftPacket for ClientboundSetChunkCacheRadiusPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.view_distance);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let view_distance = read_varint(buf)?;
        Ok(Self { view_distance })
    }
}

/// Set default spawn position packet - sets the world spawn point
///
/// Tells the client where the world spawn is located (for compass pointing, respawn, etc.)
/// Game state packet ID: 95
#[derive(Debug, Clone)]
pub struct ClientboundSetDefaultSpawnPositionPacket {
    /// Global position (dimension + block position)
    pub global_pos: GlobalPos,
    /// Spawn angle (yaw)
    pub yaw: f32,
    /// Spawn angle (pitch)
    pub pitch: f32,
}

impl MinecraftPacket for ClientboundSetDefaultSpawnPositionPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        // Write dimension as resource location
        write_string(buf, &self.global_pos.dimension);
        // Write position as packed long
        buf.put_i64(self.global_pos.position.to_packed());
        buf.put_f32(self.yaw);
        buf.put_f32(self.pitch);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        // Read dimension as resource location
        let dimension = read_string(buf)?;
        // Read position as packed long
        if buf.remaining() < 16 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SetDefaultSpawnPosition packet too short".to_string(),
            ));
        }
        let packed_pos = buf.get_i64();
        let position = BlockPos::from_packed(packed_pos);
        let yaw = buf.get_f32();
        let pitch = buf.get_f32();

        Ok(Self {
            global_pos: GlobalPos { dimension, position },
            yaw,
            pitch,
        })
    }
}

// ============================================================================
// Player info packets
// ============================================================================

/// Player list entry action flags
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerListEntryAction(u8);

impl PlayerListEntryAction {
    pub const ADD_PLAYER: u8 = 0x01;
    pub const INITIALIZE_CHAT: u8 = 0x02;
    pub const UPDATE_GAME_MODE: u8 = 0x04;
    pub const UPDATE_LISTED: u8 = 0x08;
    pub const UPDATE_LATENCY: u8 = 0x10;
    pub const UPDATE_DISPLAY_NAME: u8 = 0x20;
    pub const UPDATE_LIST_ORDER: u8 = 0x40;
    pub const UPDATE_HAT: u8 = 0x80;

    pub fn new(value: u8) -> Self {
        Self(value)
    }

    pub fn value(&self) -> u8 {
        self.0
    }

    pub fn has_add_player(&self) -> bool {
        (self.0 & Self::ADD_PLAYER) != 0
    }

    pub fn has_initialize_chat(&self) -> bool {
        (self.0 & Self::INITIALIZE_CHAT) != 0
    }

    pub fn has_update_game_mode(&self) -> bool {
        (self.0 & Self::UPDATE_GAME_MODE) != 0
    }

    pub fn has_update_listed(&self) -> bool {
        (self.0 & Self::UPDATE_LISTED) != 0
    }

    pub fn has_update_latency(&self) -> bool {
        (self.0 & Self::UPDATE_LATENCY) != 0
    }

    pub fn has_update_display_name(&self) -> bool {
        (self.0 & Self::UPDATE_DISPLAY_NAME) != 0
    }

    pub fn has_update_list_order(&self) -> bool {
        (self.0 & Self::UPDATE_LIST_ORDER) != 0
    }

    pub fn has_update_hat(&self) -> bool {
        (self.0 & Self::UPDATE_HAT) != 0
    }
}

/// Game profile property (e.g., textures)
#[derive(Debug, Clone)]
pub struct GameProfileProperty {
    pub name: String,
    pub value: String,
    pub signature: Option<String>,
}

/// Player list entry from server
#[derive(Debug, Clone)]
pub struct PlayerListEntry {
    /// Player UUID
    pub profile_id: uuid::Uuid,
    /// Player name (only set on ADD_PLAYER)
    pub name: Option<String>,
    /// Game profile properties (e.g., textures)
    pub properties: Vec<GameProfileProperty>,
    /// Whether player is listed in tab
    pub listed: bool,
    /// Player latency in milliseconds
    pub latency: i32,
    /// Player game mode
    pub game_mode: GameMode,
    /// Display name (JSON text component)
    pub display_name: Option<String>,
    /// List order position
    pub list_order: i32,
    /// Whether to show hat layer
    pub show_hat: bool,
}

impl PlayerListEntry {
    pub fn new(profile_id: uuid::Uuid) -> Self {
        Self {
            profile_id,
            name: None,
            properties: Vec::new(),
            listed: false,
            latency: 0,
            game_mode: GameMode::Survival,
            display_name: None,
            list_order: 0,
            show_hat: false,
        }
    }
}

/// Player info update packet - adds players and updates their info
///
/// Reference: https://wiki.vg/Protocol#Player_Info_Update
/// Game state packet ID: 68
#[derive(Debug, Clone)]
pub struct ClientboundPlayerInfoUpdatePacket {
    /// Action flags indicating which fields are present
    pub actions: PlayerListEntryAction,
    /// Player entries
    pub entries: Vec<PlayerListEntry>,
}

impl MinecraftPacket for ClientboundPlayerInfoUpdatePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_u8(self.actions.value());
        write_varint(buf, self.entries.len() as i32);
        for entry in &self.entries {
            buf.put_u128(entry.profile_id.as_u128());
            if self.actions.has_add_player() {
                write_string(buf, entry.name.as_deref().unwrap_or(""));
                write_varint(buf, entry.properties.len() as i32);
                for prop in &entry.properties {
                    write_string(buf, &prop.name);
                    write_string(buf, &prop.value);
                    if let Some(sig) = &prop.signature {
                        buf.put_u8(1);
                        write_string(buf, sig);
                    } else {
                        buf.put_u8(0);
                    }
                }
            }
            // Note: INITIALIZE_CHAT serialization not implemented - chat session crypto
            // requires UUID, expiry, public key, and signature fields. Geyser doesn't
            // use signed chat authentication so this is intentionally omitted.
            if self.actions.has_update_game_mode() {
                write_varint(buf, entry.game_mode.id() as i32);
            }
            if self.actions.has_update_listed() {
                buf.put_u8(if entry.listed { 1 } else { 0 });
            }
            if self.actions.has_update_latency() {
                write_varint(buf, entry.latency);
            }
            if self.actions.has_update_display_name() {
                if let Some(name) = &entry.display_name {
                    buf.put_u8(1);
                    write_string(buf, name);
                } else {
                    buf.put_u8(0);
                }
            }
            if self.actions.has_update_list_order() {
                write_varint(buf, entry.list_order);
            }
            if self.actions.has_update_hat() {
                buf.put_u8(if entry.show_hat { 1 } else { 0 });
            }
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "PlayerInfoUpdate packet too short for actions".to_string(),
            ));
        }
        let actions = PlayerListEntryAction::new(buf.get_u8());

        let entry_count = read_varint(buf)?;
        let mut entries = Vec::with_capacity(entry_count as usize);

        for _ in 0..entry_count {
            if buf.remaining() < 16 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "PlayerInfoUpdate packet too short for UUID".to_string(),
                ));
            }
            let profile_id = uuid::Uuid::from_u128(buf.get_u128());
            let mut entry = PlayerListEntry::new(profile_id);

            if actions.has_add_player() {
                let name = read_string(buf)?;
                entry.name = Some(name);

                let prop_count = read_varint(buf)?;
                for _ in 0..prop_count {
                    let prop_name = read_string(buf)?;
                    let prop_value = read_string(buf)?;
                    if buf.remaining() < 1 {
                        return Err(crate::error::JavaProtocolError::Decoding(
                            "PlayerInfoUpdate packet too short for property signature flag"
                                .to_string(),
                        ));
                    }
                    let has_signature = buf.get_u8() != 0;
                    let signature = if has_signature {
                        Some(read_string(buf)?)
                    } else {
                        None
                    };
                    entry.properties.push(GameProfileProperty {
                        name: prop_name,
                        value: prop_value,
                        signature,
                    });
                }
            }

            if actions.has_initialize_chat() {
                // Chat session info - bytes are consumed but not parsed. Geyser doesn't
                // use signed chat authentication so only the bytes need to be skipped.
                if buf.remaining() < 1 {
                    return Err(crate::error::JavaProtocolError::Decoding(
                        "PlayerInfoUpdate packet too short for chat flag".to_string(),
                    ));
                }
                let has_chat_session = buf.get_u8() != 0;
                if has_chat_session {
                    // Skip session ID (UUID) + expiry (long) + key length + key + signature length + signature
                    if buf.remaining() < 24 {
                        return Err(crate::error::JavaProtocolError::Decoding(
                            "PlayerInfoUpdate packet too short for chat session".to_string(),
                        ));
                    }
                    buf.advance(16); // Skip session UUID
                    buf.advance(8); // Skip expiry
                    let key_len = read_varint(buf)? as usize;
                    if buf.remaining() < key_len {
                        return Err(crate::error::JavaProtocolError::Decoding(
                            "PlayerInfoUpdate packet too short for key".to_string(),
                        ));
                    }
                    buf.advance(key_len);
                    let sig_len = read_varint(buf)? as usize;
                    if buf.remaining() < sig_len {
                        return Err(crate::error::JavaProtocolError::Decoding(
                            "PlayerInfoUpdate packet too short for signature".to_string(),
                        ));
                    }
                    buf.advance(sig_len);
                }
            }

            if actions.has_update_game_mode() {
                let mode = read_varint(buf)?;
                entry.game_mode = GameMode::from_id(mode as i8).unwrap_or(GameMode::Survival);
            }

            if actions.has_update_listed() {
                if buf.remaining() < 1 {
                    return Err(crate::error::JavaProtocolError::Decoding(
                        "PlayerInfoUpdate packet too short for listed flag".to_string(),
                    ));
                }
                entry.listed = buf.get_u8() != 0;
            }

            if actions.has_update_latency() {
                entry.latency = read_varint(buf)?;
            }

            if actions.has_update_display_name() {
                if buf.remaining() < 1 {
                    return Err(crate::error::JavaProtocolError::Decoding(
                        "PlayerInfoUpdate packet too short for display name flag".to_string(),
                    ));
                }
                let has_display_name = buf.get_u8() != 0;
                if has_display_name {
                    entry.display_name = Some(read_string(buf)?);
                }
            }

            if actions.has_update_list_order() {
                entry.list_order = read_varint(buf)?;
            }

            if actions.has_update_hat() {
                if buf.remaining() < 1 {
                    return Err(crate::error::JavaProtocolError::Decoding(
                        "PlayerInfoUpdate packet too short for hat flag".to_string(),
                    ));
                }
                entry.show_hat = buf.get_u8() != 0;
            }

            entries.push(entry);
        }

        Ok(Self { actions, entries })
    }
}

/// Player info remove packet - removes players from the tab list
///
/// Reference: https://wiki.vg/Protocol#Player_Info_Remove
/// Game state packet ID: 67
#[derive(Debug, Clone)]
pub struct ClientboundPlayerInfoRemovePacket {
    /// UUIDs of players to remove
    pub profile_ids: Vec<uuid::Uuid>,
}

impl MinecraftPacket for ClientboundPlayerInfoRemovePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.profile_ids.len() as i32);
        for id in &self.profile_ids {
            buf.put_u128(id.as_u128());
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let count = read_varint(buf)?;
        let mut profile_ids = Vec::with_capacity(count as usize);
        for _ in 0..count {
            if buf.remaining() < 16 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "PlayerInfoRemove packet too short for UUID".to_string(),
                ));
            }
            profile_ids.push(uuid::Uuid::from_u128(buf.get_u128()));
        }
        Ok(Self { profile_ids })
    }
}

// ============================================================================
// Entity rotation packets
// ============================================================================

/// Rotate head packet - updates an entity's head rotation
///
/// Reference: https://wiki.vg/Protocol#Rotate_Head
/// Game state packet ID: 81
#[derive(Debug, Clone, Copy)]
pub struct ClientboundRotateHeadPacket {
    /// Entity ID (VarInt)
    pub entity_id: i32,
    /// Head yaw angle (steps of 1/256 of a full turn)
    pub head_yaw: i8,
}

impl MinecraftPacket for ClientboundRotateHeadPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        buf.put_i8(self.head_yaw);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "RotateHead packet too short for head_yaw".to_string(),
            ));
        }
        let head_yaw = buf.get_i8();
        Ok(Self { entity_id, head_yaw })
    }
}

// ============================================================================
// Chat packets
// ============================================================================

/// Disguised chat packet - system message that appears like player chat
///
/// Reference: https://wiki.vg/Protocol#Disguised_Chat_Message
/// Game state packet ID: 33
#[derive(Debug, Clone)]
pub struct ClientboundDisguisedChatPacket {
    /// Chat message (JSON text component)
    pub message: String,
    /// Chat type ID
    pub chat_type: i32,
    /// Name of the sender (JSON text component)
    pub sender_name: String,
    /// Target name for the message (optional, JSON text component)
    pub target_name: Option<String>,
}

impl MinecraftPacket for ClientboundDisguisedChatPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.message);
        write_varint(buf, self.chat_type);
        write_string(buf, &self.sender_name);
        if let Some(ref target) = self.target_name {
            buf.put_u8(1);
            write_string(buf, target);
        } else {
            buf.put_u8(0);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let message = read_string(buf)?;
        let chat_type = read_varint(buf)?;
        let sender_name = read_string(buf)?;
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "DisguisedChat packet too short for target_name flag".to_string(),
            ));
        }
        let has_target = buf.get_u8() != 0;
        let target_name = if has_target {
            Some(read_string(buf)?)
        } else {
            None
        };
        Ok(Self {
            message,
            chat_type,
            sender_name,
            target_name,
        })
    }
}

// ============================================================================
// Entity event packets
// ============================================================================

/// Entity event packet - triggers various entity events/animations
///
/// Reference: https://wiki.vg/Protocol#Entity_Event
/// Game state packet ID: 34
#[derive(Debug, Clone, Copy)]
pub struct ClientboundEntityEventPacket {
    /// Entity ID
    pub entity_id: i32,
    /// Event ID (see wiki for full list)
    pub event_id: i8,
}

impl MinecraftPacket for ClientboundEntityEventPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i32(self.entity_id);
        buf.put_i8(self.event_id);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 5 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "EntityEvent packet too short".to_string(),
            ));
        }
        let entity_id = buf.get_i32();
        let event_id = buf.get_i8();
        Ok(Self { entity_id, event_id })
    }
}

/// Hurt animation packet - plays damage animation for an entity
///
/// Reference: https://wiki.vg/Protocol#Hurt_Animation
/// Game state packet ID: 41
#[derive(Debug, Clone, Copy)]
pub struct ClientboundHurtAnimationPacket {
    /// Entity ID
    pub entity_id: i32,
    /// Yaw angle the damage came from
    pub yaw: f32,
}

impl MinecraftPacket for ClientboundHurtAnimationPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        buf.put_f32(self.yaw);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        if buf.remaining() < 4 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "HurtAnimation packet too short for yaw".to_string(),
            ));
        }
        let yaw = buf.get_f32();
        Ok(Self { entity_id, yaw })
    }
}

// ============================================================================
// Animation packets
// ============================================================================

/// Animation type enum
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Animation {
    SwingArm,
    LeaveBed,
    SwingOffhand,
    CriticalHit,
    EnchantmentCriticalHit,
}

impl Animation {
    /// Create from animation ID
    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::SwingArm),
            2 => Some(Self::LeaveBed),
            3 => Some(Self::SwingOffhand),
            4 => Some(Self::CriticalHit),
            5 => Some(Self::EnchantmentCriticalHit),
            _ => None,
        }
    }

    /// Get animation ID
    pub fn id(&self) -> u8 {
        match self {
            Self::SwingArm => 0,
            Self::LeaveBed => 2,
            Self::SwingOffhand => 3,
            Self::CriticalHit => 4,
            Self::EnchantmentCriticalHit => 5,
        }
    }
}

/// Animate packet - entity animation events (arm swings, leaving bed, etc.)
///
/// Reference: https://wiki.vg/Protocol#Animate
/// Game state packet ID: 2
#[derive(Debug, Clone)]
pub struct ClientboundAnimatePacket {
    /// Entity ID
    pub entity_id: i32,
    /// Animation type (None if unknown ID)
    pub animation: Option<Animation>,
}

impl MinecraftPacket for ClientboundAnimatePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        match &self.animation {
            Some(anim) => buf.put_u8(anim.id()),
            None => buf.put_u8(0xFF),
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Animate packet too short for animation".to_string(),
            ));
        }
        let anim_id = buf.get_u8();
        let animation = Animation::from_id(anim_id);
        Ok(Self { entity_id, animation })
    }
}

/// Damage event packet - entity took damage
///
/// Reference: https://wiki.vg/Protocol#Damage_Event
/// Game state packet ID: 35 (after EntityPositionSync)
#[derive(Debug, Clone)]
pub struct ClientboundDamageEventPacket {
    /// Entity ID that was damaged
    pub entity_id: i32,
    /// Damage type ID (from damage type registry)
    pub source_type_id: i32,
    /// Entity ID of the cause (attacker), -1 if none
    pub source_cause_id: i32,
    /// Entity ID of direct source (projectile), -1 if none
    pub source_direct_id: i32,
    /// Source position (optional, for environmental damage)
    pub source_position: Option<(f64, f64, f64)>,
}

impl MinecraftPacket for ClientboundDamageEventPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        write_varint(buf, self.source_type_id);
        write_varint(buf, self.source_cause_id + 1);
        write_varint(buf, self.source_direct_id + 1);
        if let Some((x, y, z)) = self.source_position {
            buf.put_u8(1);
            buf.put_f64(x);
            buf.put_f64(y);
            buf.put_f64(z);
        } else {
            buf.put_u8(0);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        let source_type_id = read_varint(buf)?;
        let source_cause_id = read_varint(buf)? - 1;
        let source_direct_id = read_varint(buf)? - 1;
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "DamageEvent packet too short for position flag".to_string(),
            ));
        }
        let has_position = buf.get_u8() != 0;
        let source_position = if has_position {
            if buf.remaining() < 24 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "DamageEvent packet too short for position".to_string(),
                ));
            }
            Some((buf.get_f64(), buf.get_f64(), buf.get_f64()))
        } else {
            None
        };
        Ok(Self {
            entity_id,
            source_type_id,
            source_cause_id,
            source_direct_id,
            source_position,
        })
    }
}

/// Set health packet - updates player health, food, and saturation
///
/// Reference: https://wiki.vg/Protocol#Set_Health
/// Game state packet ID: 102
#[derive(Debug, Clone, Copy)]
pub struct ClientboundSetHealthPacket {
    /// Player health (0.0 = dead, 20.0 = full)
    pub health: f32,
    /// Food level (0-20)
    pub food: i32,
    /// Food saturation (additional food buffer)
    pub saturation: f32,
}

impl MinecraftPacket for ClientboundSetHealthPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_f32(self.health);
        write_varint(buf, self.food);
        buf.put_f32(self.saturation);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 4 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SetHealth packet too short for health".to_string(),
            ));
        }
        let health = buf.get_f32();
        let food = read_varint(buf)?;
        if buf.remaining() < 4 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SetHealth packet too short for saturation".to_string(),
            ));
        }
        let saturation = buf.get_f32();
        Ok(Self {
            health,
            food,
            saturation,
        })
    }
}

/// Set experience packet - updates player experience bar
///
/// Reference: https://wiki.vg/Protocol#Set_Experience
/// Game state packet ID: 101
#[derive(Debug, Clone, Copy)]
pub struct ClientboundSetExperiencePacket {
    /// Experience bar progress (0.0-1.0)
    pub experience_bar: f32,
    /// Total experience level
    pub experience_level: i32,
    /// Total experience points
    pub total_experience: i32,
}

impl MinecraftPacket for ClientboundSetExperiencePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_f32(self.experience_bar);
        write_varint(buf, self.experience_level);
        write_varint(buf, self.total_experience);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 4 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SetExperience packet too short for experience_bar".to_string(),
            ));
        }
        let experience_bar = buf.get_f32();
        let experience_level = read_varint(buf)?;
        let total_experience = read_varint(buf)?;
        Ok(Self {
            experience_bar,
            experience_level,
            total_experience,
        })
    }
}

/// Set camera packet - locks the client's camera to (spectate) the given entity.
///
/// A `camera_entity_id` equal to the receiving player's own entity ID resets the camera back
/// to the player (matches Java's `/spectate` cancel: `JavaSetCameraTranslator` treats
/// `target == session.getPlayerEntity()` the same as `target == null`, i.e. as a request to
/// stop spectating).
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundSetCameraPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundSetCameraPacket.java
#[derive(Debug, Clone, Copy)]
pub struct ClientboundSetCameraPacket {
    /// Java entity ID of the entity the client's camera should follow.
    pub camera_entity_id: i32,
}

impl MinecraftPacket for ClientboundSetCameraPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.camera_entity_id);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let camera_entity_id = read_varint(buf)?;
        Ok(Self { camera_entity_id })
    }
}

/// Set held slot packet - changes the player's selected hotbar slot
///
/// Reference: https://wiki.vg/Protocol#Set_Held_Item_(clientbound)
/// Game state packet ID: 103
#[derive(Debug, Clone, Copy)]
pub struct ClientboundSetHeldSlotPacket {
    /// Hotbar slot (0-8)
    pub slot: i32,
}

impl MinecraftPacket for ClientboundSetHeldSlotPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.slot);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let slot = read_varint(buf)?;
        Ok(Self { slot })
    }
}

/// Update mob effect packet - adds or updates a potion effect on an entity
///
/// Reference: https://wiki.vg/Protocol#Update_Mob_Effect
/// Game state packet ID: 130
#[derive(Debug, Clone)]
pub struct ClientboundUpdateMobEffectPacket {
    /// Entity ID
    pub entity_id: i32,
    /// Effect type
    pub effect: crate::data::Effect,
    /// Effect amplifier (0 = level 1)
    pub amplifier: i32,
    /// Effect duration in ticks (-1 = infinite)
    pub duration: i32,
    /// Whether the effect is ambient (from beacon, conduit)
    pub ambient: bool,
    /// Whether to show particles
    pub show_particles: bool,
    /// Whether to show the effect icon
    pub show_icon: bool,
    /// Whether to blend the effect (1.21.2+)
    pub blend: bool,
}

impl MinecraftPacket for ClientboundUpdateMobEffectPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        write_varint(buf, self.effect.ordinal());
        write_varint(buf, self.amplifier);
        write_varint(buf, self.duration);
        let mut flags: u8 = 0;
        if self.ambient {
            flags |= 0x01;
        }
        if self.show_particles {
            flags |= 0x02;
        }
        if self.show_icon {
            flags |= 0x04;
        }
        if self.blend {
            flags |= 0x08;
        }
        buf.put_u8(flags);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        let effect_id = read_varint(buf)?;
        let effect = crate::data::Effect::from_id(effect_id).ok_or_else(|| {
            crate::error::JavaProtocolError::Decoding(format!("Unknown effect ID: {effect_id}"))
        })?;
        let amplifier = read_varint(buf)?;
        let duration = read_varint(buf)?;
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "UpdateMobEffect packet too short for flags".to_string(),
            ));
        }
        let flags = buf.get_u8();
        Ok(Self {
            entity_id,
            effect,
            amplifier,
            duration,
            ambient: (flags & 0x01) != 0,
            show_particles: (flags & 0x02) != 0,
            show_icon: (flags & 0x04) != 0,
            blend: (flags & 0x08) != 0,
        })
    }
}

// ============================================================================
// World Border packets
// ============================================================================

/// Initialize border packet - sets all border properties at once
///
/// Reference: https://wiki.vg/Protocol#Initialize_World_Border
/// Game state packet ID: 42
#[derive(Debug, Clone, Copy)]
pub struct ClientboundInitializeBorderPacket {
    /// New center X coordinate
    pub new_center_x: f64,
    /// New center Z coordinate
    pub new_center_z: f64,
    /// Old border size (diameter)
    pub old_size: f64,
    /// New border size (diameter)
    pub new_size: f64,
    /// Time in milliseconds to lerp from old to new size
    pub lerp_time: i64,
    /// Absolute max world border size
    pub new_absolute_max_size: i32,
    /// Warning distance in blocks
    pub warning_blocks: i32,
    /// Warning time in seconds
    pub warning_time: i32,
}

impl MinecraftPacket for ClientboundInitializeBorderPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_f64(self.new_center_x);
        buf.put_f64(self.new_center_z);
        buf.put_f64(self.old_size);
        buf.put_f64(self.new_size);
        write_varlong(buf, self.lerp_time);
        write_varint(buf, self.new_absolute_max_size);
        write_varint(buf, self.warning_blocks);
        write_varint(buf, self.warning_time);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 32 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "InitializeBorder packet too short".to_string(),
            ));
        }
        let new_center_x = buf.get_f64();
        let new_center_z = buf.get_f64();
        let old_size = buf.get_f64();
        let new_size = buf.get_f64();
        let lerp_time = read_varlong(buf)?;
        let new_absolute_max_size = read_varint(buf)?;
        let warning_blocks = read_varint(buf)?;
        let warning_time = read_varint(buf)?;
        Ok(Self {
            new_center_x,
            new_center_z,
            old_size,
            new_size,
            lerp_time,
            new_absolute_max_size,
            warning_blocks,
            warning_time,
        })
    }
}

/// Set border center packet
///
/// Reference: https://wiki.vg/Protocol#Set_Border_Center
/// Game state packet ID: 86
#[derive(Debug, Clone, Copy)]
pub struct ClientboundSetBorderCenterPacket {
    /// New center X coordinate
    pub new_center_x: f64,
    /// New center Z coordinate
    pub new_center_z: f64,
}

impl MinecraftPacket for ClientboundSetBorderCenterPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_f64(self.new_center_x);
        buf.put_f64(self.new_center_z);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 16 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SetBorderCenter packet too short".to_string(),
            ));
        }
        Ok(Self {
            new_center_x: buf.get_f64(),
            new_center_z: buf.get_f64(),
        })
    }
}

/// Set border lerp size packet - animates border size change
///
/// Reference: https://wiki.vg/Protocol#Set_Border_Lerp_Size
/// Game state packet ID: 87
#[derive(Debug, Clone, Copy)]
pub struct ClientboundSetBorderLerpSizePacket {
    /// Old border size (diameter)
    pub old_size: f64,
    /// New border size (diameter)
    pub new_size: f64,
    /// Time in milliseconds to lerp from old to new size
    pub lerp_time: i64,
}

impl MinecraftPacket for ClientboundSetBorderLerpSizePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_f64(self.old_size);
        buf.put_f64(self.new_size);
        write_varlong(buf, self.lerp_time);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 16 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SetBorderLerpSize packet too short".to_string(),
            ));
        }
        let old_size = buf.get_f64();
        let new_size = buf.get_f64();
        let lerp_time = read_varlong(buf)?;
        Ok(Self {
            old_size,
            new_size,
            lerp_time,
        })
    }
}

/// Set border size packet - immediately sets border size
///
/// Reference: https://wiki.vg/Protocol#Set_Border_Size
/// Game state packet ID: 88
#[derive(Debug, Clone, Copy)]
pub struct ClientboundSetBorderSizePacket {
    /// Border size (diameter)
    pub size: f64,
}

impl MinecraftPacket for ClientboundSetBorderSizePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_f64(self.size);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 8 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SetBorderSize packet too short".to_string(),
            ));
        }
        Ok(Self {
            size: buf.get_f64(),
        })
    }
}

/// Set border warning delay packet
///
/// Reference: https://wiki.vg/Protocol#Set_Border_Warning_Delay
/// Game state packet ID: 89
#[derive(Debug, Clone, Copy)]
pub struct ClientboundSetBorderWarningDelayPacket {
    /// Warning delay in seconds
    pub warning_delay: i32,
}

impl MinecraftPacket for ClientboundSetBorderWarningDelayPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.warning_delay);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let warning_delay = read_varint(buf)?;
        Ok(Self { warning_delay })
    }
}

/// Set border warning distance packet
///
/// Reference: https://wiki.vg/Protocol#Set_Border_Warning_Distance
/// Game state packet ID: 90
#[derive(Debug, Clone, Copy)]
pub struct ClientboundSetBorderWarningDistancePacket {
    /// Warning distance in blocks
    pub warning_blocks: i32,
}

impl MinecraftPacket for ClientboundSetBorderWarningDistancePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.warning_blocks);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let warning_blocks = read_varint(buf)?;
        Ok(Self { warning_blocks })
    }
}

// ============================================================================
// Tag packets
// ============================================================================

/// Update tags packet - synchronizes server tags with client
///
/// Reference: https://wiki.vg/Protocol#Update_Tags
/// Game state packet ID: 139
#[derive(Debug, Clone)]
pub struct ClientboundUpdateTagsPacket {
    /// Tags grouped by registry (e.g., "minecraft:block", "minecraft:item")
    /// Each registry contains tags mapping tag name to array of network IDs
    pub tags: std::collections::HashMap<crate::data::ResourceKey, std::collections::HashMap<crate::data::ResourceKey, Vec<i32>>>,
}

impl MinecraftPacket for ClientboundUpdateTagsPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.tags.len() as i32);
        for (registry_key, registry_tags) in &self.tags {
            registry_key.write(buf);
            write_varint(buf, registry_tags.len() as i32);
            for (tag_name, entries) in registry_tags {
                tag_name.write(buf);
                write_varint(buf, entries.len() as i32);
                for id in entries {
                    write_varint(buf, *id);
                }
            }
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let registry_count = read_varint(buf)?;
        let mut tags = std::collections::HashMap::with_capacity(registry_count as usize);

        for _ in 0..registry_count {
            let registry_key = crate::data::ResourceKey::read(buf)?;
            let tag_count = read_varint(buf)?;
            let mut registry_tags = std::collections::HashMap::with_capacity(tag_count as usize);

            for _ in 0..tag_count {
                let tag_name = crate::data::ResourceKey::read(buf)?;
                let entry_count = read_varint(buf)?;
                let mut entries = Vec::with_capacity(entry_count as usize);

                for _ in 0..entry_count {
                    entries.push(read_varint(buf)?);
                }

                registry_tags.insert(tag_name, entries);
            }

            tags.insert(registry_key, registry_tags);
        }

        Ok(Self { tags })
    }
}

// ============================================================================
// Sound Packets
// ============================================================================

/// Sound entity packet - plays a sound at an entity's position
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundSoundEntityPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundSoundEntityPacket.java
///
/// Game state packet ID: 114
#[derive(Debug, Clone)]
pub struct ClientboundSoundEntityPacket {
    /// The sound to play
    pub sound: crate::data::Sound,
    /// Sound category for volume control
    pub category: crate::data::SoundCategory,
    /// The entity ID
    pub entity_id: i32,
    /// Volume (1.0 = 100%)
    pub volume: f32,
    /// Pitch (1.0 = normal)
    pub pitch: f32,
    /// Random seed for sound variation
    pub seed: i64,
}

impl MinecraftPacket for ClientboundSoundEntityPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.sound.write(buf);
        self.category.write(buf);
        write_varint(buf, self.entity_id);
        buf.put_f32(self.volume);
        buf.put_f32(self.pitch);
        buf.put_i64(self.seed);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let sound = crate::data::Sound::read(buf)?;
        let category = crate::data::SoundCategory::read(buf)?;
        let entity_id = read_varint(buf)?;
        let volume = buf.get_f32();
        let pitch = buf.get_f32();
        let seed = buf.get_i64();

        Ok(Self {
            sound,
            category,
            entity_id,
            volume,
            pitch,
            seed,
        })
    }
}

/// Sound packet - plays a sound at a position
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundSoundPacket.java
/// Reference: https://wiki.vg/Protocol#Sound_Effect
/// Game state packet ID: 115
#[derive(Debug, Clone)]
pub struct ClientboundSoundPacket {
    /// The sound to play
    pub sound: crate::data::Sound,
    /// Sound category for volume control
    pub category: crate::data::SoundCategory,
    /// X position (fixed-point, actual = x/8)
    pub x: f64,
    /// Y position (fixed-point, actual = y/8)
    pub y: f64,
    /// Z position (fixed-point, actual = z/8)
    pub z: f64,
    /// Volume (1.0 = 100%)
    pub volume: f32,
    /// Pitch (1.0 = normal)
    pub pitch: f32,
    /// Random seed for sound variation
    pub seed: i64,
}

impl MinecraftPacket for ClientboundSoundPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.sound.write(buf);
        self.category.write(buf);
        buf.put_i32((self.x * 8.0) as i32);
        buf.put_i32((self.y * 8.0) as i32);
        buf.put_i32((self.z * 8.0) as i32);
        buf.put_f32(self.volume);
        buf.put_f32(self.pitch);
        buf.put_i64(self.seed);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let sound = crate::data::Sound::read(buf)?;
        let category = crate::data::SoundCategory::read(buf)?;

        if buf.remaining() < 20 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Sound packet too short".to_string(),
            ));
        }

        let x = buf.get_i32() as f64 / 8.0;
        let y = buf.get_i32() as f64 / 8.0;
        let z = buf.get_i32() as f64 / 8.0;
        let volume = buf.get_f32();
        let pitch = buf.get_f32();
        let seed = buf.get_i64();

        Ok(Self {
            sound,
            category,
            x,
            y,
            z,
            volume,
            pitch,
            seed,
        })
    }
}

/// Stop sound packet - stops playing a sound
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundStopSoundPacket.java
/// Reference: https://wiki.vg/Protocol#Stop_Sound
/// Game state packet ID: 117
#[derive(Debug, Clone)]
pub struct ClientboundStopSoundPacket {
    /// Sound category to stop (None = all categories)
    pub category: Option<crate::data::SoundCategory>,
    /// Sound identifier to stop (None = all sounds in category)
    pub sound: Option<crate::data::ResourceKey>,
}

impl ClientboundStopSoundPacket {
    const FLAG_CATEGORY: u8 = 0x01;
    const FLAG_SOUND: u8 = 0x02;
}

impl MinecraftPacket for ClientboundStopSoundPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        let mut flags: u8 = 0;
        if self.category.is_some() {
            flags |= Self::FLAG_CATEGORY;
        }
        if self.sound.is_some() {
            flags |= Self::FLAG_SOUND;
        }
        buf.put_u8(flags);

        if let Some(cat) = self.category {
            buf.put_u8(cat as u8);
        }
        if let Some(ref sound) = self.sound {
            sound.write(buf);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "StopSound packet too short".to_string(),
            ));
        }

        let flags = buf.get_u8();

        let category = if flags & Self::FLAG_CATEGORY != 0 {
            if buf.remaining() < 1 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "StopSound packet missing category".to_string(),
                ));
            }
            crate::data::SoundCategory::from_id(buf.get_u8() as i32)
        } else {
            None
        };

        let sound = if flags & Self::FLAG_SOUND != 0 {
            Some(crate::data::ResourceKey::read(buf)?)
        } else {
            None
        };

        Ok(Self { category, sound })
    }
}

// ============================================================================
// Player Look At packet
// ============================================================================

/// Player look at packet - makes player look at a position
///
/// Reference: https://wiki.vg/Protocol#Player_Look_At
/// Game state packet ID: 69 (0x45)
#[derive(Debug, Clone)]
pub struct ClientboundPlayerLookAtPacket {
    /// Origin point to look from (FEET or EYES)
    pub origin: RotationOrigin,
    /// Target position X
    pub x: f64,
    /// Target position Y
    pub y: f64,
    /// Target position Z
    pub z: f64,
    /// Target entity ID (if looking at an entity)
    pub target_entity_id: Option<i32>,
    /// Target entity origin (if looking at an entity)
    pub target_entity_origin: Option<RotationOrigin>,
}

/// Origin point for rotation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationOrigin {
    Feet = 0,
    Eyes = 1,
}

impl RotationOrigin {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Self::Feet,
            _ => Self::Eyes,
        }
    }
}

impl MinecraftPacket for ClientboundPlayerLookAtPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.origin as i32);
        buf.put_f64(self.x);
        buf.put_f64(self.y);
        buf.put_f64(self.z);

        if let (Some(entity_id), Some(entity_origin)) = (self.target_entity_id, self.target_entity_origin) {
            buf.put_u8(1);
            write_varint(buf, entity_id);
            write_varint(buf, entity_origin as i32);
        } else {
            buf.put_u8(0);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let origin = RotationOrigin::from_id(read_varint(buf)?);
        if buf.remaining() < 24 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "PlayerLookAt packet too short".to_string(),
            ));
        }
        let x = buf.get_f64();
        let y = buf.get_f64();
        let z = buf.get_f64();

        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "PlayerLookAt packet missing entity flag".to_string(),
            ));
        }

        let (target_entity_id, target_entity_origin) = if buf.get_u8() != 0 {
            let entity_id = read_varint(buf)?;
            let entity_origin = RotationOrigin::from_id(read_varint(buf)?);
            (Some(entity_id), Some(entity_origin))
        } else {
            (None, None)
        };

        Ok(Self {
            origin,
            x,
            y,
            z,
            target_entity_id,
            target_entity_origin,
        })
    }
}

// ============================================================================
// Set Entity Link packet
// ============================================================================

/// Set entity link packet - attaches/detaches leash
///
/// Reference: https://wiki.vg/Protocol#Set_Entity_Link
/// Game state packet ID: 98 (0x62)
#[derive(Debug, Clone, Copy)]
pub struct ClientboundSetEntityLinkPacket {
    /// Entity ID of the entity being attached
    pub entity_id: i32,
    /// Entity ID of the entity holding the leash (0 to detach)
    pub attached_to_id: i32,
}

impl MinecraftPacket for ClientboundSetEntityLinkPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i32(self.entity_id);
        buf.put_i32(self.attached_to_id);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 8 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SetEntityLink packet too short".to_string(),
            ));
        }
        Ok(Self {
            entity_id: buf.get_i32(),
            attached_to_id: buf.get_i32(),
        })
    }
}

// ============================================================================
// Teleport Entity packet
// ============================================================================

/// Teleport entity packet - teleports an entity
///
/// Reference: https://wiki.vg/Protocol#Teleport_Entity
/// Game state packet ID: 123 (0x7B)
#[derive(Debug, Clone)]
pub struct ClientboundTeleportEntityPacket {
    /// Entity ID
    pub id: i32,
    /// Target position X
    pub x: f64,
    /// Target position Y
    pub y: f64,
    /// Target position Z
    pub z: f64,
    /// Delta movement X
    pub delta_x: f64,
    /// Delta movement Y
    pub delta_y: f64,
    /// Delta movement Z
    pub delta_z: f64,
    /// Y rotation (yaw)
    pub y_rot: f32,
    /// X rotation (pitch)
    pub x_rot: f32,
    /// Relative position flags
    pub relatives: i32,
    /// Whether on ground
    pub on_ground: bool,
}

impl MinecraftPacket for ClientboundTeleportEntityPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.id);
        buf.put_f64(self.x);
        buf.put_f64(self.y);
        buf.put_f64(self.z);
        buf.put_f64(self.delta_x);
        buf.put_f64(self.delta_y);
        buf.put_f64(self.delta_z);
        buf.put_f32(self.y_rot);
        buf.put_f32(self.x_rot);
        buf.put_i32(self.relatives);
        buf.put_u8(if self.on_ground { 1 } else { 0 });
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let id = read_varint(buf)?;
        if buf.remaining() < 57 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "TeleportEntity packet too short".to_string(),
            ));
        }
        let x = buf.get_f64();
        let y = buf.get_f64();
        let z = buf.get_f64();
        let delta_x = buf.get_f64();
        let delta_y = buf.get_f64();
        let delta_z = buf.get_f64();
        let y_rot = buf.get_f32();
        let x_rot = buf.get_f32();
        let relatives = buf.get_i32();
        let on_ground = buf.get_u8() != 0;

        Ok(Self {
            id,
            x,
            y,
            z,
            delta_x,
            delta_y,
            delta_z,
            y_rot,
            x_rot,
            relatives,
            on_ground,
        })
    }
}

// ============================================================================
// Level Chunk With Light packet
// ============================================================================

/// Level chunk with light packet - sends chunk data to the client
///
/// Reference: https://wiki.vg/Protocol#Chunk_Data_and_Update_Light
/// Game state packet ID: 39 (0x27)
///
/// This packet contains:
/// - Chunk coordinates
/// - Heightmaps (NBT compound)
/// - Chunk data (contains chunk sections)
/// - Block entities in the chunk
/// - Light data for the chunk
#[derive(Debug, Clone)]
pub struct ClientboundLevelChunkWithLightPacket {
    /// Chunk X coordinate
    pub x: i32,
    /// Chunk Z coordinate
    pub z: i32,
    /// Raw chunk data (chunk sections encoded as bytes)
    pub chunk_data: Vec<u8>,
    /// Heightmaps (type -> long array)
    pub heightmaps: HashMap<HeightmapTypes, Vec<i64>>,
    /// Block entities in this chunk
    pub block_entities: Vec<BlockEntityInfo>,
    /// Light update data
    pub light_data: LightUpdateData,
}

impl ClientboundLevelChunkWithLightPacket {
    /// Get the chunk X coordinate
    pub fn chunk_x(&self) -> i32 {
        self.x
    }

    /// Get the chunk Z coordinate
    pub fn chunk_z(&self) -> i32 {
        self.z
    }

    /// Get the raw chunk data
    pub fn data(&self) -> &[u8] {
        &self.chunk_data
    }
}

impl MinecraftPacket for ClientboundLevelChunkWithLightPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i32(self.x);
        buf.put_i32(self.z);

        // Heightmaps as VarInt length + (VarInt type + VarInt length + longs)*n
        write_varint(buf, self.heightmaps.len() as i32);
        for (heightmap_type, longs) in &self.heightmaps {
            write_varint(buf, heightmap_type.id());
            write_varint(buf, longs.len() as i32);
            for &long in longs {
                buf.put_i64(long);
            }
        }

        // Chunk data
        write_varint(buf, self.chunk_data.len() as i32);
        buf.extend_from_slice(&self.chunk_data);

        // Block entities
        write_varint(buf, self.block_entities.len() as i32);
        for entity in &self.block_entities {
            buf.put_u8(((entity.x & 0xF) << 4) | (entity.z & 0xF));
            buf.put_i16(entity.y);
            write_varint(buf, entity.block_entity_type.map_or(-1, |t| t.id()));
            // NBT - simplified, would need full NBT serialization
            buf.put_u8(0); // Empty compound tag
        }

        // Light data
        Self::write_light_data(buf, &self.light_data);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 8 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "LevelChunkWithLight packet too short".to_string(),
            ));
        }

        let x = buf.get_i32();
        let z = buf.get_i32();

        tracing::info!("[CHUNK DESER] Chunk ({}, {}), buf_remaining={}", x, z, buf.remaining());

        // Heightmaps
        let heightmap_count = read_varint(buf)?;
        tracing::info!("[CHUNK DESER] heightmap_count={}", heightmap_count);
        let mut heightmaps = HashMap::new();
        for _ in 0..heightmap_count {
            let type_id = read_varint(buf)?;
            let long_count = read_varint(buf)?;
            let mut longs = Vec::with_capacity(long_count as usize);
            for _ in 0..long_count {
                if buf.remaining() < 8 {
                    return Err(crate::error::JavaProtocolError::Decoding(
                        "LevelChunkWithLight heightmap data too short".to_string(),
                    ));
                }
                longs.push(buf.get_i64());
            }
            if let Some(heightmap_type) = HeightmapTypes::from_id(type_id) {
                heightmaps.insert(heightmap_type, longs);
            }
        }

        // Chunk data
        let data_length = read_varint(buf)? as usize;
        tracing::info!("[CHUNK DESER] chunk data_length={}, buf_remaining={}", data_length, buf.remaining());
        if buf.remaining() < data_length {
            return Err(crate::error::JavaProtocolError::Decoding(
                "LevelChunkWithLight chunk data too short".to_string(),
            ));
        }
        let chunk_data = buf.copy_to_bytes(data_length).to_vec();
        tracing::info!("[CHUNK DESER] read {} bytes of chunk_data", chunk_data.len());

        // Block entities
        let entity_count = read_varint(buf)?;
        let mut block_entities = Vec::with_capacity(entity_count as usize);
        for _ in 0..entity_count {
            if buf.remaining() < 3 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "LevelChunkWithLight block entity too short".to_string(),
                ));
            }
            let xz = buf.get_u8();
            let block_entity_x = (xz >> 4) & 0xF;
            let block_entity_z = xz & 0xF;
            let block_entity_y = buf.get_i16();
            let type_id = read_varint(buf)?;
            let block_entity_type = BlockEntityType::from_id(type_id);

            // Read NBT compound tag - bytes consumed, returns None. Block entity NBT
            // is parsed by the translation layer which uses Bedrock NBT format.
            let nbt = Self::read_nbt_tag(buf)?;

            block_entities.push(BlockEntityInfo::new(
                block_entity_x,
                block_entity_y,
                block_entity_z,
                block_entity_type,
                nbt,
            ));
        }

        // Light data
        let light_data = Self::read_light_data(buf)?;

        Ok(Self {
            x,
            z,
            chunk_data,
            heightmaps,
            block_entities,
            light_data,
        })
    }
}

impl ClientboundLevelChunkWithLightPacket {
    /// Read NBT tag data from block entities in chunks
    ///
    /// This method properly consumes NBT bytes from the buffer but returns None.
    /// Block entity NBT is handled by the translation layer which converts to
    /// Bedrock NBT format. Java NBT bytes are read and consumed here to maintain
    /// correct buffer position; the translation layer re-parses raw chunk data.
    fn read_nbt_tag(buf: &mut Bytes) -> Result<Option<NbtValue>> {
        if buf.remaining() < 1 {
            return Ok(None);
        }

        // Check tag type - 0 means empty/end tag
        let tag_type = buf.get_u8();
        if tag_type == 0 {
            return Ok(None);
        }

        // Skip the NBT data properly
        // This ensures we consume the correct number of bytes
        Self::skip_nbt_payload(buf, tag_type)?;
        Ok(None)
    }

    /// Skip NBT payload based on tag type (Java Edition format)
    ///
    /// This properly consumes all bytes for the given NBT tag type.
    fn skip_nbt_payload(buf: &mut Bytes, tag_type: u8) -> Result<()> {
        match tag_type {
        0 => Ok(()), // TAG_End
        1 => { // TAG_Byte
            if !buf.has_remaining() {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "NBT: buffer too short for byte".to_string(),
                ));
            }
            buf.advance(1);
            Ok(())
        }
        2 => { // TAG_Short
            if buf.remaining() < 2 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "NBT: buffer too short for short".to_string(),
                ));
            }
            buf.advance(2);
            Ok(())
        }
        3 => { // TAG_Int
            if buf.remaining() < 4 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "NBT: buffer too short for int".to_string(),
                ));
            }
            buf.advance(4);
            Ok(())
        }
        4 => { // TAG_Long
            if buf.remaining() < 8 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "NBT: buffer too short for long".to_string(),
                ));
            }
            buf.advance(8);
            Ok(())
        }
        5 => { // TAG_Float
            if buf.remaining() < 4 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "NBT: buffer too short for float".to_string(),
                ));
            }
            buf.advance(4);
            Ok(())
        }
        6 => { // TAG_Double
            if buf.remaining() < 8 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "NBT: buffer too short for double".to_string(),
                ));
            }
            buf.advance(8);
            Ok(())
        }
        7 => { // TAG_Byte_Array
            if buf.remaining() < 4 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "NBT: buffer too short for byte array length".to_string(),
                ));
            }
            let length = buf.get_i32() as usize;
            if buf.remaining() < length {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "NBT: buffer too short for byte array data".to_string(),
                ));
            }
            buf.advance(length);
            Ok(())
        }
        8 => { // TAG_String
            if buf.remaining() < 2 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "NBT: buffer too short for string length".to_string(),
                ));
            }
            let length = buf.get_u16() as usize;
            if buf.remaining() < length {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "NBT: buffer too short for string data".to_string(),
                ));
            }
            buf.advance(length);
            Ok(())
        }
        9 => { // TAG_List
            if buf.remaining() < 5 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "NBT: buffer too short for list header".to_string(),
                ));
            }
            let element_type = buf.get_u8();
            let length = buf.get_i32() as usize;
            for _ in 0..length {
                Self::skip_nbt_payload(buf, element_type)?;
            }
            Ok(())
        }
        10 => { // TAG_Compound
            loop {
                if !buf.has_remaining() {
                    return Err(crate::error::JavaProtocolError::Decoding(
                        "NBT: buffer too short for compound tag type".to_string(),
                    ));
                }
                let child_type = buf.get_u8();
                if child_type == 0 {
                    break; // TAG_End
                }
                // Skip name
                if buf.remaining() < 2 {
                    return Err(crate::error::JavaProtocolError::Decoding(
                        "NBT: buffer too short for tag name length".to_string(),
                    ));
                }
                let name_length = buf.get_u16() as usize;
                if buf.remaining() < name_length {
                    return Err(crate::error::JavaProtocolError::Decoding(
                        "NBT: buffer too short for tag name".to_string(),
                    ));
                }
                buf.advance(name_length);
                // Skip value
                Self::skip_nbt_payload(buf, child_type)?;
            }
            Ok(())
        }
        11 => { // TAG_Int_Array
            if buf.remaining() < 4 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "NBT: buffer too short for int array length".to_string(),
                ));
            }
            let length = buf.get_i32() as usize;
            if buf.remaining() < length * 4 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "NBT: buffer too short for int array data".to_string(),
                ));
            }
            buf.advance(length * 4);
            Ok(())
        }
        12 => { // TAG_Long_Array
            if buf.remaining() < 4 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "NBT: buffer too short for long array length".to_string(),
                ));
            }
            let length = buf.get_i32() as usize;
            if buf.remaining() < length * 8 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "NBT: buffer too short for long array data".to_string(),
                ));
            }
            buf.advance(length * 8);
            Ok(())
        }
        _ => Err(crate::error::JavaProtocolError::Decoding(
            format!("NBT: unknown tag type: {tag_type}"),
        )),
        }
    }

    fn read_light_data(buf: &mut Bytes) -> Result<LightUpdateData> {
        // Sky light mask (BitSet)
        let sky_light_mask = Self::read_bitset(buf)?;

        // Block light mask (BitSet)
        let block_light_mask = Self::read_bitset(buf)?;

        // Empty sky light mask (BitSet)
        let empty_sky_light_mask = Self::read_bitset(buf)?;

        // Empty block light mask (BitSet)
        let empty_block_light_mask = Self::read_bitset(buf)?;

        // Sky light arrays
        let sky_light_count = read_varint(buf)?;
        let mut sky_light = Vec::with_capacity(sky_light_count as usize);
        for _ in 0..sky_light_count {
            let length = read_varint(buf)? as usize;
            if buf.remaining() < length {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "LevelChunkWithLight sky light data too short".to_string(),
                ));
            }
            let data = buf.copy_to_bytes(length).to_vec();
            sky_light.push(data);
        }

        // Block light arrays
        let block_light_count = read_varint(buf)?;
        let mut block_light = Vec::with_capacity(block_light_count as usize);
        for _ in 0..block_light_count {
            let length = read_varint(buf)? as usize;
            if buf.remaining() < length {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "LevelChunkWithLight block light data too short".to_string(),
                ));
            }
            let data = buf.copy_to_bytes(length).to_vec();
            block_light.push(data);
        }

        Ok(LightUpdateData::new(
            sky_light_mask,
            block_light_mask,
            empty_sky_light_mask,
            empty_block_light_mask,
            sky_light,
            block_light,
        ))
    }

    fn read_bitset(buf: &mut Bytes) -> Result<HashSet<i64>> {
        let count = read_varint(buf)?;
        let mut set = HashSet::new();
        for i in 0..count {
            if buf.remaining() < 8 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "BitSet data too short".to_string(),
                ));
            }
            let long = buf.get_i64();
            // Each bit in the long represents a section
            for bit in 0..64 {
                if (long & (1i64 << bit)) != 0 {
                    set.insert((i as i64) * 64 + bit as i64);
                }
            }
        }
        Ok(set)
    }

    fn write_light_data(buf: &mut BytesMut, data: &LightUpdateData) {
        // Write BitSets and arrays
        Self::write_bitset(buf, &data.sky_light_mask);
        Self::write_bitset(buf, &data.block_light_mask);
        Self::write_bitset(buf, &data.empty_sky_light_mask);
        Self::write_bitset(buf, &data.empty_block_light_mask);

        write_varint(buf, data.sky_light.len() as i32);
        for array in &data.sky_light {
            write_varint(buf, array.len() as i32);
            buf.extend_from_slice(array);
        }

        write_varint(buf, data.block_light.len() as i32);
        for array in &data.block_light {
            write_varint(buf, array.len() as i32);
            buf.extend_from_slice(array);
        }
    }

    fn write_bitset(buf: &mut BytesMut, set: &HashSet<i64>) {
        if set.is_empty() {
            write_varint(buf, 0);
            return;
        }

        let max_idx = set.iter().max().copied().unwrap_or(0);
        let word_count = ((max_idx / 64) + 1) as usize;
        write_varint(buf, word_count as i32);

        for word_idx in 0..word_count {
            let mut word = 0i64;
            for bit in 0..64 {
                let section = (word_idx as i64) * 64 + bit;
                if set.contains(&section) {
                    word |= 1i64 << bit;
                }
            }
            buf.put_i64(word);
        }
    }
}

// ============================================================================
// Commands packet - Brigadier command tree
// ============================================================================

use crate::data::command::{
    CommandNode, CommandParser, CommandProperties, CommandType, StringParserType, SuggestionType,
};

// ============================================================================
// Block Update Packets
// ============================================================================

/// Block change entry (position + block state)
#[derive(Debug, Clone)]
pub struct BlockChangeEntry {
    pub position: BlockPos,
    pub block: i32,
}

/// Block update packet - single block change
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundBlockUpdatePacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundBlockUpdatePacket.java
///
/// Game state packet ID: 9 (0x09)
#[derive(Debug, Clone)]
pub struct ClientboundBlockUpdatePacket {
    pub entry: BlockChangeEntry,
}

impl MinecraftPacket for ClientboundBlockUpdatePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i64(self.entry.position.to_packed());
        write_varint(buf, self.entry.block);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 8 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "BlockUpdate packet too short".to_string(),
            ));
        }
        let position = BlockPos::from_packed(buf.get_i64());
        let block = read_varint(buf)?;

        Ok(Self {
            entry: BlockChangeEntry { position, block },
        })
    }
}

// ============================================================================
// Block Destruction Packets
// ============================================================================

/// Block break stage (0-9, or reset for values outside range)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockBreakStage {
    /// Stage 0-9 of block breaking (10 stages total)
    Stage1,
    Stage2,
    Stage3,
    Stage4,
    Stage5,
    Stage6,
    Stage7,
    Stage8,
    Stage9,
    Stage10,
    /// Reset the block break animation (value 10 or -1)
    Reset,
}

impl BlockBreakStage {
    pub fn from_id(id: u8) -> Self {
        match id {
            0 => Self::Stage1,
            1 => Self::Stage2,
            2 => Self::Stage3,
            3 => Self::Stage4,
            4 => Self::Stage5,
            5 => Self::Stage6,
            6 => Self::Stage7,
            7 => Self::Stage8,
            8 => Self::Stage9,
            9 => Self::Stage10,
            _ => Self::Reset,
        }
    }

    pub fn ordinal(&self) -> i32 {
        match self {
            Self::Stage1 => 0,
            Self::Stage2 => 1,
            Self::Stage3 => 2,
            Self::Stage4 => 3,
            Self::Stage5 => 4,
            Self::Stage6 => 5,
            Self::Stage7 => 6,
            Self::Stage8 => 7,
            Self::Stage9 => 8,
            Self::Stage10 => 9,
            Self::Reset => -1,
        }
    }
}

/// Block destruction packet - sent when a player is breaking a block
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundBlockDestructionPacket.java
///
/// Game state packet ID: 5 (0x05)
#[derive(Debug, Clone)]
pub struct ClientboundBlockDestructionPacket {
    /// Entity ID of the player breaking the block
    pub entity_id: i32,
    /// Block position
    pub position: BlockPos,
    /// Break stage (0-9 for progress, 10 or higher for reset)
    pub stage: BlockBreakStage,
}

impl MinecraftPacket for ClientboundBlockDestructionPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        buf.put_i64(self.position.to_packed());
        let stage_byte = match self.stage {
            BlockBreakStage::Reset => 10u8,
            _ => self.stage.ordinal() as u8,
        };
        buf.put_u8(stage_byte);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        if buf.remaining() < 8 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "BlockDestruction packet too short for position".to_string(),
            ));
        }
        let position = BlockPos::from_packed(buf.get_i64());
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "BlockDestruction packet too short for stage".to_string(),
            ));
        }
        let stage = BlockBreakStage::from_id(buf.get_u8());
        Ok(Self {
            entity_id,
            position,
            stage,
        })
    }
}

/// Section blocks update packet - multiple block changes in one chunk section
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundSectionBlocksUpdatePacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundSectionBlocksUpdatePacket.java
///
/// Game state packet ID: 82 (0x52)
#[derive(Debug, Clone)]
pub struct ClientboundSectionBlocksUpdatePacket {
    /// Chunk section X (chunk X << 22 | chunk Z << 2 | section Y)
    pub section_x: i32,
    pub section_y: i32,
    pub section_z: i32,
    /// Block changes (local position + block state)
    pub entries: Vec<BlockChangeEntry>,
}

impl MinecraftPacket for ClientboundSectionBlocksUpdatePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        // Write section position as packed long
        let packed = ((self.section_x as i64) & 0x3FFFFF) << 42
            | ((self.section_z as i64) & 0x3FFFFF) << 20
            | ((self.section_y as i64) & 0xFFFFF);
        buf.put_i64(packed);

        // Write entries
        write_varint(buf, self.entries.len() as i32);
        for entry in &self.entries {
            // Pack local position (4 bits each for X/Y/Z) with block state
            let local_x = (entry.position.x & 0xF) as i64;
            let local_y = (entry.position.y & 0xF) as i64;
            let local_z = (entry.position.z & 0xF) as i64;
            let packed_entry = (entry.block as i64) << 12 | (local_x << 8) | (local_z << 4) | local_y;
            write_varlong(buf, packed_entry);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        // Read section position
        if buf.remaining() < 8 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SectionBlocksUpdate requires section position".to_string(),
            ));
        }
        let packed = buf.get_i64();
        let section_x = ((packed >> 42) as i32) << 10 >> 10; // Sign extend 22 bits
        let section_z = ((packed >> 20) as i32) << 10 >> 10; // Sign extend 22 bits
        let section_y = ((packed & 0xFFFFF) as i32) << 12 >> 12; // Sign extend 20 bits

        // Read entries
        let count = read_varint(buf)?;
        let mut entries = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let packed_entry = read_varlong(buf)?;
            let block = (packed_entry >> 12) as i32;
            let local_x = ((packed_entry >> 8) & 0xF) as i32;
            let local_z = ((packed_entry >> 4) & 0xF) as i32;
            let local_y = (packed_entry & 0xF) as i32;

            // Convert to absolute position
            let position = BlockPos {
                x: (section_x << 4) + local_x,
                y: (section_y << 4) + local_y,
                z: (section_z << 4) + local_z,
            };
            entries.push(BlockChangeEntry { position, block });
        }

        Ok(Self {
            section_x,
            section_y,
            section_z,
            entries,
        })
    }
}

// ============================================================================
// Commands Packet
// ============================================================================

/// Commands packet - sends the command tree to the client
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundCommandsPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundCommandsPacket.java
///
/// Game state packet ID: 16 (0x10)
#[derive(Debug, Clone)]
pub struct ClientboundCommandsPacket {
    /// All command nodes in the tree
    pub nodes: Vec<CommandNode>,
    /// Index of the first (root) node
    pub first_node_index: i32,
}

// Flag constants for command nodes
const FLAG_TYPE_MASK: u8 = 0x03;
const FLAG_EXECUTABLE: u8 = 0x04;
const FLAG_REDIRECT: u8 = 0x08;
const FLAG_SUGGESTION_TYPE: u8 = 0x10;
const FLAG_RESTRICTED: u8 = 0x20;

const NUMBER_FLAG_MIN_DEFINED: u8 = 0x01;
const NUMBER_FLAG_MAX_DEFINED: u8 = 0x02;

const ENTITY_FLAG_SINGLE_TARGET: u8 = 0x01;
const ENTITY_FLAG_PLAYERS_ONLY: u8 = 0x02;

impl MinecraftPacket for ClientboundCommandsPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.nodes.len() as i32);
        for node in &self.nodes {
            Self::write_node(buf, node);
        }
        write_varint(buf, self.first_node_index);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let node_count = read_varint(buf)? as usize;
        let mut nodes = Vec::with_capacity(node_count);

        for _ in 0..node_count {
            nodes.push(Self::read_node(buf)?);
        }

        let first_node_index = read_varint(buf)?;

        Ok(Self {
            nodes,
            first_node_index,
        })
    }
}

impl ClientboundCommandsPacket {
    fn write_node(buf: &mut BytesMut, node: &CommandNode) {
        let mut flags: u8 = (node.node_type as u8) & FLAG_TYPE_MASK;

        if node.executable {
            flags |= FLAG_EXECUTABLE;
        }
        if node.redirect_index.is_some() {
            flags |= FLAG_REDIRECT;
        }
        if node.suggestion_type.is_some() {
            flags |= FLAG_SUGGESTION_TYPE;
        }
        if node.allows_restricted {
            flags |= FLAG_RESTRICTED;
        }

        buf.put_u8(flags);

        // Write children
        write_varint(buf, node.child_indices.len() as i32);
        for &child_idx in &node.child_indices {
            write_varint(buf, child_idx);
        }

        // Write redirect index
        if let Some(redirect) = node.redirect_index {
            write_varint(buf, redirect);
        }

        // Write name for LITERAL and ARGUMENT
        if node.node_type == CommandType::Literal || node.node_type == CommandType::Argument {
            if let Some(ref name) = node.name {
                write_string(buf, name);
            } else {
                write_string(buf, "");
            }
        }

        // Write parser and properties for ARGUMENT
        if node.node_type == CommandType::Argument {
            if let Some(parser) = node.parser {
                write_varint(buf, parser.to_id());
                Self::write_properties(buf, parser, &node.properties);
            }

            if let Some(ref suggestion_type) = node.suggestion_type {
                write_string(buf, &suggestion_type.to_resource_location());
            }
        }
    }

    fn write_properties(buf: &mut BytesMut, parser: CommandParser, props: &CommandProperties) {
        match (parser, props) {
            (CommandParser::Double, CommandProperties::Double { min, max }) => {
                let mut flags: u8 = 0;
                if *min != -f64::MAX {
                    flags |= NUMBER_FLAG_MIN_DEFINED;
                }
                if *max != f64::MAX {
                    flags |= NUMBER_FLAG_MAX_DEFINED;
                }
                buf.put_u8(flags);
                if flags & NUMBER_FLAG_MIN_DEFINED != 0 {
                    buf.put_f64(*min);
                }
                if flags & NUMBER_FLAG_MAX_DEFINED != 0 {
                    buf.put_f64(*max);
                }
            }
            (CommandParser::Float, CommandProperties::Float { min, max }) => {
                let mut flags: u8 = 0;
                if *min != -f32::MAX {
                    flags |= NUMBER_FLAG_MIN_DEFINED;
                }
                if *max != f32::MAX {
                    flags |= NUMBER_FLAG_MAX_DEFINED;
                }
                buf.put_u8(flags);
                if flags & NUMBER_FLAG_MIN_DEFINED != 0 {
                    buf.put_f32(*min);
                }
                if flags & NUMBER_FLAG_MAX_DEFINED != 0 {
                    buf.put_f32(*max);
                }
            }
            (CommandParser::Integer, CommandProperties::Integer { min, max }) => {
                let mut flags: u8 = 0;
                if *min != i32::MIN {
                    flags |= NUMBER_FLAG_MIN_DEFINED;
                }
                if *max != i32::MAX {
                    flags |= NUMBER_FLAG_MAX_DEFINED;
                }
                buf.put_u8(flags);
                if flags & NUMBER_FLAG_MIN_DEFINED != 0 {
                    buf.put_i32(*min);
                }
                if flags & NUMBER_FLAG_MAX_DEFINED != 0 {
                    buf.put_i32(*max);
                }
            }
            (CommandParser::Long, CommandProperties::Long { min, max }) => {
                let mut flags: u8 = 0;
                if *min != i64::MIN {
                    flags |= NUMBER_FLAG_MIN_DEFINED;
                }
                if *max != i64::MAX {
                    flags |= NUMBER_FLAG_MAX_DEFINED;
                }
                buf.put_u8(flags);
                if flags & NUMBER_FLAG_MIN_DEFINED != 0 {
                    buf.put_i64(*min);
                }
                if flags & NUMBER_FLAG_MAX_DEFINED != 0 {
                    buf.put_i64(*max);
                }
            }
            (CommandParser::String, CommandProperties::String(string_type)) => {
                write_varint(buf, *string_type as i32);
            }
            (CommandParser::Entity, CommandProperties::Entity { single_target, players_only }) => {
                let mut flags: u8 = 0;
                if *single_target {
                    flags |= ENTITY_FLAG_SINGLE_TARGET;
                }
                if *players_only {
                    flags |= ENTITY_FLAG_PLAYERS_ONLY;
                }
                buf.put_u8(flags);
            }
            (CommandParser::ScoreHolder, CommandProperties::ScoreHolder { allow_multiple }) => {
                buf.put_u8(if *allow_multiple { 1 } else { 0 });
            }
            (CommandParser::Time, CommandProperties::Time { min }) => {
                buf.put_i32(*min);
            }
            (
                CommandParser::ResourceOrTag
                | CommandParser::ResourceOrTagKey
                | CommandParser::Resource
                | CommandParser::ResourceKey
                | CommandParser::ResourceSelector,
                CommandProperties::Resource { registry_key },
            ) => {
                write_string(buf, registry_key);
            }
            _ => {} // No properties to write
        }
    }

    fn read_node(buf: &mut Bytes) -> Result<CommandNode> {
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Command node too short".to_string(),
            ));
        }

        let flags = buf.get_u8();
        let node_type = CommandType::from_id(flags & FLAG_TYPE_MASK);
        let executable = (flags & FLAG_EXECUTABLE) != 0;
        let allows_restricted = (flags & FLAG_RESTRICTED) != 0;
        let has_redirect = (flags & FLAG_REDIRECT) != 0;
        let has_suggestion_type = (flags & FLAG_SUGGESTION_TYPE) != 0;

        // Read children
        let child_count = read_varint(buf)? as usize;
        let mut child_indices = Vec::with_capacity(child_count);
        for _ in 0..child_count {
            child_indices.push(read_varint(buf)?);
        }

        // Read redirect index
        let redirect_index = if has_redirect {
            Some(read_varint(buf)?)
        } else {
            None
        };

        // Read name for LITERAL and ARGUMENT
        let name = if node_type == CommandType::Literal || node_type == CommandType::Argument {
            Some(read_string(buf)?)
        } else {
            None
        };

        // Read parser and properties for ARGUMENT
        let (parser, properties, suggestion_type) = if node_type == CommandType::Argument {
            let parser_id = read_varint(buf)?;
            let parser = CommandParser::from_id(parser_id);

            let properties = if let Some(p) = parser {
                Self::read_properties(buf, p)?
            } else {
                CommandProperties::None
            };

            let suggestion_type = if has_suggestion_type {
                let location = read_string(buf)?;
                Some(SuggestionType::from_resource_location(&location))
            } else {
                None
            };

            (parser, properties, suggestion_type)
        } else {
            (None, CommandProperties::None, None)
        };

        Ok(CommandNode {
            node_type,
            executable,
            allows_restricted,
            child_indices,
            redirect_index,
            name,
            parser,
            properties,
            suggestion_type,
        })
    }

    fn read_properties(buf: &mut Bytes, parser: CommandParser) -> Result<CommandProperties> {
        match parser {
            CommandParser::Double => {
                let flags = buf.get_u8();
                let min = if flags & NUMBER_FLAG_MIN_DEFINED != 0 {
                    buf.get_f64()
                } else {
                    -f64::MAX
                };
                let max = if flags & NUMBER_FLAG_MAX_DEFINED != 0 {
                    buf.get_f64()
                } else {
                    f64::MAX
                };
                Ok(CommandProperties::Double { min, max })
            }
            CommandParser::Float => {
                let flags = buf.get_u8();
                let min = if flags & NUMBER_FLAG_MIN_DEFINED != 0 {
                    buf.get_f32()
                } else {
                    -f32::MAX
                };
                let max = if flags & NUMBER_FLAG_MAX_DEFINED != 0 {
                    buf.get_f32()
                } else {
                    f32::MAX
                };
                Ok(CommandProperties::Float { min, max })
            }
            CommandParser::Integer => {
                let flags = buf.get_u8();
                let min = if flags & NUMBER_FLAG_MIN_DEFINED != 0 {
                    buf.get_i32()
                } else {
                    i32::MIN
                };
                let max = if flags & NUMBER_FLAG_MAX_DEFINED != 0 {
                    buf.get_i32()
                } else {
                    i32::MAX
                };
                Ok(CommandProperties::Integer { min, max })
            }
            CommandParser::Long => {
                let flags = buf.get_u8();
                let min = if flags & NUMBER_FLAG_MIN_DEFINED != 0 {
                    buf.get_i64()
                } else {
                    i64::MIN
                };
                let max = if flags & NUMBER_FLAG_MAX_DEFINED != 0 {
                    buf.get_i64()
                } else {
                    i64::MAX
                };
                Ok(CommandProperties::Long { min, max })
            }
            CommandParser::String => {
                let string_type_id = read_varint(buf)?;
                let string_type = StringParserType::from_id(string_type_id);
                Ok(CommandProperties::String(string_type))
            }
            CommandParser::Entity => {
                let flags = buf.get_u8();
                Ok(CommandProperties::Entity {
                    single_target: (flags & ENTITY_FLAG_SINGLE_TARGET) != 0,
                    players_only: (flags & ENTITY_FLAG_PLAYERS_ONLY) != 0,
                })
            }
            CommandParser::ScoreHolder => {
                let allow_multiple = buf.get_u8() != 0;
                Ok(CommandProperties::ScoreHolder { allow_multiple })
            }
            CommandParser::Time => {
                let min = buf.get_i32();
                Ok(CommandProperties::Time { min })
            }
            CommandParser::ResourceOrTag
            | CommandParser::ResourceOrTagKey
            | CommandParser::Resource
            | CommandParser::ResourceKey
            | CommandParser::ResourceSelector => {
                let registry_key = read_string(buf)?;
                Ok(CommandProperties::Resource { registry_key })
            }
            _ => Ok(CommandProperties::None),
        }
    }
}

// ============================================================================
// Set Entity Data Packet
// ============================================================================

/// Types of entity metadata values
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/entity/metadata/MetadataTypes.java
/// The type IDs are registered in order, so ID corresponds to registration order.
#[derive(Debug, Clone)]
pub enum EntityMetadataValue {
    /// ID 0: Byte value (used for flags)
    Byte(i8),
    /// ID 1: VarInt value
    Int(i32),
    /// ID 2: VarLong value
    Long(i64),
    /// ID 3: Float value
    Float(f32),
    /// ID 4: String value
    String(String),
    /// ID 5: Component (text component as JSON string)
    Component(String),
    /// ID 6: Optional component
    OptionalComponent(Option<String>),
    /// ID 7: Item stack (raw NBT bytes)
    ItemStack(Vec<u8>),
    /// ID 8: Boolean
    Boolean(bool),
    /// ID 9: Rotations (3 floats)
    Rotations { x: f32, y: f32, z: f32 },
    /// ID 10: Block position
    BlockPos { x: i32, y: i32, z: i32 },
    /// ID 11: Optional block position
    OptionalBlockPos(Option<(i32, i32, i32)>),
    /// ID 12: Direction (0-5)
    Direction(i32),
    /// ID 13: Optional UUID
    OptionalUuid(Option<uuid::Uuid>),
    /// ID 14: Block state (VarInt)
    BlockState(i32),
    /// ID 15: Optional block state (VarInt, 0 means none)
    OptionalBlockState(Option<i32>),
    /// ID 16: Particle (complex, stored as raw bytes)
    Particle(Vec<u8>),
    /// ID 17: Particles list (complex, stored as raw bytes)
    Particles(Vec<u8>),
    /// ID 18: Villager data
    VillagerData { villager_type: i32, profession: i32, level: i32 },
    /// ID 19: Optional unsigned int
    OptionalUnsignedInt(Option<i32>),
    /// ID 20: Pose
    Pose(i32),
    /// IDs 21-28: Various variant types (all VarInt)
    Variant(i32),
    /// ID 29: Optional global position
    OptionalGlobalPos(Option<(String, i32, i32, i32)>),
    /// ID 30: Painting variant (complex, stored as raw)
    PaintingVariant(Vec<u8>),
    /// ID 31-34: Various state types (VarInt enum)
    State(i32),
    /// ID 35: Vector3
    Vector3 { x: f32, y: f32, z: f32 },
    /// ID 36: Quaternion
    Quaternion { x: f32, y: f32, z: f32, w: f32 },
    /// Unknown type (stores type ID and raw remaining bytes for this entry)
    Unknown { type_id: i32 },
}

/// A single entity metadata entry
#[derive(Debug, Clone)]
pub struct EntityMetadataEntry {
    /// The metadata index (0-255)
    pub id: u8,
    /// The value
    pub value: EntityMetadataValue,
}

/// Set entity data packet - updates entity metadata
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/ClientboundSetEntityDataPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/ClientboundSetEntityDataPacket.java
///
/// Game state packet ID: 97 (0x61)
#[derive(Debug, Clone)]
pub struct ClientboundSetEntityDataPacket {
    /// The entity ID being updated
    pub entity_id: i32,
    /// The metadata entries
    pub metadata: Vec<EntityMetadataEntry>,
}

impl MinecraftPacket for ClientboundSetEntityDataPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        for entry in &self.metadata {
            buf.put_u8(entry.id);
            write_entity_metadata_value(buf, &entry.value);
        }
        buf.put_u8(0xFF); // Terminator
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        let mut metadata = Vec::new();

        loop {
            if buf.remaining() < 1 {
                break;
            }
            let id = buf.get_u8();
            if id == 0xFF {
                break; // End of metadata
            }

            let type_id = read_varint(buf)?;
            let value = read_entity_metadata_value(buf, type_id)?;
            metadata.push(EntityMetadataEntry { id, value });
        }

        Ok(Self { entity_id, metadata })
    }
}

/// Read an entity metadata value based on its type ID
fn read_entity_metadata_value(buf: &mut Bytes, type_id: i32) -> Result<EntityMetadataValue> {
    Ok(match type_id {
        0 => EntityMetadataValue::Byte(buf.get_i8()),
        1 => EntityMetadataValue::Int(read_varint(buf)?),
        2 => EntityMetadataValue::Long(read_varlong(buf)?),
        3 => EntityMetadataValue::Float(buf.get_f32()),
        4 => EntityMetadataValue::String(read_string(buf)?),
        5 => EntityMetadataValue::Component(read_string(buf)?),
        6 => {
            let present = buf.get_u8() != 0;
            if present {
                EntityMetadataValue::OptionalComponent(Some(read_string(buf)?))
            } else {
                EntityMetadataValue::OptionalComponent(None)
            }
        }
        7 => {
            // Item stack - read count, then item data if present
            let count = read_varint(buf)?;
            if count == 0 {
                EntityMetadataValue::ItemStack(vec![])
            } else {
                // Read item ID
                let _item_id = read_varint(buf)?;
                // Skip component data patch
                crate::data::skip_data_component_patch(buf)
                    .map_err(|e| crate::error::JavaProtocolError::Decoding(format!(
                        "Failed to skip entity metadata item components: {e}"
                    )))?;
                EntityMetadataValue::ItemStack(vec![])
            }
        }
        8 => EntityMetadataValue::Boolean(buf.get_u8() != 0),
        9 => EntityMetadataValue::Rotations {
            x: buf.get_f32(),
            y: buf.get_f32(),
            z: buf.get_f32(),
        },
        10 => {
            let packed = buf.get_i64();
            let x = (packed >> 38) as i32;
            let y = ((packed >> 26) & 0xFFF) as i32;
            let z = (packed << 38 >> 38) as i32;
            EntityMetadataValue::BlockPos { x, y, z }
        }
        11 => {
            let present = buf.get_u8() != 0;
            if present {
                let packed = buf.get_i64();
                let x = (packed >> 38) as i32;
                let y = ((packed >> 26) & 0xFFF) as i32;
                let z = (packed << 38 >> 38) as i32;
                EntityMetadataValue::OptionalBlockPos(Some((x, y, z)))
            } else {
                EntityMetadataValue::OptionalBlockPos(None)
            }
        }
        12 => EntityMetadataValue::Direction(read_varint(buf)?),
        13 => {
            let present = buf.get_u8() != 0;
            if present {
                let mut uuid_bytes = [0u8; 16];
                buf.copy_to_slice(&mut uuid_bytes);
                EntityMetadataValue::OptionalUuid(Some(uuid::Uuid::from_bytes(uuid_bytes)))
            } else {
                EntityMetadataValue::OptionalUuid(None)
            }
        }
        14 => EntityMetadataValue::BlockState(read_varint(buf)?),
        15 => {
            let state = read_varint(buf)?;
            if state == 0 {
                EntityMetadataValue::OptionalBlockState(None)
            } else {
                EntityMetadataValue::OptionalBlockState(Some(state))
            }
        }
        16 | 17 => {
            // Particle metadata type - variable-length particle data not parsed.
            // Bedrock particles use different format; translation handles conversion.
            EntityMetadataValue::Unknown { type_id }
        }
        18 => EntityMetadataValue::VillagerData {
            villager_type: read_varint(buf)?,
            profession: read_varint(buf)?,
            level: read_varint(buf)?,
        },
        19 => {
            let value = read_varint(buf)?;
            if value == 0 {
                EntityMetadataValue::OptionalUnsignedInt(None)
            } else {
                EntityMetadataValue::OptionalUnsignedInt(Some(value - 1))
            }
        }
        20 => EntityMetadataValue::Pose(read_varint(buf)?),
        21..=28 => EntityMetadataValue::Variant(read_varint(buf)?),
        29 => {
            let present = buf.get_u8() != 0;
            if present {
                let dimension = read_string(buf)?;
                let packed = buf.get_i64();
                let x = (packed >> 38) as i32;
                let y = ((packed >> 26) & 0xFFF) as i32;
                let z = (packed << 38 >> 38) as i32;
                EntityMetadataValue::OptionalGlobalPos(Some((dimension, x, y, z)))
            } else {
                EntityMetadataValue::OptionalGlobalPos(None)
            }
        }
        30 => {
            // Painting variant - Holder<PaintingVariant>
            // Holder format: VarInt registryId, if 0 then custom data follows
            let registry_id = read_varint(buf)?;
            if registry_id == 0 {
                // Custom painting variant: width, height, assetId, optional title, optional author
                let _width = read_varint(buf)?;
                let _height = read_varint(buf)?;
                let _asset_id = read_string(buf)?;
                // Optional title (component)
                if buf.get_u8() != 0 {
                    let _title = read_string(buf)?;
                }
                // Optional author (component)
                if buf.get_u8() != 0 {
                    let _author = read_string(buf)?;
                }
            }
            // Bytes consumed; painting variant data not needed for translation
            EntityMetadataValue::PaintingVariant(vec![])
        }
        31..=34 => EntityMetadataValue::State(read_varint(buf)?),
        35 => EntityMetadataValue::Vector3 {
            x: buf.get_f32(),
            y: buf.get_f32(),
            z: buf.get_f32(),
        },
        36 => EntityMetadataValue::Quaternion {
            x: buf.get_f32(),
            y: buf.get_f32(),
            z: buf.get_f32(),
            w: buf.get_f32(),
        },
        37 => {
            // ResolvableProfile - complex profile data
            let dynamic = !buf.get_u8() != 0;
            if dynamic {
                // Dynamic: optional name, optional UUID, then properties list
                let has_name = buf.get_u8() != 0;
                if has_name {
                    let _name = read_string(buf)?;
                }
                let has_uuid = buf.get_u8() != 0;
                if has_uuid {
                    let _ = buf.get_u128(); // UUID
                }
            } else {
                // Static: UUID, name, then properties list
                let _ = buf.get_u128(); // UUID
                let _name = read_string(buf)?;
            }
            // Properties list (both dynamic and static)
            let prop_count = read_varint(buf)? as usize;
            for _ in 0..prop_count {
                let _prop_name = read_string(buf)?;
                let _prop_value = read_string(buf)?;
                let has_signature = buf.get_u8() != 0;
                if has_signature {
                    let _signature = read_string(buf)?;
                }
            }
            // Optional body, cape, elytra resource locations, optional model
            for _ in 0..3 {
                let has_resource = buf.get_u8() != 0;
                if has_resource {
                    let _resource = read_string(buf)?;
                }
            }
            let has_model = buf.get_u8() != 0;
            if has_model {
                let _is_slim = buf.get_u8() != 0;
            }
            // Bytes consumed; ResolvableProfile not needed for Bedrock translation
            EntityMetadataValue::State(0)
        },
        38 => {
            // HumanoidArm - VarInt enum
            EntityMetadataValue::State(read_varint(buf)?)
        },
        _ => EntityMetadataValue::Unknown { type_id },
    })
}

// ============================================================================
// Take Item Entity Packet
// ============================================================================

/// Take item entity packet - sent when an entity picks up an item or xp orb
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/ClientboundTakeItemEntityPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/ClientboundTakeItemEntityPacket.java
///
/// Game state packet ID: 122 (0x7A)
#[derive(Debug, Clone)]
pub struct ClientboundTakeItemEntityPacket {
    /// The entity ID of the item/orb being collected
    pub collected_entity_id: i32,
    /// The entity ID of the entity picking up the item
    pub collector_entity_id: i32,
    /// How many items were picked up (for item entities)
    pub item_count: i32,
}

impl MinecraftPacket for ClientboundTakeItemEntityPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.collected_entity_id);
        write_varint(buf, self.collector_entity_id);
        write_varint(buf, self.item_count);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            collected_entity_id: read_varint(buf)?,
            collector_entity_id: read_varint(buf)?,
            item_count: read_varint(buf)?,
        })
    }
}

// ============================================================================
// Player Chat Packet
// ============================================================================

/// Message signature for chat verification
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/chat/MessageSignature.java
#[derive(Debug, Clone)]
pub struct MessageSignature {
    /// Message ID (-1 means inline signature follows)
    pub id: i32,
    /// 256-byte signature (only present if id == -1)
    pub signature: Option<[u8; 256]>,
}

impl MessageSignature {
    /// Read a message signature from a buffer
    pub fn read(buf: &mut Bytes) -> Result<Self> {
        let id = read_varint(buf)? - 1;
        let signature = if id == -1 {
            if buf.remaining() < 256 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "MessageSignature: not enough bytes for signature".to_string(),
                ));
            }
            let mut sig = [0u8; 256];
            buf.copy_to_slice(&mut sig);
            Some(sig)
        } else {
            None
        };
        Ok(Self { id, signature })
    }

    /// Write a message signature to a buffer
    pub fn write(&self, buf: &mut BytesMut) {
        write_varint(buf, self.id + 1);
        if let Some(sig) = &self.signature {
            buf.put_slice(sig);
        }
    }
}

/// Chat filter type
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/chat/ChatFilterType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatFilterType {
    /// Message passes through unfiltered
    PassThrough,
    /// Message is fully filtered (hidden)
    FullyFiltered,
    /// Message is partially filtered (some parts hidden)
    PartiallyFiltered,
}

impl ChatFilterType {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Self::PassThrough,
            1 => Self::FullyFiltered,
            2 => Self::PartiallyFiltered,
            _ => Self::PassThrough,
        }
    }

    pub fn id(&self) -> i32 {
        match self {
            Self::PassThrough => 0,
            Self::FullyFiltered => 1,
            Self::PartiallyFiltered => 2,
        }
    }
}

/// Holder - can be either a registry ID reference or inline custom value
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/Holder.java
#[derive(Debug, Clone)]
pub enum ChatTypeHolder {
    /// Reference to a registry entry by ID
    Id(i32),
    /// Custom inline chat type definition
    Custom(ChatTypeData),
}

/// Chat type decoration data
#[derive(Debug, Clone)]
pub struct ChatTypeDecoration {
    pub translation_key: String,
    pub parameters: Vec<String>,
    pub style_nbt: Vec<u8>,
}

/// Custom chat type data
#[derive(Debug, Clone)]
pub struct ChatTypeData {
    pub chat: ChatTypeDecoration,
    pub narration: ChatTypeDecoration,
}

/// Player chat packet - signed chat messages from players
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundPlayerChatPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundPlayerChatPacket.java
///
/// Game state packet ID: 63 (0x3F)
#[derive(Debug, Clone)]
pub struct ClientboundPlayerChatPacket {
    /// Global message index
    pub global_index: i32,
    /// UUID of the sender
    pub sender: uuid::Uuid,
    /// Index for message validation
    pub index: i32,
    /// Optional message signature (256 bytes)
    pub message_signature: Option<[u8; 256]>,
    /// The actual chat content (plain text)
    pub content: String,
    /// Timestamp when the message was sent
    pub timestamp: i64,
    /// Salt for signature verification
    pub salt: i64,
    /// Previous messages for signature chain verification
    pub last_seen_messages: Vec<MessageSignature>,
    /// Optional formatted content (JSON component) - may differ from signed content
    pub unsigned_content: Option<String>,
    /// How the message should be filtered
    pub filter_mask: ChatFilterType,
    /// Chat type (registry ID or custom)
    pub chat_type: ChatTypeHolder,
    /// Sender's display name (JSON component)
    pub name: String,
    /// Target name for whispers/team chat (JSON component)
    pub target_name: Option<String>,
}

impl MinecraftPacket for ClientboundPlayerChatPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.global_index);
        buf.put_u128(self.sender.as_u128());
        write_varint(buf, self.index);

        // Optional signature
        if let Some(sig) = &self.message_signature {
            buf.put_u8(1);
            buf.put_slice(sig);
        } else {
            buf.put_u8(0);
        }

        write_string(buf, &self.content);
        buf.put_i64(self.timestamp);
        buf.put_i64(self.salt);

        // Last seen messages
        write_varint(buf, self.last_seen_messages.len() as i32);
        for msg in &self.last_seen_messages {
            msg.write(buf);
        }

        // Optional unsigned content
        if let Some(content) = &self.unsigned_content {
            buf.put_u8(1);
            write_string(buf, content);
        } else {
            buf.put_u8(0);
        }

        write_varint(buf, self.filter_mask.id());

        // Chat type holder
        match &self.chat_type {
            ChatTypeHolder::Id(id) => {
                write_varint(buf, *id + 1);
            }
            ChatTypeHolder::Custom(data) => {
                write_varint(buf, 0);
                write_chat_type_decoration(buf, &data.chat);
                write_chat_type_decoration(buf, &data.narration);
            }
        }

        write_string(buf, &self.name);

        if let Some(target) = &self.target_name {
            buf.put_u8(1);
            write_string(buf, target);
        } else {
            buf.put_u8(0);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let global_index = read_varint(buf)?;

        if buf.remaining() < 16 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "PlayerChat: not enough bytes for sender UUID".to_string(),
            ));
        }
        let sender = uuid::Uuid::from_u128(buf.get_u128());

        let index = read_varint(buf)?;

        // Optional signature
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "PlayerChat: not enough bytes for signature flag".to_string(),
            ));
        }
        let has_signature = buf.get_u8() != 0;
        let message_signature = if has_signature {
            if buf.remaining() < 256 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "PlayerChat: not enough bytes for signature".to_string(),
                ));
            }
            let mut sig = [0u8; 256];
            buf.copy_to_slice(&mut sig);
            Some(sig)
        } else {
            None
        };

        let content = read_string_with_max(buf, 256)?;

        if buf.remaining() < 16 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "PlayerChat: not enough bytes for timestamp/salt".to_string(),
            ));
        }
        let timestamp = buf.get_i64();
        let salt = buf.get_i64();

        // Last seen messages (max 20)
        let msg_count = read_varint(buf)?.min(20) as usize;
        let mut last_seen_messages = Vec::with_capacity(msg_count);
        for _ in 0..msg_count {
            last_seen_messages.push(MessageSignature::read(buf)?);
        }

        // Optional unsigned content
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "PlayerChat: not enough bytes for unsigned content flag".to_string(),
            ));
        }
        let has_unsigned = buf.get_u8() != 0;
        let unsigned_content = if has_unsigned {
            Some(read_string(buf)?)
        } else {
            None
        };

        let filter_mask = ChatFilterType::from_id(read_varint(buf)?);

        // Chat type holder
        let holder_id = read_varint(buf)?;
        let chat_type = if holder_id == 0 {
            // Custom inline chat type
            let chat = read_chat_type_decoration(buf)?;
            let narration = read_chat_type_decoration(buf)?;
            ChatTypeHolder::Custom(ChatTypeData { chat, narration })
        } else {
            ChatTypeHolder::Id(holder_id - 1)
        };

        let name = read_string(buf)?;

        // Optional target name
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "PlayerChat: not enough bytes for target name flag".to_string(),
            ));
        }
        let has_target = buf.get_u8() != 0;
        let target_name = if has_target {
            Some(read_string(buf)?)
        } else {
            None
        };

        Ok(Self {
            global_index,
            sender,
            index,
            message_signature,
            content,
            timestamp,
            salt,
            last_seen_messages,
            unsigned_content,
            filter_mask,
            chat_type,
            name,
            target_name,
        })
    }
}

/// Read a chat type decoration from a buffer
fn read_chat_type_decoration(buf: &mut Bytes) -> Result<ChatTypeDecoration> {
    let translation_key = read_string(buf)?;

    // Parameters array
    let param_count = read_varint(buf)? as usize;
    let mut parameters = Vec::with_capacity(param_count);
    for _ in 0..param_count {
        // Each parameter is a VarInt enum value
        let param_id = read_varint(buf)?;
        let param_name = match param_id {
            0 => "sender",
            1 => "target",
            2 => "content",
            _ => "unknown",
        };
        parameters.push(param_name.to_string());
    }

    // Style NBT (optional)
    if buf.remaining() < 1 {
        return Err(crate::error::JavaProtocolError::Decoding(
            "ChatTypeDecoration: not enough bytes for style flag".to_string(),
        ));
    }
    let has_style = buf.get_u8() != 0;
    let style_nbt = if has_style {
        // Read NBT compound - for simplicity, just read until we can parse it
        read_nbt_compound_raw(buf)?
    } else {
        Vec::new()
    };

    Ok(ChatTypeDecoration {
        translation_key,
        parameters,
        style_nbt,
    })
}

/// Write a chat type decoration to a buffer
fn write_chat_type_decoration(buf: &mut BytesMut, decoration: &ChatTypeDecoration) {
    write_string(buf, &decoration.translation_key);

    write_varint(buf, decoration.parameters.len() as i32);
    for param in &decoration.parameters {
        let param_id = match param.as_str() {
            "sender" => 0,
            "target" => 1,
            "content" => 2,
            _ => 0,
        };
        write_varint(buf, param_id);
    }

    if decoration.style_nbt.is_empty() {
        buf.put_u8(0);
    } else {
        buf.put_u8(1);
        buf.put_slice(&decoration.style_nbt);
    }
}

/// Read raw NBT compound data (simplified - just reads the bytes)
fn read_nbt_compound_raw(buf: &mut Bytes) -> Result<Vec<u8>> {
    // NBT compounds start with TAG_Compound (0x0A) and end with TAG_End (0x00)
    // For simplicity, we'll just capture the raw bytes
    let start_pos = buf.remaining();
    let mut depth = 1;
    let mut result = Vec::new();

    while buf.remaining() > 0 && depth > 0 {
        let tag_type = buf.get_u8();
        result.push(tag_type);

        if tag_type == 0 {
            // TAG_End
            depth -= 1;
        } else if tag_type == 10 {
            // TAG_Compound
            // Read name length and name
            if buf.remaining() >= 2 {
                let name_len = buf.get_u16() as usize;
                result.extend_from_slice(&(name_len as u16).to_be_bytes());
                if buf.remaining() >= name_len {
                    let name_bytes: Vec<u8> = (0..name_len).map(|_| buf.get_u8()).collect();
                    result.extend_from_slice(&name_bytes);
                }
            }
            depth += 1;
        }

        // Safety limit
        if result.len() > 10000 || (start_pos - buf.remaining()) > 10000 {
            break;
        }
    }

    Ok(result)
}

/// Read a string with a maximum length
fn read_string_with_max(buf: &mut Bytes, max_len: usize) -> Result<String> {
    let len = read_varint(buf)? as usize;
    if len > max_len * 4 {
        // UTF-8 can have up to 4 bytes per char
        return Err(crate::error::JavaProtocolError::Decoding(format!(
            "String too long: {} > {}",
            len,
            max_len * 4
        )));
    }
    if buf.remaining() < len {
        return Err(crate::error::JavaProtocolError::Decoding(
            "Not enough bytes for string".to_string(),
        ));
    }
    let bytes = buf.copy_to_bytes(len);
    String::from_utf8(bytes.to_vec()).map_err(|e| {
        crate::error::JavaProtocolError::Decoding(format!("Invalid UTF-8 string: {e}"))
    })
}

/// Write an entity metadata value
fn write_entity_metadata_value(buf: &mut BytesMut, value: &EntityMetadataValue) {
    match value {
        EntityMetadataValue::Byte(v) => {
            write_varint(buf, 0);
            buf.put_i8(*v);
        }
        EntityMetadataValue::Int(v) => {
            write_varint(buf, 1);
            write_varint(buf, *v);
        }
        EntityMetadataValue::Long(v) => {
            write_varint(buf, 2);
            write_varlong(buf, *v);
        }
        EntityMetadataValue::Float(v) => {
            write_varint(buf, 3);
            buf.put_f32(*v);
        }
        EntityMetadataValue::String(v) => {
            write_varint(buf, 4);
            write_string(buf, v);
        }
        EntityMetadataValue::Component(v) => {
            write_varint(buf, 5);
            write_string(buf, v);
        }
        EntityMetadataValue::OptionalComponent(opt) => {
            write_varint(buf, 6);
            if let Some(v) = opt {
                buf.put_u8(1);
                write_string(buf, v);
            } else {
                buf.put_u8(0);
            }
        }
        EntityMetadataValue::Boolean(v) => {
            write_varint(buf, 8);
            buf.put_u8(if *v { 1 } else { 0 });
        }
        EntityMetadataValue::Pose(v) => {
            write_varint(buf, 20);
            write_varint(buf, *v);
        }
        // Additional metadata types can be added here as needed
        _ => {
            // Skip unknown types during serialization
        }
    }
}

// ============================================================================
// Set Equipment Packet
// ============================================================================

/// Equipment slot for Java protocol
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/entity/EquipmentSlot.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquipmentSlotJava {
    MainHand = 0,
    OffHand = 1,
    Boots = 2,
    Leggings = 3,
    Chestplate = 4,
    Helmet = 5,
    Body = 6,
    Saddle = 7,
}

impl EquipmentSlotJava {
    pub fn from_ordinal(ordinal: i32) -> Option<Self> {
        match ordinal {
            0 => Some(Self::MainHand),
            1 => Some(Self::OffHand),
            2 => Some(Self::Boots),
            3 => Some(Self::Leggings),
            4 => Some(Self::Chestplate),
            5 => Some(Self::Helmet),
            6 => Some(Self::Body),
            7 => Some(Self::Saddle),
            _ => None,
        }
    }
}

/// Item stack from Java protocol
///
/// Component data is parsed via [`crate::data::read_data_component_patch`], which decodes the
/// subset of the 104 `DataComponentType`s that Geyserite currently has downstream logic for
/// (see its doc comment for the exact list and rationale) into `data_components`, while every
/// other component type is still correctly skipped byte-for-byte via
/// [`crate::data::skip_component_value`] (all 104 types are handled there) so later components
/// in the same patch - and the rest of the packet - parse correctly regardless of which types
/// get decoded into values.
#[derive(Debug, Clone)]
pub struct ItemStackJava {
    /// Item registry ID
    pub item_id: i32,
    /// Stack count
    pub count: i32,
    /// The item's data component patch, as read from the wire. See
    /// [`crate::data::read_data_component_patch`] for exactly which component types are
    /// decoded into real values here versus merely skipped (and thus absent from this map).
    pub data_components: crate::data::DataComponents,
}

impl ItemStackJava {
    /// Empty/null item stack
    pub fn empty() -> Self {
        Self {
            item_id: 0,
            count: 0,
            data_components: crate::data::DataComponents::new(),
        }
    }

    /// Check if this is an empty stack
    pub fn is_empty(&self) -> bool {
        self.count <= 0
    }
}

/// Equipment entry from Java protocol
#[derive(Debug, Clone)]
pub struct EquipmentEntryJava {
    /// The equipment slot
    pub slot: EquipmentSlotJava,
    /// The item stack
    pub item: ItemStackJava,
}

/// Set equipment packet - updates entity equipment (armor, held items)
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/ClientboundSetEquipmentPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/ClientboundSetEquipmentPacket.java
///
/// Game state packet ID: 100 (0x64)
#[derive(Debug, Clone)]
pub struct ClientboundSetEquipmentPacket {
    /// The entity ID
    pub entity_id: i32,
    /// Equipment entries
    pub equipment: Vec<EquipmentEntryJava>,
}

impl MinecraftPacket for ClientboundSetEquipmentPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);

        for (i, entry) in self.equipment.iter().enumerate() {
            let mut raw_slot = entry.slot as u8;
            if i != self.equipment.len() - 1 {
                raw_slot |= 0x80; // Set continue bit
            }
            buf.put_u8(raw_slot);
            write_optional_item_stack(buf, &entry.item);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;

        let mut equipment = Vec::new();
        loop {
            if buf.remaining() < 1 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "SetEquipment: not enough bytes for slot".to_string(),
                ));
            }
            let raw_slot = buf.get_u8();
            let slot_ordinal = (raw_slot & 0x7F) as i32;
            let has_next = (raw_slot & 0x80) != 0;

            let slot = EquipmentSlotJava::from_ordinal(slot_ordinal).unwrap_or(EquipmentSlotJava::MainHand);
            let item = read_optional_item_stack(buf)?;

            equipment.push(EquipmentEntryJava { slot, item });

            if !has_next {
                break;
            }
        }

        Ok(Self {
            entity_id,
            equipment,
        })
    }
}

/// Read an optional item stack from a buffer
///
/// Ported from: `MinecraftTypes.readOptionalItemStack(ByteBuf, boolean untrusted = false)` in
/// `upstream/GeyserMC/MCProtocolLib/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/codec/MinecraftTypes.java`.
///
/// Uses [`crate::data::read_data_component_patch`], which decodes the component types
/// Geyserite currently has downstream logic for into real values while still correctly
/// consuming every other component type's bytes (via the same [`crate::data::skip_component_value`]
/// this used before it decoded anything) - see that function's doc comment for exactly which
/// types are decoded.
pub(crate) fn read_optional_item_stack(buf: &mut Bytes) -> Result<ItemStackJava> {
    let count = read_varint(buf)?;
    if count <= 0 {
        return Ok(ItemStackJava::empty());
    }

    let item_id = read_varint(buf)?;

    let data_components = crate::data::read_data_component_patch(buf).map_err(|e| {
        crate::error::JavaProtocolError::Decoding(format!(
            "Failed to read data component patch for item {item_id}: {e}"
        ))
    })?;

    Ok(ItemStackJava {
        item_id,
        count,
        data_components,
    })
}

/// Write an optional item stack to a buffer
///
/// Note: writes an empty component patch regardless of `item.data_components` - Geyserite does
/// not yet serialize `DataComponents` back to the wire (no serverbound packet needs to send a
/// non-empty item component patch today; see `ServerboundContainerClickPacket` and friends,
/// which only round-trip `item_id`/`count`). If that changes, this needs a
/// `write_data_component_patch` counterpart to [`crate::data::read_data_component_patch`].
pub(crate) fn write_optional_item_stack(buf: &mut BytesMut, item: &ItemStackJava) {
    if item.is_empty() {
        write_varint(buf, 0);
        return;
    }

    write_varint(buf, item.count);
    write_varint(buf, item.item_id);
    // Write empty component patch
    write_varint(buf, 0); // non-null components
    write_varint(buf, 0); // null components
}

// ============================================================================
// Set Passengers Packet
// ============================================================================

/// Set passengers packet - updates entity passenger/rider relationships
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/ClientboundSetPassengersPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/ClientboundSetPassengersPacket.java
///
/// Game state packet ID: 105 (0x69)
#[derive(Debug, Clone)]
pub struct ClientboundSetPassengersPacket {
    /// The entity ID of the vehicle
    pub entity_id: i32,
    /// The entity IDs of all passengers
    pub passenger_ids: Vec<i32>,
}

impl MinecraftPacket for ClientboundSetPassengersPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        write_varint(buf, self.passenger_ids.len() as i32);
        for &id in &self.passenger_ids {
            write_varint(buf, id);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        let count = read_varint(buf)? as usize;
        let mut passenger_ids = Vec::with_capacity(count);
        for _ in 0..count {
            passenger_ids.push(read_varint(buf)?);
        }
        Ok(Self {
            entity_id,
            passenger_ids,
        })
    }
}

// ============================================================================
// Container/Inventory Packets
// ============================================================================

/// Container close packet - server closes an open container window
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/inventory/ClientboundContainerClosePacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/inventory/ClientboundContainerClosePacket.java
///
/// Game state packet ID: 17 (0x11)
#[derive(Debug, Clone)]
pub struct ClientboundContainerClosePacket {
    /// The container ID to close
    pub container_id: i32,
}

impl MinecraftPacket for ClientboundContainerClosePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.container_id);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let container_id = read_varint(buf)?;
        Ok(Self { container_id })
    }
}

/// Container set content packet - sets all contents of a container
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/inventory/ClientboundContainerSetContentPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/inventory/ClientboundContainerSetContentPacket.java
///
/// Game state packet ID: 18 (0x12)
#[derive(Debug, Clone)]
pub struct ClientboundContainerSetContentPacket {
    /// The container ID
    pub container_id: i32,
    /// The state ID for synchronization
    pub state_id: i32,
    /// All items in the container (may contain empty slots)
    pub items: Vec<ItemStackJava>,
    /// The item currently held by the cursor
    pub carried_item: ItemStackJava,
}

impl MinecraftPacket for ClientboundContainerSetContentPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.container_id);
        write_varint(buf, self.state_id);
        write_varint(buf, self.items.len() as i32);
        for item in &self.items {
            write_optional_item_stack(buf, item);
        }
        write_optional_item_stack(buf, &self.carried_item);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let container_id = read_varint(buf)?;
        let state_id = read_varint(buf)?;
        let count = read_varint(buf)? as usize;
        let mut items = Vec::with_capacity(count);
        for _ in 0..count {
            items.push(read_optional_item_stack(buf)?);
        }
        let carried_item = read_optional_item_stack(buf)?;
        Ok(Self {
            container_id,
            state_id,
            items,
            carried_item,
        })
    }
}

/// Container set slot packet - sets a single slot in a container
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/inventory/ClientboundContainerSetSlotPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/inventory/ClientboundContainerSetSlotPacket.java
///
/// Game state packet ID: 20 (0x14)
#[derive(Debug, Clone)]
pub struct ClientboundContainerSetSlotPacket {
    /// The container ID (-1 for cursor, 0 for player inventory)
    pub container_id: i32,
    /// The state ID for synchronization
    pub state_id: i32,
    /// The slot index
    pub slot: i16,
    /// The item in the slot
    pub item: ItemStackJava,
}

impl MinecraftPacket for ClientboundContainerSetSlotPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.container_id);
        write_varint(buf, self.state_id);
        buf.put_i16(self.slot);
        write_optional_item_stack(buf, &self.item);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let container_id = read_varint(buf)?;
        let state_id = read_varint(buf)?;
        if buf.remaining() < 2 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "ContainerSetSlot packet too short for slot".to_string(),
            ));
        }
        let slot = buf.get_i16();
        let item = read_optional_item_stack(buf)?;
        Ok(Self {
            container_id,
            state_id,
            slot,
            item,
        })
    }
}

/// Container type enumeration for inventory windows
///
/// Matches Minecraft container types registry ordering
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ContainerType {
    Generic9x1 = 0,
    Generic9x2 = 1,
    Generic9x3 = 2,
    Generic9x4 = 3,
    Generic9x5 = 4,
    Generic9x6 = 5,
    Generic3x3 = 6,
    Crafter3x3 = 7,
    Anvil = 8,
    Beacon = 9,
    BlastFurnace = 10,
    BrewingStand = 11,
    Crafting = 12,
    Enchantment = 13,
    Furnace = 14,
    Grindstone = 15,
    Hopper = 16,
    Lectern = 17,
    Loom = 18,
    Merchant = 19,
    ShulkerBox = 20,
    Smithing = 21,
    Smoker = 22,
    Cartography = 23,
    Stonecutter = 24,
}

impl ContainerType {
    /// Get container type from registry ID
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Generic9x1),
            1 => Some(Self::Generic9x2),
            2 => Some(Self::Generic9x3),
            3 => Some(Self::Generic9x4),
            4 => Some(Self::Generic9x5),
            5 => Some(Self::Generic9x6),
            6 => Some(Self::Generic3x3),
            7 => Some(Self::Crafter3x3),
            8 => Some(Self::Anvil),
            9 => Some(Self::Beacon),
            10 => Some(Self::BlastFurnace),
            11 => Some(Self::BrewingStand),
            12 => Some(Self::Crafting),
            13 => Some(Self::Enchantment),
            14 => Some(Self::Furnace),
            15 => Some(Self::Grindstone),
            16 => Some(Self::Hopper),
            17 => Some(Self::Lectern),
            18 => Some(Self::Loom),
            19 => Some(Self::Merchant),
            20 => Some(Self::ShulkerBox),
            21 => Some(Self::Smithing),
            22 => Some(Self::Smoker),
            23 => Some(Self::Cartography),
            24 => Some(Self::Stonecutter),
            _ => None,
        }
    }
}

/// Open sign editor packet - opens the sign editing interface
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundOpenSignEditorPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundOpenSignEditorPacket.java
///
/// Game state packet ID: 58
#[derive(Debug, Clone)]
pub struct ClientboundOpenSignEditorPacket {
    /// Position of the sign
    pub position: BlockPos,
    /// Whether editing the front side of the sign
    pub is_front_text: bool,
}

impl MinecraftPacket for ClientboundOpenSignEditorPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i64(self.position.to_packed());
        buf.put_u8(if self.is_front_text { 1 } else { 0 });
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 9 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Not enough bytes for OpenSignEditor packet".to_string(),
            ));
        }
        let position = BlockPos::from_packed(buf.get_i64());
        let is_front_text = buf.get_u8() != 0;

        Ok(Self {
            position,
            is_front_text,
        })
    }
}

/// Open screen packet - opens a container window
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/inventory/ClientboundOpenScreenPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/inventory/ClientboundOpenScreenPacket.java
///
/// Game state packet ID: 57 (0x39)
#[derive(Debug, Clone)]
pub struct ClientboundOpenScreenPacket {
    /// The container ID for this window
    pub container_id: i32,
    /// The container type
    pub container_type: i32,
    /// The title of the window (JSON text component)
    pub title: String,
}

impl ClientboundOpenScreenPacket {
    /// Get the container type enum if valid
    pub fn get_container_type(&self) -> Option<ContainerType> {
        ContainerType::from_id(self.container_type)
    }
}

impl MinecraftPacket for ClientboundOpenScreenPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.container_id);
        write_varint(buf, self.container_type);
        write_string(buf, &self.title);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let container_id = read_varint(buf)?;
        let container_type = read_varint(buf)?;
        let title = read_string(buf)?;
        Ok(Self {
            container_id,
            container_type,
            title,
        })
    }
}

// ============================================================================
// Block Entity Data Packet
// ============================================================================

/// Block entity data packet - updates NBT data for block entities
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundBlockEntityDataPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundBlockEntityDataPacket.java
///
/// Game state packet ID: 6 (0x06)
#[derive(Debug, Clone)]
pub struct ClientboundBlockEntityDataPacket {
    /// Block position
    pub position: BlockPos,
    /// Block entity type registry ID
    pub block_entity_type: i32,
    /// NBT data as raw bytes (can be parsed using nbtx)
    pub nbt: Vec<u8>,
}

impl MinecraftPacket for ClientboundBlockEntityDataPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i64(self.position.to_packed());
        write_varint(buf, self.block_entity_type);
        buf.put_slice(&self.nbt);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 8 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "BlockEntityData packet too short for position".to_string(),
            ));
        }
        let position = BlockPos::from_packed(buf.get_i64());
        let block_entity_type = read_varint(buf)?;

        // Read remaining bytes as raw NBT data
        let nbt = buf.to_vec();

        Ok(Self {
            position,
            block_entity_type,
            nbt,
        })
    }
}

// ============================================================================
// Boss Event Packet
// ============================================================================

/// Boss event action types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum BossEventAction {
    Add = 0,
    Remove = 1,
    UpdateHealth = 2,
    UpdateTitle = 3,
    UpdateStyle = 4,
    UpdateFlags = 5,
}

impl BossEventAction {
    /// Convert from Java ordinal
    pub fn from_ordinal(ordinal: i32) -> Option<Self> {
        match ordinal {
            0 => Some(Self::Add),
            1 => Some(Self::Remove),
            2 => Some(Self::UpdateHealth),
            3 => Some(Self::UpdateTitle),
            4 => Some(Self::UpdateStyle),
            5 => Some(Self::UpdateFlags),
            _ => None,
        }
    }
}

/// Boss bar color
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum BossBarColor {
    Pink = 0,
    Cyan = 1,
    Red = 2,
    Lime = 3,
    Yellow = 4,
    Purple = 5,
    White = 6,
}

impl BossBarColor {
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            0 => Self::Pink,
            1 => Self::Cyan,
            2 => Self::Red,
            3 => Self::Lime,
            4 => Self::Yellow,
            5 => Self::Purple,
            6 => Self::White,
            _ => Self::Pink,
        }
    }
}

/// Boss bar division/overlay
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum BossBarDivision {
    None = 0,
    Notches6 = 1,
    Notches10 = 2,
    Notches12 = 3,
    Notches20 = 4,
}

impl BossBarDivision {
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            0 => Self::None,
            1 => Self::Notches6,
            2 => Self::Notches10,
            3 => Self::Notches12,
            4 => Self::Notches20,
            _ => Self::None,
        }
    }
}

/// Block event packet - block action/event like chest opening, bell ringing, piston moving
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundBlockEventPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundBlockEventPacket.java
///
/// Game state packet ID: 7 (0x07)
#[derive(Debug, Clone)]
pub struct ClientboundBlockEventPacket {
    /// Block position
    pub position: BlockPos,
    /// Raw event type (interpretation depends on block type)
    pub raw_type: u8,
    /// Raw event value (interpretation depends on block type)
    pub raw_value: u8,
    /// Block ID (determines how to interpret type/value)
    pub block_id: i32,
}

impl MinecraftPacket for ClientboundBlockEventPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i64(self.position.to_packed());
        buf.put_u8(self.raw_type);
        buf.put_u8(self.raw_value);
        write_varint(buf, self.block_id);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 10 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Not enough bytes for BlockEvent packet".to_string(),
            ));
        }
        let position = BlockPos::from_packed(buf.get_i64());
        let raw_type = buf.get_u8();
        let raw_value = buf.get_u8();
        let block_id = read_varint(buf)?;

        Ok(Self {
            position,
            raw_type,
            raw_value,
            block_id,
        })
    }
}

/// Boss event packet - manages boss bars
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundBossEventPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundBossEventPacket.java
///
/// Game state packet ID: 8 (0x08)
#[derive(Debug, Clone)]
pub struct ClientboundBossEventPacket {
    /// Boss bar UUID
    pub uuid: uuid::Uuid,
    /// Action type
    pub action: BossEventAction,
    /// Title (for ADD and UPDATE_TITLE)
    pub title: Option<String>,
    /// Health percentage 0.0-1.0 (for ADD and UPDATE_HEALTH)
    pub health: Option<f32>,
    /// Color (for ADD and UPDATE_STYLE)
    pub color: Option<i32>,
    /// Overlay/division (for ADD and UPDATE_STYLE)
    pub overlay: Option<i32>,
    /// Flags (for ADD and UPDATE_FLAGS) - bit 0: darken sky, bit 1: play music, bit 2: create fog
    pub flags: Option<u8>,
}

impl MinecraftPacket for ClientboundBossEventPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_u128(self.uuid.as_u128());
        write_varint(buf, self.action as i32);

        if matches!(self.action, BossEventAction::Add | BossEventAction::UpdateTitle) {
            write_string(buf, self.title.as_deref().unwrap_or(""));
        }

        if matches!(self.action, BossEventAction::Add | BossEventAction::UpdateHealth) {
            buf.put_f32(self.health.unwrap_or(0.0));
        }

        if matches!(self.action, BossEventAction::Add | BossEventAction::UpdateStyle) {
            write_varint(buf, self.color.unwrap_or(0));
            write_varint(buf, self.overlay.unwrap_or(0));
        }

        if matches!(self.action, BossEventAction::Add | BossEventAction::UpdateFlags) {
            buf.put_u8(self.flags.unwrap_or(0));
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 16 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "BossEvent packet too short for UUID".to_string(),
            ));
        }
        let uuid = uuid::Uuid::from_u128(buf.get_u128());
        let action_id = read_varint(buf)?;
        let action = BossEventAction::from_ordinal(action_id).ok_or_else(|| {
            crate::error::JavaProtocolError::Decoding(format!(
                "Unknown boss event action: {action_id}"
            ))
        })?;

        let title = if matches!(action, BossEventAction::Add | BossEventAction::UpdateTitle) {
            Some(read_string(buf)?)
        } else {
            None
        };

        let health = if matches!(action, BossEventAction::Add | BossEventAction::UpdateHealth) {
            if buf.remaining() < 4 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "BossEvent packet too short for health".to_string(),
                ));
            }
            Some(buf.get_f32())
        } else {
            None
        };

        let (color, overlay) = if matches!(action, BossEventAction::Add | BossEventAction::UpdateStyle) {
            let c = read_varint(buf)?;
            let o = read_varint(buf)?;
            (Some(c), Some(o))
        } else {
            (None, None)
        };

        let flags = if matches!(action, BossEventAction::Add | BossEventAction::UpdateFlags) {
            if buf.remaining() < 1 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "BossEvent packet too short for flags".to_string(),
                ));
            }
            Some(buf.get_u8())
        } else {
            None
        };

        Ok(Self {
            uuid,
            action,
            title,
            health,
            color,
            overlay,
            flags,
        })
    }
}

// ============================================================================
// Level Event Packet
// ============================================================================

/// Level event packet - triggers world-level events like particles, sounds, effects
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundLevelEventPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundLevelEventPacket.java
///
/// Game state packet ID: 45 (0x2D)
#[derive(Debug, Clone)]
pub struct ClientboundLevelEventPacket {
    /// The event ID (e.g., 1000=dispenser dispense, 2001=break block particles)
    pub event_id: i32,
    /// Position X coordinate
    pub x: i32,
    /// Position Y coordinate
    pub y: i32,
    /// Position Z coordinate
    pub z: i32,
    /// Event-specific data (block state, direction, etc.)
    pub data: i32,
    /// Whether to broadcast to all players (global event)
    pub broadcast: bool,
}

impl MinecraftPacket for ClientboundLevelEventPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i32(self.event_id);
        // Position is packed as a long (like BlockPos)
        let packed = ((self.x as i64 & 0x3FFFFFF) << 38)
            | ((self.z as i64 & 0x3FFFFFF) << 12)
            | (self.y as i64 & 0xFFF);
        buf.put_i64(packed);
        buf.put_i32(self.data);
        buf.put_u8(if self.broadcast { 1 } else { 0 });
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        // event_id is a fixed-width int, NOT a varint
        // Ported from: MCProtocolLib MinecraftTypes.readLevelEvent() uses buf.readInt()
        if buf.remaining() < 4 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "LevelEvent packet too short for event_id".to_string(),
            ));
        }
        let event_id = buf.get_i32();

        if buf.remaining() < 8 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "LevelEvent packet too short for position".to_string(),
            ));
        }
        let packed = buf.get_i64();
        let x = (packed >> 38) as i32;
        let y = ((packed << 52) >> 52) as i32;
        let z = ((packed << 26) >> 38) as i32;

        if buf.remaining() < 5 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "LevelEvent packet too short for data/broadcast".to_string(),
            ));
        }
        let data = buf.get_i32();
        let broadcast = buf.get_u8() != 0;

        Ok(Self {
            event_id,
            x,
            y,
            z,
            data,
            broadcast,
        })
    }
}

/// Level particles packet - spawns particles in the world
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundLevelParticlesPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundLevelParticlesPacket.java
///
/// Game state packet ID: 46
#[derive(Debug, Clone)]
pub struct ClientboundLevelParticlesPacket {
    /// Whether to render at long distances
    pub long_distance: bool,
    /// Whether to always show particles (ignore particle settings)
    pub always_show: bool,
    /// Position X
    pub x: f64,
    /// Position Y
    pub y: f64,
    /// Position Z
    pub z: f64,
    /// Offset X (random spread)
    pub offset_x: f32,
    /// Offset Y (random spread)
    pub offset_y: f32,
    /// Offset Z (random spread)
    pub offset_z: f32,
    /// Maximum speed/velocity offset
    pub velocity_offset: f32,
    /// Number of particles to spawn
    pub amount: i32,
    /// The particle type and data
    pub particle: crate::data::Particle,
}

impl MinecraftPacket for ClientboundLevelParticlesPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_u8(if self.long_distance { 1 } else { 0 });
        buf.put_u8(if self.always_show { 1 } else { 0 });
        buf.put_f64(self.x);
        buf.put_f64(self.y);
        buf.put_f64(self.z);
        buf.put_f32(self.offset_x);
        buf.put_f32(self.offset_y);
        buf.put_f32(self.offset_z);
        buf.put_f32(self.velocity_offset);
        buf.put_i32(self.amount);
        self.particle.write(buf);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let long_distance = buf.get_u8() != 0;
        let always_show = buf.get_u8() != 0;
        let x = buf.get_f64();
        let y = buf.get_f64();
        let z = buf.get_f64();
        let offset_x = buf.get_f32();
        let offset_y = buf.get_f32();
        let offset_z = buf.get_f32();
        let velocity_offset = buf.get_f32();
        let amount = buf.get_i32();
        let particle = crate::data::Particle::read(buf)?;

        Ok(Self {
            long_distance,
            always_show,
            x,
            y,
            z,
            offset_x,
            offset_y,
            offset_z,
            velocity_offset,
            amount,
            particle,
        })
    }
}

// ============================================================================
// Cooldown Packet
// ============================================================================

/// Cooldown packet - applies a cooldown to an item category
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundCooldownPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundCooldownPacket.java
///
/// Game state packet ID: 22 (0x16)
#[derive(Debug, Clone)]
pub struct ClientboundCooldownPacket {
    /// The cooldown group identifier (e.g., "minecraft:shield", "minecraft:ender_pearl")
    pub cooldown_group: String,
    /// Duration of the cooldown in ticks (0 to clear)
    pub cooldown_ticks: i32,
}

impl MinecraftPacket for ClientboundCooldownPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.cooldown_group);
        write_varint(buf, self.cooldown_ticks);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let cooldown_group = read_string(buf)?;
        let cooldown_ticks = read_varint(buf)?;
        Ok(Self {
            cooldown_group,
            cooldown_ticks,
        })
    }
}

// ============================================================================
// Entity Position Sync Packet
// ============================================================================

/// Entity position sync packet - authoritative position synchronization
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/ClientboundEntityPositionSyncPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/ClientboundEntityPositionSyncPacket.java
///
/// Game state packet ID: 35 (0x23)
#[derive(Debug, Clone)]
pub struct ClientboundEntityPositionSyncPacket {
    /// The entity ID
    pub id: i32,
    /// X position
    pub x: f64,
    /// Y position
    pub y: f64,
    /// Z position
    pub z: f64,
    /// Velocity X (delta movement)
    pub velocity_x: f64,
    /// Velocity Y (delta movement)
    pub velocity_y: f64,
    /// Velocity Z (delta movement)
    pub velocity_z: f64,
    /// Yaw rotation
    pub yaw: f32,
    /// Pitch rotation
    pub pitch: f32,
    /// Whether the entity is on ground
    pub on_ground: bool,
}

impl MinecraftPacket for ClientboundEntityPositionSyncPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.id);
        buf.put_f64(self.x);
        buf.put_f64(self.y);
        buf.put_f64(self.z);
        buf.put_f64(self.velocity_x);
        buf.put_f64(self.velocity_y);
        buf.put_f64(self.velocity_z);
        buf.put_f32(self.yaw);
        buf.put_f32(self.pitch);
        buf.put_u8(if self.on_ground { 1 } else { 0 });
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let id = read_varint(buf)?;

        if buf.remaining() < 57 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "EntityPositionSync packet too short".to_string(),
            ));
        }
        let x = buf.get_f64();
        let y = buf.get_f64();
        let z = buf.get_f64();
        let velocity_x = buf.get_f64();
        let velocity_y = buf.get_f64();
        let velocity_z = buf.get_f64();
        let yaw = buf.get_f32();
        let pitch = buf.get_f32();
        let on_ground = buf.get_u8() != 0;

        Ok(Self {
            id,
            x,
            y,
            z,
            velocity_x,
            velocity_y,
            velocity_z,
            yaw,
            pitch,
            on_ground,
        })
    }
}

// ============================================================================
// Update Attributes Packet
// ============================================================================

/// Modifier operation type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ModifierOperation {
    /// Add to base value
    Add = 0,
    /// Multiply base value
    MultiplyBase = 1,
    /// Multiply total value
    MultiplyTotal = 2,
}

impl ModifierOperation {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Self::Add,
            1 => Self::MultiplyBase,
            2 => Self::MultiplyTotal,
            _ => Self::Add,
        }
    }
}

/// Attribute modifier
#[derive(Debug, Clone)]
pub struct AttributeModifierJava {
    /// Modifier identifier (resource location)
    pub id: String,
    /// Modifier amount
    pub amount: f64,
    /// Operation type
    pub operation: ModifierOperation,
}

/// Entity attribute with modifiers
#[derive(Debug, Clone)]
pub struct EntityAttribute {
    /// Attribute type registry ID
    pub attribute_id: i32,
    /// Base value
    pub value: f64,
    /// List of modifiers
    pub modifiers: Vec<AttributeModifierJava>,
}

/// Update attributes packet - updates entity attributes
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/ClientboundUpdateAttributesPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/ClientboundUpdateAttributesPacket.java
///
/// Game state packet ID: 129 (0x81)
#[derive(Debug, Clone)]
pub struct ClientboundUpdateAttributesPacket {
    /// The entity ID
    pub entity_id: i32,
    /// List of attributes to update
    pub attributes: Vec<EntityAttribute>,
}

impl MinecraftPacket for ClientboundUpdateAttributesPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        write_varint(buf, self.attributes.len() as i32);
        for attr in &self.attributes {
            write_varint(buf, attr.attribute_id);
            buf.put_f64(attr.value);
            write_varint(buf, attr.modifiers.len() as i32);
            for modifier in &attr.modifiers {
                write_string(buf, &modifier.id);
                buf.put_f64(modifier.amount);
                write_varint(buf, modifier.operation as i32);
            }
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        let attr_count = read_varint(buf)?;

        // New in protocol 776 (26.2): matches
        // `ClientboundUpdateAttributesPacket`'s max-size guard against oversized/malicious
        // payloads (`length > 128` throws `IllegalArgumentException` in Java).
        if attr_count > 128 {
            return Err(crate::error::JavaProtocolError::Decoding(format!(
                "{attr_count} attributes exceeds max size of: 128"
            )));
        }

        let mut attributes = Vec::with_capacity(attr_count as usize);
        for _ in 0..attr_count {
            let attribute_id = read_varint(buf)?;

            if buf.remaining() < 8 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "UpdateAttributes packet too short for value".to_string(),
                ));
            }
            let value = buf.get_f64();

            let modifier_count = read_varint(buf)?;
            let mut modifiers = Vec::with_capacity(modifier_count as usize);

            for _ in 0..modifier_count {
                let id = read_string(buf)?;

                if buf.remaining() < 8 {
                    return Err(crate::error::JavaProtocolError::Decoding(
                        "UpdateAttributes packet too short for modifier amount".to_string(),
                    ));
                }
                let amount = buf.get_f64();
                let operation = ModifierOperation::from_id(read_varint(buf)?);

                modifiers.push(AttributeModifierJava {
                    id,
                    amount,
                    operation,
                });
            }

            attributes.push(EntityAttribute {
                attribute_id,
                value,
                modifiers,
            });
        }

        Ok(Self {
            entity_id,
            attributes,
        })
    }
}

#[cfg(test)]
mod update_attributes_tests {
    use super::*;

    fn encode_attributes_packet(entity_id: i32, attr_count: i32) -> BytesMut {
        let mut buf = BytesMut::new();
        write_varint(&mut buf, entity_id);
        write_varint(&mut buf, attr_count);
        for i in 0..attr_count {
            write_varint(&mut buf, i); // attribute_id
            buf.put_f64(1.0); // value
            write_varint(&mut buf, 0); // 0 modifiers
        }
        buf
    }

    #[test]
    fn round_trips_normal_attribute_list() {
        let mut buf = BytesMut::new();
        write_varint(&mut buf, 7); // entity_id
        write_varint(&mut buf, 1); // 1 attribute
        write_varint(&mut buf, 5); // attribute_id
        buf.put_f64(20.0); // value
        write_varint(&mut buf, 0); // 0 modifiers

        let mut frozen: Bytes = buf.freeze();
        let packet = ClientboundUpdateAttributesPacket::deserialize(&mut frozen)
            .expect("should decode");
        assert_eq!(packet.entity_id, 7);
        assert_eq!(packet.attributes.len(), 1);
        assert_eq!(packet.attributes[0].attribute_id, 5);
        assert_eq!(packet.attributes[0].value, 20.0);
    }

    /// New in protocol 776 (26.2): matches Java's `length > 128` guard
    /// (`ClientboundUpdateAttributesPacket` throws `IllegalArgumentException`).
    #[test]
    fn rejects_more_than_128_attributes() {
        let buf = encode_attributes_packet(1, 129);
        let mut frozen: Bytes = buf.freeze();
        let result = ClientboundUpdateAttributesPacket::deserialize(&mut frozen);
        assert!(result.is_err(), "129 attributes should be rejected");
    }

    #[test]
    fn accepts_exactly_128_attributes() {
        let buf = encode_attributes_packet(1, 128);
        let mut frozen: Bytes = buf.freeze();
        let packet = ClientboundUpdateAttributesPacket::deserialize(&mut frozen)
            .expect("128 attributes should be accepted");
        assert_eq!(packet.attributes.len(), 128);
    }
}

// ============================================================================
// Scoreboard Packets
// ============================================================================

/// Scoreboard position for display
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ScoreboardPosition {
    PlayerList = 0,
    Sidebar = 1,
    BelowName = 2,
    SidebarTeamBlack = 3,
    SidebarTeamDarkBlue = 4,
    SidebarTeamDarkGreen = 5,
    SidebarTeamDarkAqua = 6,
    SidebarTeamDarkRed = 7,
    SidebarTeamDarkPurple = 8,
    SidebarTeamGold = 9,
    SidebarTeamGray = 10,
    SidebarTeamDarkGray = 11,
    SidebarTeamBlue = 12,
    SidebarTeamGreen = 13,
    SidebarTeamAqua = 14,
    SidebarTeamRed = 15,
    SidebarTeamLightPurple = 16,
    SidebarTeamYellow = 17,
    SidebarTeamWhite = 18,
}

impl ScoreboardPosition {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Self::PlayerList,
            1 => Self::Sidebar,
            2 => Self::BelowName,
            3 => Self::SidebarTeamBlack,
            4 => Self::SidebarTeamDarkBlue,
            5 => Self::SidebarTeamDarkGreen,
            6 => Self::SidebarTeamDarkAqua,
            7 => Self::SidebarTeamDarkRed,
            8 => Self::SidebarTeamDarkPurple,
            9 => Self::SidebarTeamGold,
            10 => Self::SidebarTeamGray,
            11 => Self::SidebarTeamDarkGray,
            12 => Self::SidebarTeamBlue,
            13 => Self::SidebarTeamGreen,
            14 => Self::SidebarTeamAqua,
            15 => Self::SidebarTeamRed,
            16 => Self::SidebarTeamLightPurple,
            17 => Self::SidebarTeamYellow,
            18 => Self::SidebarTeamWhite,
            _ => Self::Sidebar,
        }
    }
}

/// Objective action type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ObjectiveAction {
    Add = 0,
    Remove = 1,
    Update = 2,
}

impl ObjectiveAction {
    pub fn from_id(id: u8) -> Self {
        match id {
            0 => Self::Add,
            1 => Self::Remove,
            2 => Self::Update,
            _ => Self::Add,
        }
    }
}

/// Score type (how scores are displayed)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ScoreType {
    Integer = 0,
    Hearts = 1,
}

impl ScoreType {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Self::Integer,
            1 => Self::Hearts,
            _ => Self::Integer,
        }
    }
}

/// Number format for scoreboard
#[derive(Debug, Clone, PartialEq)]
pub enum NumberFormat {
    /// No number displayed (blank)
    Blank,
    /// Styled with NBT compound (contains style data)
    Styled(NbtValue),
    /// Fixed text component value
    Fixed(String),
}

fn write_nbt_tag(buf: &mut BytesMut, nbt: Option<&NbtValue>) {
    match nbt {
        None => {
            buf.put_u8(0); // End tag
        }
        Some(value) => {
            // Write the NBT compound
            // For simplicity, serialize the NBT using nbtx
            // The format is: tag_type (1 byte) + data
            match value {
                NbtValue::Compound(_) => {
                    buf.put_u8(10); // Compound tag type
                    // Write the compound data using nbtx
                    if let Ok(data) = nbtx::to_net_bytes(value) {
                        buf.extend_from_slice(&data);
                    }
                }
                _ => {
                    // For other types, just write end tag
                    buf.put_u8(0);
                }
            }
        }
    }
}

/// Read optional NBT tag, consuming bytes and returning an empty compound marker
///
/// NBT bytes are consumed to maintain correct buffer position. Returns an empty
/// compound to signal presence for fields like NumberFormat::Styled where only
/// existence matters, not the actual NBT content.
fn read_optional_nbt(buf: &mut Bytes) -> Result<Option<NbtValue>> {
    if buf.remaining() < 1 {
        return Ok(None);
    }

    // Check tag type - 0 means empty/end tag
    let tag_type = buf.get_u8();
    if tag_type == 0 {
        return Ok(None);
    }

    // Consume NBT payload bytes to maintain correct buffer position
    crate::data::skip_nbt_payload(buf, tag_type)
        .map_err(|e| crate::error::JavaProtocolError::Decoding(format!(
            "Failed to skip NBT payload (type {tag_type}): {e}"
        )))?;

    // Return empty compound marker - signals NBT presence without full parsing
    Ok(Some(NbtValue::Compound(Default::default())))
}

fn read_number_format(buf: &mut Bytes) -> Result<NumberFormat> {
    let format_type = read_varint(buf)?;
    match format_type {
        0 => Ok(NumberFormat::Blank),
        1 => {
            // Read NBT compound for styled format
            let nbt = read_optional_nbt(buf)?.unwrap_or(NbtValue::Compound(Default::default()));
            Ok(NumberFormat::Styled(nbt))
        }
        2 => {
            // Read component for fixed format
            let component = read_string(buf)?;
            Ok(NumberFormat::Fixed(component))
        }
        _ => Err(crate::error::JavaProtocolError::Decoding(format!(
            "Unknown number format type: {format_type}"
        ))),
    }
}

fn write_number_format(buf: &mut BytesMut, format: &NumberFormat) {
    match format {
        NumberFormat::Blank => {
            write_varint(buf, 0);
        }
        NumberFormat::Styled(nbt) => {
            write_varint(buf, 1);
            write_nbt_tag(buf, Some(nbt));
        }
        NumberFormat::Fixed(component) => {
            write_varint(buf, 2);
            write_string(buf, component);
        }
    }
}

/// Set display objective packet - sets which scoreboard to display in a position
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/scoreboard/ClientboundSetDisplayObjectivePacket.java
///
/// Game state packet ID: 96 (0x60)
#[derive(Debug, Clone)]
pub struct ClientboundSetDisplayObjectivePacket {
    /// The position to display the objective
    pub position: ScoreboardPosition,
    /// The objective name (empty string to clear)
    pub name: String,
}

impl MinecraftPacket for ClientboundSetDisplayObjectivePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.position as i32);
        write_string(buf, &self.name);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let position = ScoreboardPosition::from_id(read_varint(buf)?);
        let name = read_string(buf)?;
        Ok(Self { position, name })
    }
}

/// Set objective packet - create/update/remove a scoreboard objective
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/scoreboard/ClientboundSetObjectivePacket.java
///
/// Game state packet ID: 104 (0x68)
#[derive(Debug, Clone)]
pub struct ClientboundSetObjectivePacket {
    /// Objective name (unique identifier)
    pub name: String,
    /// Action to perform
    pub action: ObjectiveAction,
    /// Display name (only for Add/Update actions)
    pub display_name: Option<String>,
    /// Score type (only for Add/Update actions)
    pub score_type: Option<ScoreType>,
    /// Number format (only for Add/Update actions)
    pub number_format: Option<NumberFormat>,
}

impl MinecraftPacket for ClientboundSetObjectivePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.name);
        buf.put_u8(self.action as u8);
        if self.action == ObjectiveAction::Add || self.action == ObjectiveAction::Update {
            if let Some(ref display_name) = self.display_name {
                write_string(buf, display_name);
            }
            if let Some(score_type) = self.score_type {
                write_varint(buf, score_type as i32);
            }
            // Write optional number format
            if let Some(ref format) = self.number_format {
                buf.put_u8(1); // has number format
                write_number_format(buf, format);
            } else {
                buf.put_u8(0); // no number format
            }
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let name = read_string(buf)?;
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SetObjective packet too short for action".to_string(),
            ));
        }
        let action = ObjectiveAction::from_id(buf.get_u8());

        let (display_name, score_type, number_format) =
            if action == ObjectiveAction::Add || action == ObjectiveAction::Update {
                let display_name = Some(read_string(buf)?);
                let score_type = Some(ScoreType::from_id(read_varint(buf)?));
                // Read optional number format
                if buf.remaining() < 1 {
                    return Err(crate::error::JavaProtocolError::Decoding(
                        "SetObjective packet too short for number format flag".to_string(),
                    ));
                }
                let has_number_format = buf.get_u8() != 0;
                let number_format = if has_number_format {
                    Some(read_number_format(buf)?)
                } else {
                    None
                };
                (display_name, score_type, number_format)
            } else {
                (None, None, None)
            };

        Ok(Self {
            name,
            action,
            display_name,
            score_type,
            number_format,
        })
    }
}

/// Set score packet - add or update a score entry
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/scoreboard/ClientboundSetScorePacket.java
///
/// Game state packet ID: 108 (0x6C)
#[derive(Debug, Clone)]
pub struct ClientboundSetScorePacket {
    /// Entity name/score holder (player name or entity selector)
    pub owner: String,
    /// Objective name this score belongs to
    pub objective: String,
    /// Score value
    pub value: i32,
    /// Optional display name for this entry
    pub display: Option<String>,
    /// Optional number format override for this entry
    pub number_format: Option<NumberFormat>,
}

impl MinecraftPacket for ClientboundSetScorePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.owner);
        write_string(buf, &self.objective);
        write_varint(buf, self.value);
        // Write optional display
        if let Some(ref display) = self.display {
            buf.put_u8(1);
            write_string(buf, display);
        } else {
            buf.put_u8(0);
        }
        // Write optional number format
        if let Some(ref format) = self.number_format {
            buf.put_u8(1);
            write_number_format(buf, format);
        } else {
            buf.put_u8(0);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let owner = read_string(buf)?;
        let objective = read_string(buf)?;
        let value = read_varint(buf)?;

        // Read optional display
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SetScore packet too short for display flag".to_string(),
            ));
        }
        let has_display = buf.get_u8() != 0;
        let display = if has_display {
            Some(read_string(buf)?)
        } else {
            None
        };

        // Read optional number format
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SetScore packet too short for number format flag".to_string(),
            ));
        }
        let has_number_format = buf.get_u8() != 0;
        let number_format = if has_number_format {
            Some(read_number_format(buf)?)
        } else {
            None
        };

        Ok(Self {
            owner,
            objective,
            value,
            display,
            number_format,
        })
    }
}

/// Reset score packet - remove a score entry
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/scoreboard/ClientboundResetScorePacket.java
///
/// Game state packet ID: 77 (0x4D)
#[derive(Debug, Clone)]
pub struct ClientboundResetScorePacket {
    /// Entity name/score holder to reset
    pub owner: String,
    /// Optional objective name (None = reset from all objectives)
    pub objective: Option<String>,
}

impl MinecraftPacket for ClientboundResetScorePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.owner);
        if let Some(ref objective) = self.objective {
            buf.put_u8(1);
            write_string(buf, objective);
        } else {
            buf.put_u8(0);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let owner = read_string(buf)?;
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "ResetScore packet too short for objective flag".to_string(),
            ));
        }
        let has_objective = buf.get_u8() != 0;
        let objective = if has_objective {
            Some(read_string(buf)?)
        } else {
            None
        };
        Ok(Self { owner, objective })
    }
}

// ============================================================================
// Team Scoreboard Packets
// ============================================================================

/// Team action type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TeamAction {
    Create = 0,
    Remove = 1,
    Update = 2,
    AddPlayer = 3,
    RemovePlayer = 4,
}

impl TeamAction {
    pub fn from_id(id: u8) -> Self {
        match id {
            0 => Self::Create,
            1 => Self::Remove,
            2 => Self::Update,
            3 => Self::AddPlayer,
            4 => Self::RemovePlayer,
            _ => Self::Create,
        }
    }
}

/// Team color (also includes formatting codes)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum TeamColor {
    Black = 0,
    DarkBlue = 1,
    DarkGreen = 2,
    DarkAqua = 3,
    DarkRed = 4,
    DarkPurple = 5,
    Gold = 6,
    Gray = 7,
    DarkGray = 8,
    Blue = 9,
    Green = 10,
    Aqua = 11,
    Red = 12,
    LightPurple = 13,
    Yellow = 14,
    White = 15,
    Obfuscated = 16,
    Bold = 17,
    Strikethrough = 18,
    Underlined = 19,
    Italic = 20,
    Reset = 21,
}

impl TeamColor {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Self::Black,
            1 => Self::DarkBlue,
            2 => Self::DarkGreen,
            3 => Self::DarkAqua,
            4 => Self::DarkRed,
            5 => Self::DarkPurple,
            6 => Self::Gold,
            7 => Self::Gray,
            8 => Self::DarkGray,
            9 => Self::Blue,
            10 => Self::Green,
            11 => Self::Aqua,
            12 => Self::Red,
            13 => Self::LightPurple,
            14 => Self::Yellow,
            15 => Self::White,
            16 => Self::Obfuscated,
            17 => Self::Bold,
            18 => Self::Strikethrough,
            19 => Self::Underlined,
            20 => Self::Italic,
            21 => Self::Reset,
            _ => Self::Reset,
        }
    }
}

/// Name tag visibility rule for teams
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum NameTagVisibility {
    Always = 0,
    Never = 1,
    HideForOtherTeams = 2,
    HideForOwnTeam = 3,
}

impl NameTagVisibility {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Self::Always,
            1 => Self::Never,
            2 => Self::HideForOtherTeams,
            3 => Self::HideForOwnTeam,
            _ => Self::Always,
        }
    }
}

/// Collision rule for teams
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum CollisionRule {
    Always = 0,
    Never = 1,
    PushOtherTeams = 2,
    PushOwnTeam = 3,
}

impl CollisionRule {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Self::Always,
            1 => Self::Never,
            2 => Self::PushOtherTeams,
            3 => Self::PushOwnTeam,
            _ => Self::Always,
        }
    }
}

/// Set player team packet - create, update, or modify team membership
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/scoreboard/ClientboundSetPlayerTeamPacket.java
///
/// Game state packet ID: 107 (0x6B)
///
/// Wire shape as of protocol 776 (26.2, MCProtocolLib commits `5b6f7a1c`/`3105a782`):
/// `displayName`, `playerPrefix`, `playerSuffix`, `nameTagVisibility`, `collisionRule`,
/// `color` (now an *optional* value: a leading bool, then the VarInt only if `true`),
/// then the `friendlyFire`/`seeFriendlyInvisibles` flags byte. This reorders and reshapes
/// the pre-26.2 layout, which had the flags byte first, an always-present `color`, and
/// `prefix`/`suffix` last.
#[derive(Debug, Clone)]
pub struct ClientboundSetPlayerTeamPacket {
    /// Team name (unique identifier)
    pub team_name: String,
    /// Action to perform
    pub action: TeamAction,
    /// Display name (for Create/Update) - JSON text-component string (NBT-decoded), matching
    /// `MinecraftTypes.readComponent`/`writeComponent`.
    pub display_name: Option<String>,
    /// Prefix for player names (for Create/Update) - JSON text-component string. Renamed from
    /// `prefix` to `player_prefix` in 26.2 (`ClientboundSetPlayerTeamPacket.getPlayerPrefix()`).
    pub player_prefix: Option<String>,
    /// Suffix for player names (for Create/Update) - JSON text-component string. Renamed from
    /// `suffix` to `player_suffix` in 26.2 (`ClientboundSetPlayerTeamPacket.getPlayerSuffix()`).
    pub player_suffix: Option<String>,
    /// Whether friendly fire is allowed (for Create/Update)
    pub friendly_fire: bool,
    /// Whether team members can see invisible teammates (for Create/Update)
    pub see_friendly_invisibles: bool,
    /// Name tag visibility rule (for Create/Update)
    pub name_tag_visibility: Option<NameTagVisibility>,
    /// Collision rule (for Create/Update)
    pub collision_rule: Option<CollisionRule>,
    /// Team color (for Create/Update). Became `@Nullable` in 26.2 - `None` is now a distinct
    /// wire value (leading bool `false`), not just "absent because action != Create/Update".
    pub color: Option<TeamColor>,
    /// Players to add/remove (for Create/AddPlayer/RemovePlayer)
    pub players: Vec<String>,
}

impl MinecraftPacket for ClientboundSetPlayerTeamPacket {
    fn serialize(&self, _buf: &mut BytesMut) {
        // Geyser only ever receives this packet from the Java server - it never needs to
        // construct/send a ClientboundSetPlayerTeamPacket itself, and there's no JSON text
        // component -> NBT encoder in this crate to round-trip `display_name`/`player_prefix`/
        // `player_suffix` (see `crate::data::NbtComponentSerializer`, which is decode-only).
        // Matches the established pattern for other client-only clientbound packets (e.g.
        // `ClientboundUpdateAdvancementsPacket`).
        unimplemented!("SetPlayerTeam serialize not needed for client")
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let team_name = read_string(buf)?;
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SetPlayerTeam packet too short for action".to_string(),
            ));
        }
        let action = TeamAction::from_id(buf.get_u8());

        let (
            display_name,
            player_prefix,
            player_suffix,
            name_tag_visibility,
            collision_rule,
            color,
            friendly_fire,
            see_friendly_invisibles,
        ) = if action == TeamAction::Create || action == TeamAction::Update {
            // displayName/playerPrefix/playerSuffix are NBT-encoded text components
            // (`MinecraftTypes.readComponent`), not plain strings.
            let display_tag = crate::data::read_nbt(buf).map_err(|e| {
                crate::error::JavaProtocolError::Decoding(format!(
                    "Failed to read team display_name component: {:?}",
                    e
                ))
            })?;
            let display = crate::data::NbtComponentSerializer::tag_component_to_json(&display_tag);

            let prefix_tag = crate::data::read_nbt(buf).map_err(|e| {
                crate::error::JavaProtocolError::Decoding(format!(
                    "Failed to read team player_prefix component: {:?}",
                    e
                ))
            })?;
            let prefix = crate::data::NbtComponentSerializer::tag_component_to_json(&prefix_tag);

            let suffix_tag = crate::data::read_nbt(buf).map_err(|e| {
                crate::error::JavaProtocolError::Decoding(format!(
                    "Failed to read team player_suffix component: {:?}",
                    e
                ))
            })?;
            let suffix = crate::data::NbtComponentSerializer::tag_component_to_json(&suffix_tag);

            let ntv = NameTagVisibility::from_id(read_varint(buf)?);
            let cr = CollisionRule::from_id(read_varint(buf)?);

            if buf.remaining() < 1 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "SetPlayerTeam packet too short for color presence".to_string(),
                ));
            }
            let has_color = buf.get_u8() != 0;
            let col = if has_color {
                Some(TeamColor::from_id(read_varint(buf)?))
            } else {
                None
            };

            if buf.remaining() < 1 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "SetPlayerTeam packet too short for flags".to_string(),
                ));
            }
            let flags = buf.get_u8();
            let ff = (flags & 0x01) != 0;
            let sfi = (flags & 0x02) != 0;

            (
                Some(display),
                Some(prefix),
                Some(suffix),
                Some(ntv),
                Some(cr),
                col,
                ff,
                sfi,
            )
        } else {
            (None, None, None, None, None, None, false, false)
        };

        let players = if action == TeamAction::Create
            || action == TeamAction::AddPlayer
            || action == TeamAction::RemovePlayer
        {
            let count = read_varint(buf)? as usize;
            let mut players = Vec::with_capacity(count);
            for _ in 0..count {
                players.push(read_string(buf)?);
            }
            players
        } else {
            Vec::new()
        };

        Ok(Self {
            team_name,
            action,
            display_name,
            player_prefix,
            player_suffix,
            friendly_fire,
            see_friendly_invisibles,
            name_tag_visibility,
            collision_rule,
            color,
            players,
        })
    }
}

#[cfg(test)]
mod set_player_team_tests {
    use super::*;

    /// Unnamed NBT TAG_String, matching `MinecraftTypes.readComponent`'s wire format (tag type
    /// byte + payload, no name field) - see the equivalent helper in
    /// `data::component::tests::test_read_data_component_patch_custom_name_and_lore`.
    fn nbt_unnamed_string(s: &str) -> Vec<u8> {
        let mut out = vec![8u8]; // TAG_String
        out.extend_from_slice(&(s.len() as u16).to_be_bytes());
        out.extend_from_slice(s.as_bytes());
        out
    }

    /// Wire layout as of protocol 776 (26.2): displayName, playerPrefix, playerSuffix (all NBT
    /// components), nameTagVisibility, collisionRule, color (bool-then-optional-VarInt),
    /// friendlyFire/seeFriendlyInvisibles flags byte - then the player list.
    #[test]
    fn create_action_round_trips_26_2_layout_with_color() {
        let mut buf = BytesMut::new();
        write_string(&mut buf, "red");
        buf.put_u8(TeamAction::Create as u8);
        buf.extend_from_slice(&nbt_unnamed_string("Red Team"));
        buf.extend_from_slice(&nbt_unnamed_string("[R] "));
        buf.extend_from_slice(&nbt_unnamed_string(""));
        write_varint(&mut buf, NameTagVisibility::Always as i32);
        write_varint(&mut buf, CollisionRule::Always as i32);
        buf.put_u8(1); // color present
        write_varint(&mut buf, TeamColor::Red as i32);
        buf.put_u8(0x03); // friendlyFire | seeFriendlyInvisibles
        write_varint(&mut buf, 2);
        write_string(&mut buf, "Player1");
        write_string(&mut buf, "Player2");

        let mut frozen: Bytes = buf.freeze();
        let packet =
            ClientboundSetPlayerTeamPacket::deserialize(&mut frozen).expect("should decode");

        assert_eq!(packet.team_name, "red");
        assert_eq!(packet.action, TeamAction::Create);
        assert_eq!(packet.display_name.as_deref(), Some("\"Red Team\""));
        assert_eq!(packet.player_prefix.as_deref(), Some("\"[R] \""));
        assert_eq!(packet.player_suffix.as_deref(), Some("\"\""));
        assert_eq!(packet.name_tag_visibility, Some(NameTagVisibility::Always));
        assert_eq!(packet.collision_rule, Some(CollisionRule::Always));
        assert_eq!(packet.color, Some(TeamColor::Red));
        assert!(packet.friendly_fire);
        assert!(packet.see_friendly_invisibles);
        assert_eq!(
            packet.players,
            vec!["Player1".to_string(), "Player2".to_string()]
        );
        assert_eq!(frozen.remaining(), 0);
    }

    /// New in 26.2: `color` became `@Nullable` - a leading `false` byte means no color value
    /// follows on the wire at all (distinct from "action doesn't carry a color").
    #[test]
    fn update_action_with_null_color_round_trips() {
        let mut buf = BytesMut::new();
        write_string(&mut buf, "blue");
        buf.put_u8(TeamAction::Update as u8);
        buf.extend_from_slice(&nbt_unnamed_string("Blue Team"));
        buf.extend_from_slice(&nbt_unnamed_string(""));
        buf.extend_from_slice(&nbt_unnamed_string(""));
        write_varint(&mut buf, NameTagVisibility::Never as i32);
        write_varint(&mut buf, CollisionRule::Never as i32);
        buf.put_u8(0); // color NOT present
        buf.put_u8(0x00);

        let mut frozen: Bytes = buf.freeze();
        let packet =
            ClientboundSetPlayerTeamPacket::deserialize(&mut frozen).expect("should decode");

        assert_eq!(packet.action, TeamAction::Update);
        assert_eq!(packet.color, None);
        assert!(!packet.friendly_fire);
        assert!(!packet.see_friendly_invisibles);
        assert_eq!(frozen.remaining(), 0);
    }

    #[test]
    fn remove_action_has_no_properties() {
        let mut buf = BytesMut::new();
        write_string(&mut buf, "gone");
        buf.put_u8(TeamAction::Remove as u8);

        let mut frozen: Bytes = buf.freeze();
        let packet =
            ClientboundSetPlayerTeamPacket::deserialize(&mut frozen).expect("should decode");

        assert_eq!(packet.action, TeamAction::Remove);
        assert_eq!(packet.display_name, None);
        assert_eq!(packet.color, None);
        assert!(packet.players.is_empty());
        assert_eq!(frozen.remaining(), 0);
    }
}

// ============================================================================
// Custom Payload Packet
// ============================================================================

/// Custom payload (plugin message) packet
///
/// Reference: https://wiki.vg/Protocol#Plugin_Message_.28clientbound.29
/// Ported from: ClientboundCustomPayloadPacket.java
#[derive(Debug, Clone)]
pub struct ClientboundCustomPayloadPacket {
    /// The channel identifier (e.g., "minecraft:brand")
    pub channel: String,
    /// The payload data
    pub data: Vec<u8>,
}

impl MinecraftPacket for ClientboundCustomPayloadPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.channel);
        buf.put_slice(&self.data);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let channel = read_string(buf)?;
        // Remaining bytes are the data
        let data = buf.to_vec();
        buf.advance(data.len());
        Ok(Self { channel, data })
    }
}

// ============================================================================
// Map Item Data Packet
// ============================================================================

/// Map icon types from Java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MapIconType {
    WhiteArrow = 0,
    GreenArrow = 1,
    RedArrow = 2,
    BlueArrow = 3,
    WhiteCross = 4,
    RedPointer = 5,
    WhiteCircle = 6,
    SmallWhiteCircle = 7,
    Mansion = 8,
    Temple = 9,
    WhiteBanner = 10,
    OrangeBanner = 11,
    MagentaBanner = 12,
    LightBlueBanner = 13,
    YellowBanner = 14,
    LimeBanner = 15,
    PinkBanner = 16,
    GrayBanner = 17,
    LightGrayBanner = 18,
    CyanBanner = 19,
    PurpleBanner = 20,
    BlueBanner = 21,
    BrownBanner = 22,
    GreenBanner = 23,
    RedBanner = 24,
    BlackBanner = 25,
    TreasureMarker = 26,
    DesertVillage = 27,
    PlainsVillage = 28,
    SavannaVillage = 29,
    SnowyVillage = 30,
    TaigaVillage = 31,
    JungleTemple = 32,
    SwampHut = 33,
    TrialChambers = 34,
}

impl MapIconType {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Self::WhiteArrow,
            1 => Self::GreenArrow,
            2 => Self::RedArrow,
            3 => Self::BlueArrow,
            4 => Self::WhiteCross,
            5 => Self::RedPointer,
            6 => Self::WhiteCircle,
            7 => Self::SmallWhiteCircle,
            8 => Self::Mansion,
            9 => Self::Temple,
            10 => Self::WhiteBanner,
            11 => Self::OrangeBanner,
            12 => Self::MagentaBanner,
            13 => Self::LightBlueBanner,
            14 => Self::YellowBanner,
            15 => Self::LimeBanner,
            16 => Self::PinkBanner,
            17 => Self::GrayBanner,
            18 => Self::LightGrayBanner,
            19 => Self::CyanBanner,
            20 => Self::PurpleBanner,
            21 => Self::BlueBanner,
            22 => Self::BrownBanner,
            23 => Self::GreenBanner,
            24 => Self::RedBanner,
            25 => Self::BlackBanner,
            26 => Self::TreasureMarker,
            27 => Self::DesertVillage,
            28 => Self::PlainsVillage,
            29 => Self::SavannaVillage,
            30 => Self::SnowyVillage,
            31 => Self::TaigaVillage,
            32 => Self::JungleTemple,
            33 => Self::SwampHut,
            34 => Self::TrialChambers,
            _ => Self::WhiteArrow,
        }
    }
}

/// A map icon/decoration
#[derive(Debug, Clone)]
pub struct MapIcon {
    /// X position on map (-128 to 127)
    pub x: i8,
    /// Z position on map (-128 to 127)
    pub z: i8,
    /// Icon type
    pub icon_type: MapIconType,
    /// Rotation (0-15)
    pub rotation: i8,
    /// Optional display name (JSON text component)
    pub display_name: Option<String>,
}

/// Map pixel data
#[derive(Debug, Clone)]
pub struct MapData {
    /// Width of data
    pub columns: u8,
    /// Height of data
    pub rows: u8,
    /// X offset
    pub x: u8,
    /// Y offset
    pub y: u8,
    /// Color data (palette indices)
    pub data: Vec<u8>,
}

/// Map item data packet
///
/// Reference: https://wiki.vg/Protocol#Map_Data
/// Ported from: ClientboundMapItemDataPacket.java
#[derive(Debug, Clone)]
pub struct ClientboundMapItemDataPacket {
    /// Map ID
    pub map_id: i32,
    /// Map scale (0-4)
    pub scale: i8,
    /// Whether the map is locked
    pub locked: bool,
    /// Map icons
    pub icons: Vec<MapIcon>,
    /// Optional map data (pixel colors)
    pub data: Option<MapData>,
}

impl MinecraftPacket for ClientboundMapItemDataPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.map_id);
        buf.put_i8(self.scale);
        buf.put_u8(if self.locked { 1 } else { 0 });

        if !self.icons.is_empty() {
            buf.put_u8(1); // has icons
            write_varint(buf, self.icons.len() as i32);
            for icon in &self.icons {
                write_varint(buf, icon.icon_type as i32);
                buf.put_i8(icon.x);
                buf.put_i8(icon.z);
                buf.put_i8(icon.rotation);
                if let Some(ref name) = icon.display_name {
                    buf.put_u8(1);
                    write_string(buf, name);
                } else {
                    buf.put_u8(0);
                }
            }
        } else {
            buf.put_u8(0); // no icons
        }

        if let Some(ref data) = self.data {
            buf.put_u8(data.columns);
            buf.put_u8(data.rows);
            buf.put_u8(data.x);
            buf.put_u8(data.y);
            write_varint(buf, data.data.len() as i32);
            buf.put_slice(&data.data);
        } else {
            buf.put_u8(0); // no data
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let map_id = read_varint(buf)?;
        if buf.remaining() < 2 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "MapItemData packet too short".to_string(),
            ));
        }
        let scale = buf.get_i8();
        let locked = buf.get_u8() != 0;

        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "MapItemData packet too short for icons flag".to_string(),
            ));
        }
        let has_icons = buf.get_u8() != 0;

        let icons = if has_icons {
            let icon_count = read_varint(buf)? as usize;
            let mut icons = Vec::with_capacity(icon_count);
            for _ in 0..icon_count {
                let icon_type = MapIconType::from_id(read_varint(buf)?);
                if buf.remaining() < 3 {
                    return Err(crate::error::JavaProtocolError::Decoding(
                        "MapItemData packet too short for icon position".to_string(),
                    ));
                }
                let x = buf.get_i8();
                let z = buf.get_i8();
                let rotation = buf.get_i8();
                if buf.remaining() < 1 {
                    return Err(crate::error::JavaProtocolError::Decoding(
                        "MapItemData packet too short for icon name flag".to_string(),
                    ));
                }
                let has_name = buf.get_u8() != 0;
                let display_name = if has_name {
                    Some(read_string(buf)?)
                } else {
                    None
                };
                icons.push(MapIcon {
                    x,
                    z,
                    icon_type,
                    rotation,
                    display_name,
                });
            }
            icons
        } else {
            Vec::new()
        };

        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "MapItemData packet too short for data columns".to_string(),
            ));
        }
        let columns = buf.get_u8();
        let data = if columns > 0 {
            if buf.remaining() < 3 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "MapItemData packet too short for data dimensions".to_string(),
                ));
            }
            let rows = buf.get_u8();
            let x = buf.get_u8();
            let y = buf.get_u8();
            let data_len = read_varint(buf)? as usize;
            if buf.remaining() < data_len {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "MapItemData packet too short for color data".to_string(),
                ));
            }
            let data = buf.slice(..data_len).to_vec();
            buf.advance(data_len);
            Some(MapData {
                columns,
                rows,
                x,
                y,
                data,
            })
        } else {
            None
        };

        Ok(Self {
            map_id,
            scale,
            locked,
            icons,
            data,
        })
    }
}

// ============================================================================
// Move Minecart Packet
// ============================================================================

/// A lerp step for smooth minecart movement
#[derive(Debug, Clone, Default)]
pub struct MinecartStep {
    /// X position
    pub x: f64,
    /// Y position
    pub y: f64,
    /// Z position
    pub z: f64,
    /// Movement X
    pub mov_x: f64,
    /// Movement Y
    pub mov_y: f64,
    /// Movement Z
    pub mov_z: f64,
    /// Yaw rotation
    pub y_rot: f32,
    /// Pitch rotation
    pub x_rot: f32,
    /// Weight for interpolation
    pub weight: f32,
}

/// Move minecart packet
///
/// Reference: https://wiki.vg/Protocol#Entity_Movement
/// Ported from: ClientboundMoveMinecartPacket.java
#[derive(Debug, Clone)]
pub struct ClientboundMoveMinecartPacket {
    /// Entity ID
    pub entity_id: i32,
    /// Lerp steps for smooth movement
    pub lerp_steps: Vec<MinecartStep>,
}

impl MinecraftPacket for ClientboundMoveMinecartPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        write_varint(buf, self.lerp_steps.len() as i32);
        for step in &self.lerp_steps {
            buf.put_f64(step.x);
            buf.put_f64(step.y);
            buf.put_f64(step.z);
            buf.put_f64(step.mov_x);
            buf.put_f64(step.mov_y);
            buf.put_f64(step.mov_z);
            // Convert float rotation to byte (0-255 range)
            let y_rot = (step.y_rot * 256.0 / 360.0) as i8;
            let x_rot = (step.x_rot * 256.0 / 360.0) as i8;
            buf.put_i8(y_rot);
            buf.put_i8(x_rot);
            buf.put_f32(step.weight);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        let step_count = read_varint(buf)? as usize;
        let mut lerp_steps = Vec::with_capacity(step_count);
        for _ in 0..step_count {
            if buf.remaining() < 54 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "MoveMinecart packet too short for step".to_string(),
                ));
            }
            let x = buf.get_f64();
            let y = buf.get_f64();
            let z = buf.get_f64();
            let mov_x = buf.get_f64();
            let mov_y = buf.get_f64();
            let mov_z = buf.get_f64();
            let y_rot = buf.get_i8() as f32 * 360.0 / 256.0;
            let x_rot = buf.get_i8() as f32 * 360.0 / 256.0;
            let weight = buf.get_f32();
            lerp_steps.push(MinecartStep {
                x,
                y,
                z,
                mov_x,
                mov_y,
                mov_z,
                y_rot,
                x_rot,
                weight,
            });
        }
        Ok(Self { entity_id, lerp_steps })
    }
}

// ============================================================================
// Resource Pack Push Packet
// ============================================================================

/// Resource pack push packet
///
/// Reference: https://wiki.vg/Protocol#Resource_Pack_Push
/// Ported from: ClientboundResourcePackPushPacket.java
#[derive(Debug, Clone)]
pub struct ClientboundResourcePackPushPacket {
    /// Resource pack UUID
    pub id: uuid::Uuid,
    /// Resource pack URL
    pub url: String,
    /// Resource pack hash
    pub hash: String,
    /// Whether the pack is required
    pub required: bool,
    /// Optional prompt message (JSON text component)
    pub prompt: Option<String>,
}

impl MinecraftPacket for ClientboundResourcePackPushPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_u128(self.id.as_u128());
        write_string(buf, &self.url);
        write_string(buf, &self.hash);
        buf.put_u8(if self.required { 1 } else { 0 });
        if let Some(ref prompt) = self.prompt {
            buf.put_u8(1);
            write_string(buf, prompt);
        } else {
            buf.put_u8(0);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 16 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "ResourcePackPush packet too short for UUID".to_string(),
            ));
        }
        let id = uuid::Uuid::from_u128(buf.get_u128());
        let url = read_string(buf)?;
        let hash = read_string(buf)?;
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "ResourcePackPush packet too short for required flag".to_string(),
            ));
        }
        let required = buf.get_u8() != 0;
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "ResourcePackPush packet too short for prompt flag".to_string(),
            ));
        }
        let has_prompt = buf.get_u8() != 0;
        let prompt = if has_prompt {
            Some(read_string(buf)?)
        } else {
            None
        };
        Ok(Self {
            id,
            url,
            hash,
            required,
            prompt,
        })
    }
}

/// Statistic category
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/statistic/StatisticCategory.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum StatisticCategory {
    /// Blocks mined/broken
    BreakBlock = 0,
    /// Items crafted
    CraftItem = 1,
    /// Items used
    UseItem = 2,
    /// Items broken (tools/armor)
    BreakItem = 3,
    /// Items picked up
    PickedUpItem = 4,
    /// Items dropped
    DropItem = 5,
    /// Entities killed
    KillEntity = 6,
    /// Killed by entities
    KilledByEntity = 7,
    /// Custom statistics
    Custom = 8,
}

impl StatisticCategory {
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::BreakBlock),
            1 => Some(Self::CraftItem),
            2 => Some(Self::UseItem),
            3 => Some(Self::BreakItem),
            4 => Some(Self::PickedUpItem),
            5 => Some(Self::DropItem),
            6 => Some(Self::KillEntity),
            7 => Some(Self::KilledByEntity),
            8 => Some(Self::Custom),
            _ => None,
        }
    }
}

/// A statistic entry
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Statistic {
    /// The category
    pub category: StatisticCategory,
    /// The statistic ID (block/item/entity/custom stat ID)
    pub stat_id: i32,
}

/// Award stats packet - sends player statistics
///
/// Ported from: ClientboundAwardStatsPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundAwardStatsPacket.java
#[derive(Debug, Clone)]
pub struct ClientboundAwardStatsPacket {
    /// Statistics: (category, stat_id) -> value
    pub statistics: std::collections::HashMap<Statistic, i32>,
}

impl MinecraftPacket for ClientboundAwardStatsPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.statistics.len() as i32);
        for (stat, value) in &self.statistics {
            write_varint(buf, stat.category as i32);
            write_varint(buf, stat.stat_id);
            write_varint(buf, *value);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let count = read_varint(buf)?;
        let mut statistics = std::collections::HashMap::new();
        for _ in 0..count {
            let category_id = read_varint(buf)?;
            let category = StatisticCategory::from_id(category_id).ok_or_else(|| {
                crate::error::JavaProtocolError::Decoding(format!(
                    "Invalid statistic category: {category_id}"
                ))
            })?;
            let stat_id = read_varint(buf)?;
            let value = read_varint(buf)?;
            statistics.insert(Statistic { category, stat_id }, value);
        }
        Ok(Self { statistics })
    }
}

/// Block changed ack packet - acknowledges block prediction sequence
///
/// Ported from: ClientboundBlockChangedAckPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/player/ClientboundBlockChangedAckPacket.java
#[derive(Debug, Clone)]
pub struct ClientboundBlockChangedAckPacket {
    /// Prediction sequence number being acknowledged
    pub sequence: i32,
}

impl MinecraftPacket for ClientboundBlockChangedAckPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.sequence);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let sequence = read_varint(buf)?;
        Ok(Self { sequence })
    }
}

/// Select advancements tab packet - tells client to select a specific advancement tab
///
/// Ported from: ClientboundSelectAdvancementsTabPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundSelectAdvancementsTabPacket.java
#[derive(Debug, Clone)]
pub struct ClientboundSelectAdvancementsTabPacket {
    /// The ID of the tab to select (None to close/deselect)
    pub tab_id: Option<String>,
}

impl MinecraftPacket for ClientboundSelectAdvancementsTabPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        match &self.tab_id {
            Some(id) => {
                buf.put_u8(1); // present
                write_string(buf, id);
            }
            None => {
                buf.put_u8(0); // not present
            }
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let has_tab = buf.get_u8() != 0;
        let tab_id = if has_tab {
            Some(read_string(buf)?)
        } else {
            None
        };
        Ok(Self { tab_id })
    }
}

/// Container set data packet - updates a single property of an inventory
///
/// Ported from: ClientboundContainerSetDataPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/inventory/ClientboundContainerSetDataPacket.java
///
/// Game state packet ID: 19 (0x13)
#[derive(Debug, Clone)]
pub struct ClientboundContainerSetDataPacket {
    /// Container ID (window ID)
    pub container_id: i32,
    /// Property index
    pub property: i32,
    /// Property value
    pub value: i32,
}

impl MinecraftPacket for ClientboundContainerSetDataPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.container_id);
        buf.put_i16(self.property as i16);
        buf.put_i16(self.value as i16);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let container_id = read_varint(buf)?;
        if buf.remaining() < 4 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "ContainerSetData: insufficient data".to_string(),
            ));
        }
        let property = buf.get_i16() as i32;
        let value = buf.get_i16() as i32;
        Ok(Self {
            container_id,
            property,
            value,
        })
    }
}

/// Start configuration packet - triggers re-configuration phase
///
/// Ported from: ClientboundStartConfigurationPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundStartConfigurationPacket.java
///
/// Game state packet ID: 116 (0x74)
#[derive(Debug, Clone)]
pub struct ClientboundStartConfigurationPacket;

impl MinecraftPacket for ClientboundStartConfigurationPacket {
    fn serialize(&self, _: &mut BytesMut) {
        // No payload - marker packet per protocol spec
    }

    fn deserialize(_: &mut Bytes) -> Result<Self> {
        // No payload - marker packet per protocol spec
        Ok(Self)
    }
}

/// Open book packet - tells client to open a book in hand
///
/// Ported from: ClientboundOpenBookPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundOpenBookPacket.java
///
/// Game state packet ID: 56 (0x38)
#[derive(Debug, Clone)]
pub struct ClientboundOpenBookPacket {
    /// Which hand the book is in (0 = main hand, 1 = off hand)
    pub hand: i32,
}

impl MinecraftPacket for ClientboundOpenBookPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.hand);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let hand = read_varint(buf)?;
        Ok(Self { hand })
    }
}

/// Set cursor item packet - sets the item held by the cursor
///
/// Ported from: ClientboundSetCursorItemPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundSetCursorItemPacket.java
///
/// Game state packet ID: 94 (0x5E)
#[derive(Debug, Clone)]
pub struct ClientboundSetCursorItemPacket {
    /// The item held by the cursor
    pub item: ItemStackJava,
}

impl MinecraftPacket for ClientboundSetCursorItemPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_optional_item_stack(buf, &self.item);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let item = read_optional_item_stack(buf)?;
        Ok(Self { item })
    }
}

/// Set player inventory packet - sets a slot in the player's inventory
///
/// Ported from: ClientboundSetPlayerInventoryPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundSetPlayerInventoryPacket.java
///
/// Game state packet ID: 106 (0x6A)
#[derive(Debug, Clone)]
pub struct ClientboundSetPlayerInventoryPacket {
    /// The slot index
    pub slot: i32,
    /// The item in the slot
    pub item: ItemStackJava,
}

impl MinecraftPacket for ClientboundSetPlayerInventoryPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.slot);
        write_optional_item_stack(buf, &self.item);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let slot = read_varint(buf)?;
        let item = read_optional_item_stack(buf)?;
        Ok(Self { slot, item })
    }
}

/// Mount screen open packet - opens horse/mount inventory
///
/// Ported from: ClientboundHorseScreenOpenPacket.java (renamed from HorseScreenOpen to MountScreenOpen)
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/ClientboundHorseScreenOpenPacket.java
///
/// Game state packet ID: 40 (0x28)
#[derive(Debug, Clone)]
pub struct ClientboundMountScreenOpenPacket {
    /// Container ID
    pub container_id: i32,
    /// Entity ID of the mount
    pub entity_id: i32,
    /// Number of slots in the mount inventory
    pub slot_count: i32,
}

impl MinecraftPacket for ClientboundMountScreenOpenPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.container_id);
        write_varint(buf, self.entity_id);
        write_varint(buf, self.slot_count);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let container_id = read_varint(buf)?;
        let entity_id = read_varint(buf)?;
        let slot_count = read_varint(buf)?;
        Ok(Self {
            container_id,
            entity_id,
            slot_count,
        })
    }
}

/// Item cost for villager trades
///
/// Simplified version - components are skipped during parsing
#[derive(Debug, Clone, Default)]
pub struct TradeItemCost {
    /// Item registry ID
    pub item_id: i32,
    /// Item count
    pub count: i32,
}

/// A single villager trade offer
#[derive(Debug, Clone)]
pub struct VillagerTradeOffer {
    /// First input cost (required)
    pub cost_a: TradeItemCost,
    /// Result item
    pub result: ItemStackJava,
    /// Second input cost (optional)
    pub cost_b: Option<TradeItemCost>,
    /// Whether this trade is out of stock
    pub out_of_stock: bool,
    /// Number of times this trade has been used
    pub uses: i32,
    /// Maximum uses before restock needed
    pub max_uses: i32,
    /// Experience given to player
    pub xp: i32,
    /// Price adjustment from reputation/hero of the village
    pub special_price_diff: i32,
    /// Demand-based price multiplier
    pub price_multiplier: f32,
    /// Current demand level
    pub demand: i32,
}

/// Merchant offers packet - villager trade offers
///
/// Ported from: ClientboundMerchantOffersPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/inventory/ClientboundMerchantOffersPacket.java
///
/// Game state packet ID: 50 (0x32)
#[derive(Debug, Clone)]
pub struct ClientboundMerchantOffersPacket {
    /// Container ID for trading window
    pub container_id: i32,
    /// List of trade offers
    pub offers: Vec<VillagerTradeOffer>,
    /// Villager level (1-5)
    pub villager_level: i32,
    /// Villager experience points
    pub villager_xp: i32,
    /// Whether to show progress bar
    pub show_progress: bool,
    /// Whether villager can restock
    pub can_restock: bool,
}

/// Read an item cost (item_id, count, skip components)
///
/// ItemCost contains an "exact component matcher" which is a map of components
/// that must match for the trade to accept the item.
fn read_item_cost(buf: &mut Bytes) -> Result<TradeItemCost> {
    let item_id = read_varint(buf)?;
    let count = read_varint(buf)?;
    // Skip exact component matcher - read count and skip each component
    let component_count = read_varint(buf)? as usize;
    for _ in 0..component_count {
        let component_type = read_varint(buf)?;
        // Use proper component skipping from data module
        crate::data::skip_component_value(buf, component_type)
            .map_err(|e| crate::error::JavaProtocolError::Decoding(format!(
                "Failed to skip trade component {component_type}: {e}"
            )))?;
    }
    Ok(TradeItemCost { item_id, count })
}

/// Read optional item cost
fn read_optional_item_cost(buf: &mut Bytes) -> Result<Option<TradeItemCost>> {
    if buf.remaining() < 1 {
        return Err(crate::error::JavaProtocolError::Decoding(
            "ItemCost: insufficient data for present flag".to_string(),
        ));
    }
    let present = buf.get_u8() != 0;
    if present {
        Ok(Some(read_item_cost(buf)?))
    } else {
        Ok(None)
    }
}

impl MinecraftPacket for ClientboundMerchantOffersPacket {
    fn serialize(&self, _: &mut BytesMut) {
        // Serialization not implemented - we only receive this packet from server
        unimplemented!("MerchantOffers serialize not needed for client")
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let container_id = read_varint(buf)?;

        // Read list of offers
        let offer_count = read_varint(buf)? as usize;
        let mut offers = Vec::with_capacity(offer_count);

        for _ in 0..offer_count {
            let cost_a = read_item_cost(buf)?;
            let result = read_optional_item_stack(buf)?;
            let cost_b = read_optional_item_cost(buf)?;

            if buf.remaining() < 21 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "VillagerTrade: insufficient data".to_string(),
                ));
            }

            let out_of_stock = buf.get_u8() != 0;
            let uses = buf.get_i32();
            let max_uses = buf.get_i32();
            let xp = buf.get_i32();
            let special_price_diff = buf.get_i32();
            let price_multiplier = buf.get_f32();
            let demand = buf.get_i32();

            offers.push(VillagerTradeOffer {
                cost_a,
                result,
                cost_b,
                out_of_stock,
                uses,
                max_uses,
                xp,
                special_price_diff,
                price_multiplier,
                demand,
            });
        }

        let villager_level = read_varint(buf)?;
        let villager_xp = read_varint(buf)?;

        if buf.remaining() < 2 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "MerchantOffers: insufficient data for flags".to_string(),
            ));
        }

        let show_progress = buf.get_u8() != 0;
        let can_restock = buf.get_u8() != 0;

        Ok(Self {
            container_id,
            offers,
            villager_level,
            villager_xp,
            show_progress,
            can_restock,
        })
    }
}

/// Waypoint locator-bar operation.
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/waypoint/WaypointOperation.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaypointOperation {
    Track,
    Untrack,
    Update,
}

impl WaypointOperation {
    /// Ported from: `WaypointOperation.from(int)` -
    /// `VALUES[Math.floorMod(id, VALUES.length)]`.
    fn from_ordinal(id: i32) -> Self {
        match id.rem_euclid(3) {
            0 => Self::Track,
            1 => Self::Untrack,
            _ => Self::Update,
        }
    }

    fn ordinal(self) -> i32 {
        match self {
            Self::Track => 0,
            Self::Untrack => 1,
            Self::Update => 2,
        }
    }
}

/// Positional payload for a tracked waypoint.
///
/// Ported from: `Vec3iWaypointData`, `ChunkWaypointData`, `AzimuthWaypointData`, and the
/// `EMPTY` variant of `TrackedWaypoint.Type`
/// (org/geysermc/mcprotocollib/protocol/data/game/level/waypoint/).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WaypointData {
    Empty,
    Vec3i { x: i32, y: i32, z: i32 },
    Chunk { chunk_x: i32, chunk_z: i32 },
    Azimuth { angle: f32 },
}

/// Icon shown for a tracked waypoint.
///
/// Ported from: `TrackedWaypoint.Icon(Key style, Optional<Integer> color)`.
#[derive(Debug, Clone)]
pub struct WaypointIcon {
    /// Icon style resource location (e.g. `minecraft:default`).
    pub style: String,
    /// Optional ARGB color override. Wire only carries RGB (3 bytes); the alpha byte is
    /// always forced to `0xFF` on decode, matching
    /// `0xFF << 24 | (r & 0xFF) << 16 | (g & 0xFF) << 8 | (b & 0xFF)` in
    /// `ClientboundTrackedWaypointPacket(ByteBuf)`.
    pub color: Option<u32>,
}

/// Tracked waypoint track/untrack/update packet (Bedrock locator bar equivalent).
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundTrackedWaypointPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/level/ClientboundTrackedWaypointPacket.java
#[derive(Debug, Clone)]
pub struct ClientboundTrackedWaypointPacket {
    /// Track / untrack / update.
    pub operation: WaypointOperation,
    /// Waypoint identity: linked entity UUID (usually another tracked player).
    /// Exactly one of `uuid`/`id` is set, matching the leading boolean on the wire.
    pub uuid: Option<uuid::Uuid>,
    /// Waypoint identity: server-assigned free-form string id.
    /// Exactly one of `uuid`/`id` is set, matching the leading boolean on the wire.
    pub id: Option<String>,
    /// Waypoint marker icon.
    pub icon: WaypointIcon,
    /// Positional payload (`Empty` when the waypoint should not render).
    pub data: WaypointData,
}

impl MinecraftPacket for ClientboundTrackedWaypointPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.operation.ordinal());

        if let Some(uuid) = self.uuid {
            buf.put_u8(1);
            buf.put_u128(uuid.as_u128());
        } else {
            buf.put_u8(0);
            write_string(buf, self.id.as_deref().unwrap_or_default());
        }

        write_string(buf, &self.icon.style);
        if let Some(color) = self.icon.color {
            buf.put_u8(1);
            buf.put_u8((color >> 16) as u8);
            buf.put_u8((color >> 8) as u8);
            buf.put_u8(color as u8);
        } else {
            buf.put_u8(0);
        }

        match self.data {
            WaypointData::Empty => write_varint(buf, 0),
            WaypointData::Vec3i { x, y, z } => {
                write_varint(buf, 1);
                write_varint(buf, x);
                write_varint(buf, y);
                write_varint(buf, z);
            }
            WaypointData::Chunk { chunk_x, chunk_z } => {
                write_varint(buf, 2);
                write_varint(buf, chunk_x);
                write_varint(buf, chunk_z);
            }
            WaypointData::Azimuth { angle } => {
                write_varint(buf, 3);
                buf.put_f32(angle);
            }
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let operation = WaypointOperation::from_ordinal(read_varint(buf)?);

        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "TrackedWaypoint: missing identity flag".to_string(),
            ));
        }
        let has_uuid = buf.get_u8() != 0;
        let (uuid, id) = if has_uuid {
            if buf.remaining() < 16 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "TrackedWaypoint: incomplete UUID".to_string(),
                ));
            }
            (Some(uuid::Uuid::from_u128(buf.get_u128())), None)
        } else {
            (None, Some(read_string(buf)?))
        };

        let style = read_string(buf)?;

        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "TrackedWaypoint: missing color flag".to_string(),
            ));
        }
        let has_color = buf.get_u8() != 0;
        let color = if has_color {
            if buf.remaining() < 3 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "TrackedWaypoint: incomplete color".to_string(),
                ));
            }
            let r = buf.get_u8() as u32;
            let g = buf.get_u8() as u32;
            let b = buf.get_u8() as u32;
            Some(0xFF00_0000 | (r << 16) | (g << 8) | b)
        } else {
            None
        };

        let type_id = read_varint(buf)?;
        let data = match type_id {
            0 => WaypointData::Empty,
            1 => WaypointData::Vec3i {
                x: read_varint(buf)?,
                y: read_varint(buf)?,
                z: read_varint(buf)?,
            },
            2 => WaypointData::Chunk {
                chunk_x: read_varint(buf)?,
                chunk_z: read_varint(buf)?,
            },
            3 => {
                if buf.remaining() < 4 {
                    return Err(crate::error::JavaProtocolError::Decoding(
                        "TrackedWaypoint: incomplete azimuth angle".to_string(),
                    ));
                }
                WaypointData::Azimuth { angle: buf.get_f32() }
            }
            other => {
                return Err(crate::error::JavaProtocolError::Decoding(format!(
                    "TrackedWaypoint: unknown waypoint type {other}"
                )));
            }
        };

        Ok(Self {
            operation,
            uuid,
            id,
            icon: WaypointIcon { style, color },
            data,
        })
    }
}

/// Clear dialog packet - clears any open dialog
///
/// Game state packet (newer feature)
#[derive(Debug, Clone)]
pub struct ClientboundClearDialogPacket;

impl MinecraftPacket for ClientboundClearDialogPacket {
    fn serialize(&self, _: &mut BytesMut) {
        // No payload - marker packet per protocol spec
    }

    fn deserialize(_: &mut Bytes) -> Result<Self> {
        // No payload - marker packet per protocol spec
        Ok(Self)
    }
}

/// A dialog button
#[derive(Debug, Clone)]
pub struct DialogButton {
    /// Button text (component)
    pub text: String,
    /// Button ID/action
    pub id: String,
}

/// Show dialog game packet - displays a dialog during gameplay
///
/// Game state packet (newer feature)
#[derive(Debug, Clone)]
pub struct ClientboundShowDialogGamePacket {
    /// Dialog type key
    pub dialog_type: String,
    /// Dialog title (optional component)
    pub title: Option<String>,
    /// Dialog body text (optional component)
    pub body: Option<String>,
    /// Dialog buttons
    pub buttons: Vec<DialogButton>,
    /// Whether dialog can be closed with escape
    pub can_close_with_escape: bool,
}

impl MinecraftPacket for ClientboundShowDialogGamePacket {
    fn serialize(&self, _buf: &mut BytesMut) {
        unimplemented!("ShowDialogGame serialize not needed for client")
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let dialog_type = read_string(buf)?;

        // Read optional title
        let has_title = buf.get_u8() != 0;
        let title = if has_title {
            Some(read_string(buf)?)
        } else {
            None
        };

        // Read optional body
        let has_body = buf.get_u8() != 0;
        let body = if has_body {
            Some(read_string(buf)?)
        } else {
            None
        };

        // Read buttons
        let button_count = read_varint(buf)? as usize;
        let mut buttons = Vec::with_capacity(button_count);
        for _ in 0..button_count {
            let text = read_string(buf)?;
            let id = read_string(buf)?;
            buttons.push(DialogButton { text, id });
        }

        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "ShowDialogGame: missing can_close_with_escape".to_string(),
            ));
        }
        let can_close_with_escape = buf.get_u8() != 0;

        Ok(Self {
            dialog_type,
            title,
            body,
            buttons,
            can_close_with_escape,
        })
    }
}

// ============================================================================
// Configuration State Packets
// ============================================================================

/// Cookie request packet (Configuration state)
///
/// Requests a cookie value from the client.
#[derive(Debug, Clone)]
pub struct ClientboundCookieRequestPacket {
    /// Cookie key (resource location)
    pub key: String,
}

impl MinecraftPacket for ClientboundCookieRequestPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.key);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let key = read_string(buf)?;
        Ok(Self { key })
    }
}

/// Finish configuration packet (Configuration state)
///
/// Signals the end of configuration phase.
#[derive(Debug, Clone)]
pub struct ClientboundFinishConfigurationPacket;

impl MinecraftPacket for ClientboundFinishConfigurationPacket {
    fn serialize(&self, _: &mut BytesMut) {
        // No payload - marker packet per protocol spec
    }

    fn deserialize(_: &mut Bytes) -> Result<Self> {
        // No payload - marker packet per protocol spec
        Ok(Self)
    }
}

/// Select known packs packet (Configuration state)
///
/// Requests the client to select known data packs.
#[derive(Debug, Clone)]
pub struct ClientboundSelectKnownPacksPacket {
    /// List of known packs
    pub known_packs: Vec<KnownPackEntry>,
}

/// A known pack entry
#[derive(Debug, Clone)]
pub struct KnownPackEntry {
    /// Namespace (e.g., "minecraft")
    pub namespace: String,
    /// Pack ID
    pub id: String,
    /// Version string
    pub version: String,
}

impl MinecraftPacket for ClientboundSelectKnownPacksPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.known_packs.len() as i32);
        for pack in &self.known_packs {
            write_string(buf, &pack.namespace);
            write_string(buf, &pack.id);
            write_string(buf, &pack.version);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let count = read_varint(buf)? as usize;
        let mut known_packs = Vec::with_capacity(count);
        for _ in 0..count {
            let namespace = read_string(buf)?;
            let id = read_string(buf)?;
            let version = read_string(buf)?;
            known_packs.push(KnownPackEntry { namespace, id, version });
        }
        Ok(Self { known_packs })
    }
}

/// A registry entry (identifier + optional NBT data)
#[derive(Debug, Clone)]
pub struct RegistryEntry {
    /// Entry identifier (e.g., "minecraft:plains")
    pub id: String,
    /// Optional NBT data for this entry
    pub data: Option<NbtValue>,
}

/// Registry data packet (Configuration state)
///
/// Contains registry entries for biomes, dimensions, etc.
#[derive(Debug, Clone)]
pub struct ClientboundRegistryDataPacket {
    /// Registry identifier (e.g., "minecraft:worldgen/biome")
    pub registry_id: String,
    /// Registry entries
    pub entries: Vec<RegistryEntry>,
}

impl MinecraftPacket for ClientboundRegistryDataPacket {
    fn serialize(&self, _buf: &mut BytesMut) {
        unimplemented!("RegistryData serialize not needed for client")
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let registry_id = read_string(buf)?;
        let entry_count = read_varint(buf)? as usize;

        let mut entries = Vec::with_capacity(entry_count);
        for _ in 0..entry_count {
            let id = read_string(buf)?;
            // Format: boolean hasData, then if true: NBT tag type + NBT payload (nameless)
            // Based on MCProtocolLib: readNullable(buf, MinecraftTypes::readCompoundTag)
            let has_data = buf.get_u8() != 0;
            let data = if !has_data {
                // No data for this entry
                None
            } else {
                // Read NBT: tag type byte followed by nameless NBT payload
                let tag_type = buf.get_u8();
                if tag_type == 0 {
                    // TAG_End means null/empty
                    None
                } else {
                    // Consume NBT payload bytes; registry NBT handled by translation layer
                    crate::data::skip_nbt_payload(buf, tag_type)
                        .map_err(|e| crate::error::JavaProtocolError::Decoding(format!(
                            "Failed to skip registry NBT (type {tag_type}): {e}"
                        )))?;
                    // Return empty compound marker - signals data presence
                    Some(NbtValue::Compound(Default::default()))
                }
            };
            entries.push(RegistryEntry { id, data });
        }

        Ok(Self {
            registry_id,
            entries,
        })
    }
}

/// Update enabled features packet (Configuration state)
///
/// Lists enabled feature flags.
#[derive(Debug, Clone)]
pub struct ClientboundUpdateEnabledFeaturesPacket {
    /// List of enabled feature identifiers
    pub features: Vec<String>,
}

impl MinecraftPacket for ClientboundUpdateEnabledFeaturesPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.features.len() as i32);
        for feature in &self.features {
            write_string(buf, feature);
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let count = read_varint(buf)? as usize;
        let mut features = Vec::with_capacity(count);
        for _ in 0..count {
            features.push(read_string(buf)?);
        }
        Ok(Self { features })
    }
}

/// Store cookie packet (Configuration state)
///
/// Stores a cookie value on the client.
#[derive(Debug, Clone)]
pub struct ClientboundStoreCookiePacket {
    /// Cookie key
    pub key: String,
    /// Cookie value
    pub value: Vec<u8>,
}

impl MinecraftPacket for ClientboundStoreCookiePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.key);
        write_varint(buf, self.value.len() as i32);
        buf.extend_from_slice(&self.value);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let key = read_string(buf)?;
        let len = read_varint(buf)? as usize;
        if buf.remaining() < len {
            return Err(crate::error::JavaProtocolError::Decoding(
                "StoreCookie: insufficient data for value".to_string(),
            ));
        }
        let value = buf.copy_to_bytes(len).to_vec();
        Ok(Self { key, value })
    }
}

/// Server links packet (Configuration state)
///
/// Provides server-specific links (website, support, etc.)
#[derive(Debug, Clone)]
pub struct ClientboundServerLinksPacket {
    /// List of server links
    pub links: Vec<ServerLinkEntry>,
}

/// A server link entry
#[derive(Debug, Clone)]
pub struct ServerLinkEntry {
    /// Link type (built-in or custom)
    pub link_type: ServerLinkType,
    /// Link URL
    pub url: String,
}

/// Server link type
#[derive(Debug, Clone)]
pub enum ServerLinkType {
    /// Built-in link type (0-7)
    BuiltIn(i32),
    /// Custom link with label
    Custom(String),
}

impl MinecraftPacket for ClientboundServerLinksPacket {
    fn serialize(&self, _buf: &mut BytesMut) {
        unimplemented!("ServerLinks serialize not needed for client")
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let count = read_varint(buf)? as usize;
        let mut links = Vec::with_capacity(count);
        for _ in 0..count {
            let is_builtin = buf.get_u8() != 0;
            let link_type = if is_builtin {
                ServerLinkType::BuiltIn(read_varint(buf)?)
            } else {
                ServerLinkType::Custom(read_string(buf)?)
            };
            let url = read_string(buf)?;
            links.push(ServerLinkEntry { link_type, url });
        }
        Ok(Self { links })
    }
}

/// Code of conduct packet (Configuration state)
///
/// Requests acceptance of server's code of conduct.
#[derive(Debug, Clone)]
pub struct ClientboundCodeOfConductPacket {
    /// Code of conduct text (component)
    pub content: String,
}

impl MinecraftPacket for ClientboundCodeOfConductPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_string(buf, &self.content);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let content = read_string(buf)?;
        Ok(Self { content })
    }
}

/// Show dialog configuration packet (Configuration state)
///
/// Shows a dialog during configuration phase.
#[derive(Debug, Clone)]
pub struct ClientboundShowDialogConfigurationPacket {
    /// Dialog type key
    pub dialog_type: String,
    /// Dialog title
    pub title: Option<String>,
    /// Dialog body
    pub body: Option<String>,
    /// Dialog buttons
    pub buttons: Vec<DialogButton>,
    /// Can close with escape
    pub can_close_with_escape: bool,
}

impl MinecraftPacket for ClientboundShowDialogConfigurationPacket {
    fn serialize(&self, _buf: &mut BytesMut) {
        unimplemented!("ShowDialogConfiguration serialize not needed for client")
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let dialog_type = read_string(buf)?;
        let has_title = buf.get_u8() != 0;
        let title = if has_title { Some(read_string(buf)?) } else { None };
        let has_body = buf.get_u8() != 0;
        let body = if has_body { Some(read_string(buf)?) } else { None };
        let button_count = read_varint(buf)? as usize;
        let mut buttons = Vec::with_capacity(button_count);
        for _ in 0..button_count {
            let text = read_string(buf)?;
            let id = read_string(buf)?;
            buttons.push(DialogButton { text, id });
        }
        let can_close_with_escape = buf.get_u8() != 0;
        Ok(Self {
            dialog_type,
            title,
            body,
            buttons,
            can_close_with_escape,
        })
    }
}

// ============================================================================
// Recipe Book Packets (Game state)
// ============================================================================

/// Recipe book add packet (ID 72)
///
/// Adds recipes to the player's recipe book.
/// Ported from: ClientboundRecipeBookAddPacket.java
#[derive(Debug, Clone)]
pub struct ClientboundRecipeBookAddPacket {
    /// Recipes to add
    pub entries: Vec<RecipeBookEntry>,
    /// Whether to replace existing recipes
    pub replace: bool,
}

/// A recipe book entry
#[derive(Debug, Clone)]
pub struct RecipeBookEntry {
    /// Recipe network ID
    pub id: i32,
    /// Recipe display data
    pub display: RecipeDisplayData,
    /// Group for recipe book organization
    pub group: Option<i32>,
    /// Category in the recipe book
    pub category: i32,
    /// Crafting requirements (tags/item-sets a player must have unlocked to see this recipe),
    /// `None` if the server didn't send any (matches Java's `Optional<List<HolderSet>>`).
    pub crafting_requirements: Option<Vec<HolderSet>>,
    /// Whether to show a toast notification
    pub notify: bool,
    /// Whether to highlight the recipe
    pub highlight: bool,
}

/// Recipe display variants for the recipe book
#[derive(Debug, Clone)]
pub enum RecipeDisplayData {
    /// Shaped crafting recipe
    Shaped {
        width: i32,
        height: i32,
        ingredients: Vec<SlotDisplayData>,
        result: SlotDisplayData,
        crafting_station: SlotDisplayData,
    },
    /// Shapeless crafting recipe
    Shapeless {
        ingredients: Vec<SlotDisplayData>,
        result: SlotDisplayData,
        crafting_station: SlotDisplayData,
    },
    /// Furnace/smelting recipe
    Furnace {
        ingredient: SlotDisplayData,
        fuel: SlotDisplayData,
        result: SlotDisplayData,
        crafting_station: SlotDisplayData,
    },
    /// Stonecutter recipe
    Stonecutter {
        input: SlotDisplayData,
        result: SlotDisplayData,
        crafting_station: SlotDisplayData,
    },
    /// Smithing recipe
    Smithing {
        template: SlotDisplayData,
        base: SlotDisplayData,
        addition: SlotDisplayData,
        result: SlotDisplayData,
        crafting_station: SlotDisplayData,
    },
}

/// Slot display data for recipes
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/recipe/display/slot/RecipeSlotType.java
/// (and its per-variant `SlotDisplay` implementations)
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/recipe/display/slot/RecipeSlotType.java
///
/// Protocol 775 (26.1) added three new variants (`WithAnyPotion`, `OnlyWithComponent`, `Dyed`),
/// which shifted every wire ordinal after `AnyFuel` - see `read_slot_display` for the exact
/// new ordinal table (matches `RecipeSlotType`'s declaration order, which determines the wire
/// `ordinal()`, not the order Java's `switch` statement happens to list cases in).
#[derive(Debug, Clone)]
pub enum SlotDisplayData {
    /// Empty slot
    Empty,
    /// Any fuel item
    AnyFuel,
    /// Any potion of the wrapped display's base item (e.g. any tipped arrow)
    ///
    /// Ported from: WithAnyPotionSlotDisplay.java (new in 26.1)
    WithAnyPotion(Box<SlotDisplayData>),
    /// Only shown if the current item stack has a given data component present
    ///
    /// Ported from: OnlyWithComponentSlotDisplay.java (new in 26.1)
    OnlyWithComponent {
        source: Box<SlotDisplayData>,
        /// `DataComponentType<?>` ID (see `DataComponentTypes.from(int)` in MCProtocolLib) -
        /// stored as a raw registry ID, matching this codebase's existing convention of not
        /// modeling every `DataComponentType` variant (see `data::component`'s doc).
        component_id: i32,
    },
    /// Specific item by ID
    Item(i32),
    /// Item stack with count (components skipped during parsing)
    ItemStack { item_id: i32, count: i32 },
    /// Tag reference
    Tag(String),
    /// Dyes the target display with the given dye
    ///
    /// Ported from: DyedSlotDisplay.java (new in 26.1)
    Dyed {
        dye: Box<SlotDisplayData>,
        target: Box<SlotDisplayData>,
    },
    /// Smithing trim result
    ///
    /// Ported from: SmithingTrimDemoSlotDisplay.java
    SmithingTrim {
        base: Box<SlotDisplayData>,
        material: Box<SlotDisplayData>,
        /// Holder<TrimPattern> - either registry ID or custom pattern
        pattern: TrimPatternHolder,
    },
    /// With remainder
    WithRemainder {
        input: Box<SlotDisplayData>,
        remainder: Box<SlotDisplayData>,
    },
    /// Composite (multiple options)
    Composite(Vec<SlotDisplayData>),
}

/// Holder for TrimPattern - either a registry reference or custom data
///
/// Ported from: Holder<ArmorTrim.TrimPattern> in MCProtocolLib
///
/// Also reused (via [`read_trim_pattern_holder`]) by `data::component`'s parsing of the
/// `DataComponentTypes.TRIM` item component (`ArmorTrim.pattern()`) - both call sites read the
/// exact same Java type (`Holder<ArmorTrim.TrimPattern>`), so this is the single Rust
/// representation of it rather than two independently-maintained copies.
#[derive(Debug, Clone, PartialEq)]
pub enum TrimPatternHolder {
    /// Reference to a registry entry by ID
    RegistryId(i32),
    /// Custom trim pattern with inline data
    Custom(TrimPattern),
}

/// Custom trim pattern data
///
/// Ported from: ArmorTrim.TrimPattern in MCProtocolLib
#[derive(Debug, Clone, PartialEq)]
pub struct TrimPattern {
    /// Asset ID (resource location like "minecraft:coast")
    pub asset_id: String,
    /// Description text component (NBT encoded, skipped during parsing)
    pub description: Vec<u8>,
    /// Whether this is a decal pattern
    pub decal: bool,
}

impl MinecraftPacket for ClientboundRecipeBookAddPacket {
    fn serialize(&self, _buf: &mut BytesMut) {
        unimplemented!("RecipeBookAdd serialize not needed for client")
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let count = read_varint(buf)? as usize;
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            let id = read_varint(buf)?;
            let display = read_recipe_display(buf)?;
            // Ported from: `ClientboundRecipeBookAddPacket(ByteBuf)` - `group` is a single VarInt
            // (0 = `OptionalInt.empty()`, otherwise the value minus 1), NOT a separate
            // presence-boolean-then-VarInt pair.
            let group_raw = read_varint(buf)?;
            let group = if group_raw == 0 { None } else { Some(group_raw - 1) };
            let category = read_varint(buf)?;
            // `craftingRequirements`: `MinecraftTypes.readNullable(in, buf1 ->
            // MinecraftTypes.readList(buf1, MinecraftTypes::readHolderSet))` - a presence
            // boolean, then (if present) a VarInt-counted list of `HolderSet`s.
            let has_crafting_requirements = buf.get_u8() != 0;
            let crafting_requirements = if has_crafting_requirements {
                let req_count = read_varint(buf)? as usize;
                let mut reqs = Vec::with_capacity(req_count);
                for _ in 0..req_count {
                    reqs.push(read_holder_set(buf)?);
                }
                Some(reqs)
            } else {
                None
            };
            let flags = buf.get_u8();
            let notify = (flags & 0x01) != 0;
            let highlight = (flags & 0x02) != 0;
            entries.push(RecipeBookEntry {
                id,
                display,
                group,
                category,
                crafting_requirements,
                notify,
                highlight,
            });
        }
        let replace = buf.get_u8() != 0;
        Ok(Self { entries, replace })
    }
}

/// Read a slot display from the wire
///
/// Ported from: MinecraftTypes.readSlotDisplay() in MCProtocolLib
///
/// Wire ordinals below match `RecipeSlotType`'s Java declaration order (protocol 775 / 26.1):
/// `EMPTY(0), ANY_FUEL(1), WITH_ANY_POTION(2), ONLY_WITH_COMPONENT(3), ITEM(4), ITEM_STACK(5),
/// TAG(6), DYED(7), SMITHING_TRIM(8), WITH_REMAINDER(9), COMPOSITE(10)`. This is a re-ordering
/// from protocol 774, which had only the 8 variants without `WITH_ANY_POTION`/
/// `ONLY_WITH_COMPONENT`/`DYED` (and a different subsequent ordinal assignment).
fn read_slot_display(buf: &mut Bytes) -> Result<SlotDisplayData> {
    let display_type = read_varint(buf)?;
    match display_type {
        0 => Ok(SlotDisplayData::Empty),
        1 => Ok(SlotDisplayData::AnyFuel),
        2 => {
            // WITH_ANY_POTION: wrapped display
            // Ported from: WithAnyPotionSlotDisplay.java
            let display = Box::new(read_slot_display(buf)?);
            Ok(SlotDisplayData::WithAnyPotion(display))
        }
        3 => {
            // ONLY_WITH_COMPONENT: source display + DataComponentType<?> ID
            // Ported from: OnlyWithComponentSlotDisplay.java
            let source = Box::new(read_slot_display(buf)?);
            let component_id = read_varint(buf)?;
            Ok(SlotDisplayData::OnlyWithComponent { source, component_id })
        }
        4 => {
            // ITEM: just item ID
            let item_id = read_varint(buf)?;
            Ok(SlotDisplayData::Item(item_id))
        }
        5 => {
            // ITEM_STACK: reads with readItemStackTemplate (protocol 775 / 26.1)
            // Format: item_id (VarInt), count (VarInt), DataComponentPatch - always present,
            // no "empty" sentinel (unlike the old readOptionalItemStack format).
            // Ported from: MinecraftTypes.readItemStackTemplate in MCProtocolLib
            let item_id = read_varint(buf)?;
            let count = read_varint(buf)?;
            // Skip DataComponentPatch using the component module's skip function
            crate::data::skip_data_component_patch(buf)
                .map_err(|e| crate::error::JavaProtocolError::Decoding(
                    format!("Failed to skip item stack components: {:?}", e)
                ))?;
            Ok(SlotDisplayData::ItemStack { item_id, count })
        }
        6 => {
            // TAG: resource location
            let tag = read_string(buf)?;
            Ok(SlotDisplayData::Tag(tag))
        }
        7 => {
            // DYED: dye display + target display
            // Ported from: DyedSlotDisplay.java
            let dye = Box::new(read_slot_display(buf)?);
            let target = Box::new(read_slot_display(buf)?);
            Ok(SlotDisplayData::Dyed { dye, target })
        }
        8 => {
            // SMITHING_TRIM: base + material + Holder<TrimPattern>
            // Ported from: SmithingTrimDemoSlotDisplay in MCProtocolLib
            let base = Box::new(read_slot_display(buf)?);
            let material = Box::new(read_slot_display(buf)?);
            // Read Holder<TrimPattern>
            // Format: VarInt registryId (0 = custom with inline data, >0 = registry ID + 1)
            let pattern = read_trim_pattern_holder(buf)?;
            Ok(SlotDisplayData::SmithingTrim { base, material, pattern })
        }
        9 => {
            // WITH_REMAINDER
            let input = Box::new(read_slot_display(buf)?);
            let remainder = Box::new(read_slot_display(buf)?);
            Ok(SlotDisplayData::WithRemainder { input, remainder })
        }
        10 => {
            // COMPOSITE
            let count = read_varint(buf)? as usize;
            let mut options = Vec::with_capacity(count);
            for _ in 0..count {
                options.push(read_slot_display(buf)?);
            }
            Ok(SlotDisplayData::Composite(options))
        }
        _ => Err(crate::error::JavaProtocolError::Decoding(
            format!("Unknown slot display type: {display_type}")
        )),
    }
}

#[cfg(test)]
mod slot_display_775_tests {
    //! Coverage for the 3 new `SlotDisplayData` variants (`WithAnyPotion`,
    //! `OnlyWithComponent`, `Dyed`) and the `ItemStack` variant's format switch to
    //! `readItemStackTemplate`, both new in protocol 775 (26.1).

    use super::{read_slot_display, SlotDisplayData};
    use crate::packet::write_varint;
    use bytes::{Bytes, BytesMut};

    fn empty_slot_display(buf: &mut BytesMut) {
        write_varint(buf, 0); // EMPTY
    }

    #[test]
    fn with_any_potion_wraps_inner_display() {
        let mut buf = BytesMut::new();
        write_varint(&mut buf, 2); // WITH_ANY_POTION
        empty_slot_display(&mut buf); // inner display
        let mut frozen: Bytes = buf.freeze();
        let display = read_slot_display(&mut frozen).expect("should decode");
        match display {
            SlotDisplayData::WithAnyPotion(inner) => assert!(matches!(*inner, SlotDisplayData::Empty)),
            other => panic!("expected WithAnyPotion, got {other:?}"),
        }
    }

    #[test]
    fn only_with_component_reads_source_and_component_id() {
        let mut buf = BytesMut::new();
        write_varint(&mut buf, 3); // ONLY_WITH_COMPONENT
        empty_slot_display(&mut buf); // source
        write_varint(&mut buf, 54); // component id (e.g. TRIM's old id, value is opaque here)
        let mut frozen: Bytes = buf.freeze();
        let display = read_slot_display(&mut frozen).expect("should decode");
        match display {
            SlotDisplayData::OnlyWithComponent { source, component_id } => {
                assert!(matches!(*source, SlotDisplayData::Empty));
                assert_eq!(component_id, 54);
            }
            other => panic!("expected OnlyWithComponent, got {other:?}"),
        }
    }

    #[test]
    fn dyed_reads_dye_and_target_displays() {
        let mut buf = BytesMut::new();
        write_varint(&mut buf, 7); // DYED
        write_varint(&mut buf, 4); // dye: ITEM
        write_varint(&mut buf, 11); // dye item id
        empty_slot_display(&mut buf); // target
        let mut frozen: Bytes = buf.freeze();
        let display = read_slot_display(&mut frozen).expect("should decode");
        match display {
            SlotDisplayData::Dyed { dye, target } => {
                assert!(matches!(*dye, SlotDisplayData::Item(11)));
                assert!(matches!(*target, SlotDisplayData::Empty));
            }
            other => panic!("expected Dyed, got {other:?}"),
        }
    }

    #[test]
    fn item_stack_uses_id_first_template_format_not_count_first() {
        // readItemStackTemplate (775/26.1): id (VarInt), count (VarInt), component patch -
        // always present, unlike the old readOptionalItemStack (count-first, count<=0 = empty).
        let mut buf = BytesMut::new();
        write_varint(&mut buf, 5); // ITEM_STACK
        write_varint(&mut buf, 42); // item id
        write_varint(&mut buf, 3); // count
        write_varint(&mut buf, 0); // data component patch: 0 non-null
        write_varint(&mut buf, 0); // data component patch: 0 null
        let mut frozen: Bytes = buf.freeze();
        let display = read_slot_display(&mut frozen).expect("should decode");
        match display {
            SlotDisplayData::ItemStack { item_id, count } => {
                assert_eq!(item_id, 42);
                assert_eq!(count, 3);
            }
            other => panic!("expected ItemStack, got {other:?}"),
        }
    }

    #[test]
    fn unknown_ordinal_still_errors() {
        let mut buf = BytesMut::new();
        write_varint(&mut buf, 99);
        let mut frozen: Bytes = buf.freeze();
        assert!(read_slot_display(&mut frozen).is_err());
    }
}

/// Read a Holder<TrimPattern> from the wire
///
/// Ported from: MinecraftTypes.readHolder with ItemTypes.readTrimPattern in MCProtocolLib
///
/// Format:
/// - VarInt registryId: 0 = custom (inline data follows), >0 = registry ID (value - 1)
/// - If custom: assetId (string), description (NBT component), decal (bool)
pub(crate) fn read_trim_pattern_holder(buf: &mut Bytes) -> Result<TrimPatternHolder> {
    let registry_id = read_varint(buf)?;
    if registry_id == 0 {
        // Custom pattern with inline data
        let asset_id = read_string(buf)?;
        // Description is an NBT-encoded text component. `skip_nbt` only advances the
        // cursor, so snapshot the buffer first and slice out exactly the bytes it
        // consumed - `Bytes::clone`/`slice` are cheap (ref-counted, no copy).
        let before_description = buf.clone();
        let start_len = buf.len();
        crate::data::skip_nbt(buf)
            .map_err(|e| crate::error::JavaProtocolError::Decoding(
                format!("Failed to skip trim pattern description: {:?}", e)
            ))?;
        let consumed = start_len - buf.len();
        let description = before_description.slice(0..consumed).to_vec();

        if !buf.has_remaining() {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Trim pattern missing decal field".to_string()
            ));
        }
        let decal = buf.get_u8() != 0;

        Ok(TrimPatternHolder::Custom(TrimPattern {
            asset_id,
            description,
            decal,
        }))
    } else {
        // Registry reference (ID is registryId - 1)
        Ok(TrimPatternHolder::RegistryId(registry_id - 1))
    }
}

/// Read a recipe display from the wire
///
/// Ported from: `MinecraftTypes.readRecipeDisplay()`. Ordinals match `RecipeDisplayType`:
/// CRAFTING_SHAPELESS(0), CRAFTING_SHAPED(1), FURNACE(2), STONECUTTER(3), SMITHING(4) - note
/// SHAPELESS is 0 and SHAPED is 1 (previously swapped here, causing every `ClientboundRecipeBookAddPacket`
/// entry using either type to desync on ingredient count / width-height parsing).
fn read_recipe_display(buf: &mut Bytes) -> Result<RecipeDisplayData> {
    let display_type = read_varint(buf)?;
    match display_type {
        0 => {
            // Shapeless
            let ingredient_count = read_varint(buf)? as usize;
            let mut ingredients = Vec::with_capacity(ingredient_count);
            for _ in 0..ingredient_count {
                ingredients.push(read_slot_display(buf)?);
            }
            let result = read_slot_display(buf)?;
            let crafting_station = read_slot_display(buf)?;
            Ok(RecipeDisplayData::Shapeless { ingredients, result, crafting_station })
        }
        1 => {
            // Shaped
            let width = read_varint(buf)?;
            let height = read_varint(buf)?;
            let ingredient_count = read_varint(buf)? as usize;
            let mut ingredients = Vec::with_capacity(ingredient_count);
            for _ in 0..ingredient_count {
                ingredients.push(read_slot_display(buf)?);
            }
            let result = read_slot_display(buf)?;
            let crafting_station = read_slot_display(buf)?;
            Ok(RecipeDisplayData::Shaped { width, height, ingredients, result, crafting_station })
        }
        2 => {
            // Furnace
            let ingredient = read_slot_display(buf)?;
            let fuel = read_slot_display(buf)?;
            let result = read_slot_display(buf)?;
            let crafting_station = read_slot_display(buf)?;
            Ok(RecipeDisplayData::Furnace { ingredient, fuel, result, crafting_station })
        }
        3 => {
            // Stonecutter
            let input = read_slot_display(buf)?;
            let result = read_slot_display(buf)?;
            let crafting_station = read_slot_display(buf)?;
            Ok(RecipeDisplayData::Stonecutter { input, result, crafting_station })
        }
        4 => {
            // Smithing
            let template = read_slot_display(buf)?;
            let base = read_slot_display(buf)?;
            let addition = read_slot_display(buf)?;
            let result = read_slot_display(buf)?;
            let crafting_station = read_slot_display(buf)?;
            Ok(RecipeDisplayData::Smithing { template, base, addition, result, crafting_station })
        }
        _ => Err(crate::error::JavaProtocolError::Decoding(
            format!("Unknown recipe display type: {display_type}")
        )),
    }
}

/// Recipe book remove packet (ID 73)
///
/// Removes recipes from the player's recipe book.
#[derive(Debug, Clone)]
pub struct ClientboundRecipeBookRemovePacket {
    /// Recipe IDs to remove
    pub recipes: Vec<i32>,
}

impl MinecraftPacket for ClientboundRecipeBookRemovePacket {
    fn serialize(&self, _buf: &mut BytesMut) {
        unimplemented!("RecipeBookRemove serialize not needed for client")
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let count = read_varint(buf)? as usize;
        let mut recipes = Vec::with_capacity(count);
        for _ in 0..count {
            recipes.push(read_varint(buf)?);
        }
        Ok(Self { recipes })
    }
}

// ============================================================================
// Advancement Packets (Game state)
// ============================================================================

/// Update advancements packet (ID 128)
///
/// Updates the player's advancement progress.
#[derive(Debug, Clone)]
pub struct ClientboundUpdateAdvancementsPacket {
    /// Whether to reset all advancements
    pub reset: bool,
    /// Advancements to add
    pub advancements: Vec<AdvancementData>,
    /// Advancement IDs to remove
    pub removed: Vec<String>,
    /// Progress updates (advancement ID -> criteria progress)
    pub progress: Vec<(String, Vec<CriterionProgress>)>,
}

/// Advancement data
#[derive(Debug, Clone)]
pub struct AdvancementData {
    /// Advancement ID
    pub id: String,
    /// Parent advancement ID
    pub parent: Option<String>,
    /// Display data
    pub display: Option<AdvancementDisplayDataProto>,
    /// Requirements (AND of ORs) - each inner Vec is an OR group, outer Vec is AND
    pub requirements: Vec<Vec<String>>,
    /// Whether to send telemetry
    pub sends_telemetry: bool,
}

/// Advancement display data (protocol version)
#[derive(Debug, Clone)]
pub struct AdvancementDisplayDataProto {
    /// Title (chat component JSON)
    pub title: String,
    /// Description (chat component JSON)
    pub description: String,
    /// Icon item ID
    pub icon_item_id: i32,
    /// Frame type (task=0, challenge=1, goal=2)
    pub frame_type: i32,
    /// Display flags
    pub flags: i32,
    /// Background texture (for root advancements)
    pub background: Option<String>,
    /// X position
    pub x: f32,
    /// Y position
    pub y: f32,
}

/// Criterion progress
#[derive(Debug, Clone)]
pub struct CriterionProgress {
    /// Criterion name
    pub criterion: String,
    /// Achievement date (epoch millis) or None if not achieved
    pub achieved: Option<i64>,
}

impl MinecraftPacket for ClientboundUpdateAdvancementsPacket {
    fn serialize(&self, _buf: &mut BytesMut) {
        unimplemented!("UpdateAdvancements serialize not needed for client")
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let reset = buf.get_u8() != 0;

        // Read advancements
        let advancement_count = read_varint(buf)? as usize;
        let mut advancements = Vec::with_capacity(advancement_count);
        for _ in 0..advancement_count {
            let id = read_string(buf)?;
            let has_parent = buf.get_u8() != 0;
            let parent = if has_parent { Some(read_string(buf)?) } else { None };

            let has_display = buf.get_u8() != 0;
            let display = if has_display {
                // Title and Description are NBT-encoded text components (not plain strings!).
                // Parse the NBT into a value tree and convert it to the JSON text-component
                // string representation used elsewhere in this codebase (e.g.
                // `MessageTranslator::convert_message`) - the caller (advancement toast
                // translator) resolves this JSON into legacy-formatted Bedrock text at send
                // time, matching Java's `MessageTranslator.convertMessage(Component, locale)`.
                let title_tag = crate::data::read_nbt(buf)
                    .map_err(|e| crate::error::JavaProtocolError::Decoding(format!("Failed to read title component: {:?}", e)))?;
                let title = crate::data::NbtComponentSerializer::tag_component_to_json(&title_tag);

                let description_tag = crate::data::read_nbt(buf)
                    .map_err(|e| crate::error::JavaProtocolError::Decoding(format!("Failed to read description component: {:?}", e)))?;
                let description = crate::data::NbtComponentSerializer::tag_component_to_json(&description_tag);

                // Icon ItemStack - protocol 775 (26.1) switched this field from
                // `MinecraftTypes.readOptionalItemStack` to `MinecraftTypes.readItemStackTemplate`
                // (id-first, always present, no "empty" sentinel). We skip it since we just need
                // to advance the buffer correctly.
                let icon_item_id = {
                    crate::data::skip_item_stack_template(buf)
                        .map_err(|e| crate::error::JavaProtocolError::Decoding(format!("Failed to skip icon item: {:?}", e)))?;
                    0 // We don't actually need the item ID
                };
                let frame_type = read_varint(buf)?;
                let flags = buf.get_i32();
                let background = if (flags & 0x1) != 0 { Some(read_string(buf)?) } else { None };
                let x = buf.get_f32();
                let y = buf.get_f32();
                Some(AdvancementDisplayDataProto {
                    title,
                    description,
                    icon_item_id,
                    frame_type,
                    flags,
                    background,
                    x,
                    y,
                })
            } else {
                None
            };

            // Requirements: List<List<String>> (AND of ORs)
            let req_count = read_varint(buf)? as usize;
            let mut requirements = Vec::with_capacity(req_count);
            for _ in 0..req_count {
                let inner_count = read_varint(buf)? as usize;
                let mut inner = Vec::with_capacity(inner_count);
                for _ in 0..inner_count {
                    inner.push(read_string(buf)?);
                }
                requirements.push(inner);
            }

            let sends_telemetry = buf.get_u8() != 0;

            advancements.push(AdvancementData {
                id,
                parent,
                display,
                requirements,
                sends_telemetry,
            });
        }

        // Read removed advancement IDs
        let removed_count = read_varint(buf)? as usize;
        let mut removed = Vec::with_capacity(removed_count);
        for _ in 0..removed_count {
            removed.push(read_string(buf)?);
        }

        // Read progress
        let progress_count = read_varint(buf)? as usize;
        let mut progress = Vec::with_capacity(progress_count);
        for _ in 0..progress_count {
            let advancement_id = read_string(buf)?;
            let criteria_count = read_varint(buf)? as usize;
            let mut criteria_progress = Vec::with_capacity(criteria_count);
            for _ in 0..criteria_count {
                let criterion = read_string(buf)?;
                let has_achieved = buf.get_u8() != 0;
                let achieved = if has_achieved { Some(buf.get_i64()) } else { None };
                criteria_progress.push(CriterionProgress { criterion, achieved });
            }
            progress.push((advancement_id, criteria_progress));
        }

        Ok(Self { reset, advancements, removed, progress })
    }
}

#[cfg(test)]
mod update_advancements_tests {
    //! Regression coverage for a real bug: `ClientboundUpdateAdvancementsPacket::deserialize`
    //! used to call `skip_nbt` on the title/description NBT text components and then
    //! substitute `String::new()` in their place, discarding the actual content, since the
    //! decoder only needed to advance the buffer correctly at the time. But those fields are
    //! NOT dead - `JavaUpdateAdvancementsTranslator::send_advancement_toasts` (Rust) sends
    //! `advancement.display_data.title` as the Bedrock `ToastRequestPacket` content, so
    //! every advancement toast was silently blank. Confirmed against Java Geyser's
    //! `JavaUpdateAdvancementsTranslator.sendAdvancementToasts`, which uses
    //! `MessageTranslator.convertMessage(advancement.getDisplayData().getTitle(), locale)`.

    use super::{ClientboundUpdateAdvancementsPacket, NbtValue};
    use crate::packet::{write_string, write_varint};
    use crate::registry::MinecraftPacket;
    use bytes::{BufMut, Bytes, BytesMut};
    use std::collections::HashMap;

    /// Writes an anonymous/network NBT tag (tag-type byte + payload, no name) in the
    /// big-endian format `read_nbt`/`skip_nbt` expect - i.e. the same wire format Java uses
    /// for 1.20.3+ NBT-encoded text components.
    fn write_nbt(buf: &mut BytesMut, value: &NbtValue) {
        match value {
            NbtValue::String(s) => {
                buf.put_u8(8); // TAG_String
                buf.put_u16(s.len() as u16);
                buf.extend_from_slice(s.as_bytes());
            }
            NbtValue::Compound(map) => {
                buf.put_u8(10); // TAG_Compound
                for (k, v) in map {
                    write_nbt_named(buf, k, v);
                }
                buf.put_u8(0); // TAG_End
            }
            other => panic!("write_nbt test helper doesn't support {other:?}"),
        }
    }

    fn write_nbt_named(buf: &mut BytesMut, name: &str, value: &NbtValue) {
        let tag_type: u8 = match value {
            NbtValue::Byte(_) => 1,
            NbtValue::Short(_) => 2,
            NbtValue::Int(_) => 3,
            NbtValue::Long(_) => 4,
            NbtValue::Float(_) => 5,
            NbtValue::Double(_) => 6,
            NbtValue::ByteArray(_) => 7,
            NbtValue::String(_) => 8,
            NbtValue::List(_) => 9,
            NbtValue::Compound(_) => 10,
            NbtValue::IntArray(_) => 11,
            NbtValue::LongArray(_) => 12,
        };
        buf.put_u8(tag_type);
        buf.put_u16(name.len() as u16);
        buf.extend_from_slice(name.as_bytes());
        match value {
            NbtValue::String(s) => {
                buf.put_u16(s.len() as u16);
                buf.extend_from_slice(s.as_bytes());
            }
            NbtValue::Compound(map) => {
                for (k, v) in map {
                    write_nbt_named(buf, k, v);
                }
                buf.put_u8(0); // TAG_End
            }
            other => panic!("write_nbt_named test helper doesn't support {other:?}"),
        }
    }

    fn text_component(text: &str) -> NbtValue {
        let mut map = HashMap::new();
        map.insert("text".to_string(), NbtValue::String(text.to_string()));
        NbtValue::Compound(map)
    }

    fn write_advancement_with_display(buf: &mut BytesMut, id: &str, title: &NbtValue, description: &NbtValue) {
        write_string(buf, id);
        buf.put_u8(0); // has_parent: false
        buf.put_u8(1); // has_display: true
        write_nbt(buf, title);
        write_nbt(buf, description);
        // Icon item stack: protocol 775 (26.1) `readItemStackTemplate` format - id (VarInt),
        // count (VarInt), then a data component patch (here: empty - 0 non-null, 0 null
        // components). Always present, unlike the old `readOptionalItemStack` empty-sentinel.
        write_varint(buf, 1); // item id
        write_varint(buf, 1); // count
        write_varint(buf, 0); // data component patch: 0 non-null components
        write_varint(buf, 0); // data component patch: 0 null components
        write_varint(buf, 0); // frame_type: task
        buf.put_i32(0); // flags: no background, no toast, not hidden
        buf.put_f32(0.0); // x
        buf.put_f32(0.0); // y
        write_varint(buf, 0); // 0 requirement groups
        buf.put_u8(0); // sends_telemetry: false
    }

    #[test]
    fn title_and_description_are_decoded_not_blanked() {
        let mut buf = BytesMut::new();
        buf.put_u8(0); // reset: false
        write_varint(&mut buf, 1); // 1 advancement
        write_advancement_with_display(
            &mut buf,
            "minecraft:test",
            &text_component("Hello"),
            &text_component("World"),
        );
        write_varint(&mut buf, 0); // 0 removed
        write_varint(&mut buf, 0); // 0 progress entries

        let mut frozen: Bytes = buf.freeze();
        let packet = ClientboundUpdateAdvancementsPacket::deserialize(&mut frozen)
            .expect("should decode advancement with display data");

        let display = packet.advancements[0]
            .display
            .as_ref()
            .expect("display data should be present");

        // Before the fix, both of these were `String::new()` regardless of the wire content.
        assert_ne!(display.title, "", "title must not be blanked to an empty placeholder");
        assert_ne!(display.description, "", "description must not be blanked to an empty placeholder");
        assert!(
            display.title.contains("Hello"),
            "title JSON should carry the decoded text component content, got: {}",
            display.title
        );
        assert!(
            display.description.contains("World"),
            "description JSON should carry the decoded text component content, got: {}",
            display.description
        );

        // And it should specifically be the JSON text-component form the rest of the
        // codebase (MessageTranslator::convert_message) expects to parse.
        assert_eq!(display.title, r#"{"text":"Hello"}"#);
        assert_eq!(display.description, r#"{"text":"World"}"#);
    }

    #[test]
    fn bare_string_nbt_root_is_also_decoded() {
        // NbtComponentSerializer.tagComponentToJson (MCProtocolLib) can legitimately
        // produce a bare JSON string for a component whose NBT root is a raw TAG_String
        // rather than a compound - make sure that round-trips too, not just the common
        // compound case.
        let mut buf = BytesMut::new();
        buf.put_u8(0); // reset: false
        write_varint(&mut buf, 1); // 1 advancement
        write_advancement_with_display(
            &mut buf,
            "minecraft:test",
            &NbtValue::String("Plain".to_string()),
            &NbtValue::String("Text".to_string()),
        );
        write_varint(&mut buf, 0);
        write_varint(&mut buf, 0);

        let mut frozen: Bytes = buf.freeze();
        let packet = ClientboundUpdateAdvancementsPacket::deserialize(&mut frozen)
            .expect("should decode advancement with bare-string display data");
        let display = packet.advancements[0].display.as_ref().unwrap();
        assert_eq!(display.title, "\"Plain\"");
        assert_eq!(display.description, "\"Text\"");
    }
}

// ============================================================================
// Recipe Packets (Game state)
// ============================================================================

/// Update recipes packet (ID 131)
///
/// Sends recipe definitions to the client.
///
/// Ported from: ClientboundUpdateRecipesPacket.java
#[derive(Debug, Clone)]
pub struct ClientboundUpdateRecipesPacket {
    /// Item sets mapping property set types to arrays of item IDs
    /// Key is a resource location like "minecraft:smithing_base"
    pub item_sets: Vec<(String, Vec<i32>)>,
    /// Stonecutter recipes
    pub stonecutter_recipes: Vec<StonecutterRecipeEntry>,
}

/// Stonecutter recipe entry
#[derive(Debug, Clone)]
pub struct StonecutterRecipeEntry {
    /// Input holder set
    pub input: HolderSet,
    /// Result slot display
    pub result: SlotDisplayData,
}

/// Holder set (items or tag)
#[derive(Debug, Clone, PartialEq)]
pub enum HolderSet {
    /// Direct list of item IDs
    Direct(Vec<i32>),
    /// Tag reference
    Tag(String),
}

impl MinecraftPacket for ClientboundUpdateRecipesPacket {
    fn serialize(&self, _buf: &mut BytesMut) {
        unimplemented!("UpdateRecipes serialize not needed for client")
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        // Read item sets - Map<Key, int[]> in Java
        // Each entry is: ResourceLocation (string) + int[] (VarInt array)
        let set_count = read_varint(buf)? as usize;
        let mut item_sets = Vec::with_capacity(set_count);
        for _ in 0..set_count {
            let property_set_type = read_string(buf)?;
            let item_count = read_varint(buf)? as usize;
            let mut items = Vec::with_capacity(item_count);
            for _ in 0..item_count {
                items.push(read_varint(buf)?);
            }
            item_sets.push((property_set_type, items));
        }

        // Read stonecutter recipes - List<SelectableRecipe>
        // Each entry is: Ingredient (HolderSet) + SlotDisplay
        let recipe_count = read_varint(buf)? as usize;
        let mut stonecutter_recipes = Vec::with_capacity(recipe_count);
        for _ in 0..recipe_count {
            let input = read_holder_set(buf)?;
            let result = read_slot_display(buf)?;
            stonecutter_recipes.push(StonecutterRecipeEntry { input, result });
        }

        Ok(Self { item_sets, stonecutter_recipes })
    }
}

/// Read a holder set from the wire
fn read_holder_set(buf: &mut Bytes) -> Result<HolderSet> {
    let size = read_varint(buf)?;
    if size == 0 {
        // Tag reference
        let tag = read_string(buf)?;
        Ok(HolderSet::Tag(tag))
    } else {
        // Direct list (size - 1 is actual count)
        let count = (size - 1) as usize;
        let mut items = Vec::with_capacity(count);
        for _ in 0..count {
            items.push(read_varint(buf)?);
        }
        Ok(HolderSet::Direct(items))
    }
}

#[cfg(test)]
mod lp_vec3_tests {
    use super::{read_lp_vec3, write_lp_vec3};
    use bytes::BytesMut;

    fn round_trip(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
        let mut buf = BytesMut::new();
        write_lp_vec3(&mut buf, x, y, z);
        let mut frozen = buf.freeze();
        read_lp_vec3(&mut frozen).expect("round-trip decode should succeed")
    }

    // 15-bit quantization over a scale-sized range: worst-case error is
    // roughly scale / 32766, so tolerance scales with the input magnitude.
    fn assert_close(expected: f64, actual: f64, scale_hint: f64) {
        let tolerance = (scale_hint.abs().max(1.0) / 32766.0) * 2.0;
        assert!(
            (expected - actual).abs() <= tolerance,
            "expected {expected}, got {actual}, tolerance {tolerance}"
        );
    }

    #[test]
    fn zero_vector_round_trips_to_zero() {
        assert_eq!(round_trip(0.0, 0.0, 0.0), (0.0, 0.0, 0.0));
    }

    #[test]
    fn near_zero_vector_round_trips_to_zero() {
        // Below MinecraftTypes' zero threshold (~3.05e-5) - Java also collapses this to the
        // single zero-byte encoding rather than the 6+ byte packed form.
        assert_eq!(round_trip(1e-6, -1e-6, 0.0), (0.0, 0.0, 0.0));
    }

    #[test]
    fn small_velocity_round_trips_within_quantization_error() {
        let (x, y, z) = round_trip(0.5, -0.25, 0.1);
        assert_close(0.5, x, 1.0);
        assert_close(-0.25, y, 1.0);
        assert_close(0.1, z, 1.0);
    }

    #[test]
    fn negative_and_mixed_sign_velocity_round_trips() {
        let (x, y, z) = round_trip(-1.5, 2.3, -0.75);
        assert_close(-1.5, x, 2.3);
        assert_close(2.3, y, 2.3);
        assert_close(-0.75, z, 2.3);
    }

    #[test]
    fn large_velocity_forces_extended_varint_scale() {
        // scale = ceil(max_abs) = 10 here, which doesn't fit the inline 2-bit field
        // (max 3), so this exercises the extended-scale VarInt branch.
        let (x, y, z) = round_trip(10.0, -8.0, 3.0);
        assert_close(10.0, x, 10.0);
        assert_close(-8.0, y, 10.0);
        assert_close(3.0, z, 10.0);
    }

    #[test]
    fn nan_component_sanitizes_to_zero() {
        let (x, y, z) = round_trip(f64::NAN, 1.0, 0.0);
        assert_close(0.0, x, 1.0);
        assert_close(1.0, y, 1.0);
        assert_close(0.0, z, 1.0);
    }
}

#[cfg(test)]
mod tracked_waypoint_tests {
    use super::{
        ClientboundTrackedWaypointPacket, WaypointData, WaypointIcon, WaypointOperation,
    };
    use crate::registry::MinecraftPacket;
    use bytes::BytesMut;

    fn round_trip(packet: &ClientboundTrackedWaypointPacket) -> ClientboundTrackedWaypointPacket {
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        let mut frozen = buf.freeze();
        ClientboundTrackedWaypointPacket::deserialize(&mut frozen)
            .expect("round-trip decode should succeed")
    }

    #[test]
    fn track_by_uuid_with_vec3i_round_trips() {
        let packet = ClientboundTrackedWaypointPacket {
            operation: WaypointOperation::Track,
            uuid: Some(uuid::Uuid::from_u128(0x1234_5678_9abc_def0_1122_3344_5566_7788)),
            id: None,
            icon: WaypointIcon {
                style: "minecraft:default".to_string(),
                color: Some(0xFF00_2244),
            },
            data: WaypointData::Vec3i { x: 100, y: -64, z: -12345 },
        };

        let decoded = round_trip(&packet);
        assert_eq!(decoded.operation, WaypointOperation::Track);
        assert_eq!(decoded.uuid, packet.uuid);
        assert_eq!(decoded.id, None);
        assert_eq!(decoded.icon.style, "minecraft:default");
        // Alpha byte is always forced to 0xFF on decode, matching Java.
        assert_eq!(decoded.icon.color, Some(0xFF00_2244));
        assert_eq!(decoded.data, WaypointData::Vec3i { x: 100, y: -64, z: -12345 });
    }

    #[test]
    fn untrack_by_string_id_with_empty_data_round_trips() {
        let packet = ClientboundTrackedWaypointPacket {
            operation: WaypointOperation::Untrack,
            uuid: None,
            id: Some("map_marker_1".to_string()),
            icon: WaypointIcon { style: "minecraft:treasure".to_string(), color: None },
            data: WaypointData::Empty,
        };

        let decoded = round_trip(&packet);
        assert_eq!(decoded.operation, WaypointOperation::Untrack);
        assert_eq!(decoded.uuid, None);
        assert_eq!(decoded.id.as_deref(), Some("map_marker_1"));
        assert_eq!(decoded.icon.color, None);
        assert_eq!(decoded.data, WaypointData::Empty);
    }

    #[test]
    fn update_with_chunk_data_round_trips() {
        let packet = ClientboundTrackedWaypointPacket {
            operation: WaypointOperation::Update,
            uuid: None,
            id: Some("chunk_marker".to_string()),
            icon: WaypointIcon { style: "minecraft:default".to_string(), color: None },
            data: WaypointData::Chunk { chunk_x: -5, chunk_z: 42 },
        };

        let decoded = round_trip(&packet);
        assert_eq!(decoded.operation, WaypointOperation::Update);
        assert_eq!(decoded.data, WaypointData::Chunk { chunk_x: -5, chunk_z: 42 });
    }

    #[test]
    fn azimuth_data_round_trips() {
        let packet = ClientboundTrackedWaypointPacket {
            operation: WaypointOperation::Update,
            uuid: None,
            id: Some("far_marker".to_string()),
            icon: WaypointIcon { style: "minecraft:default".to_string(), color: None },
            data: WaypointData::Azimuth { angle: 1.5707963 },
        };

        let decoded = round_trip(&packet);
        assert_eq!(decoded.data, WaypointData::Azimuth { angle: 1.5707963 });
    }

    #[test]
    fn operation_ordinal_matches_java_wraparound() {
        // Ported from: `WaypointOperation.from(int)` - `VALUES[Math.floorMod(id, VALUES.length)]`.
        assert_eq!(WaypointOperation::from_ordinal(0), WaypointOperation::Track);
        assert_eq!(WaypointOperation::from_ordinal(1), WaypointOperation::Untrack);
        assert_eq!(WaypointOperation::from_ordinal(2), WaypointOperation::Update);
        assert_eq!(WaypointOperation::from_ordinal(3), WaypointOperation::Track);
        assert_eq!(WaypointOperation::from_ordinal(-1), WaypointOperation::Update);
    }
}

#[cfg(test)]
mod recipe_book_add_tests {
    //! Regression coverage for two real bugs found via golden-file replay while investigating
    //! (and ultimately reverting) an unrelated attempt to port MCProtocolLib's newer
    //! `SlotDisplay` format: `RecipeDisplayType`'s ordinals were swapped (Shapeless/Shaped), and
    //! `ClientboundRecipeBookAddPacket` was missing the `craftingRequirements` field / used the
    //! wrong wire format for `group` - both confirmed against MCProtocolLib at the exact commit
    //! (576bb981) matching Geyser's actual pinned dependency version, and both directly caused
    //! `test_java_packet_deserialization` to fail on real captured recipe-book packets before
    //! being fixed here.

    use super::{read_recipe_display, ClientboundRecipeBookAddPacket, RecipeDisplayData};
    use crate::packet::{write_string, write_varint};
    use crate::registry::MinecraftPacket;
    use bytes::{Bytes, BytesMut};

    fn empty_slot_display(buf: &mut BytesMut) {
        write_varint(buf, 0); // EMPTY
    }

    fn item_slot_display(buf: &mut BytesMut, item_id: i32) {
        write_varint(buf, 4); // ITEM (protocol 775 / 26.1 `RecipeSlotType` ordinal - see read_slot_display doc)
        write_varint(buf, item_id);
    }

    #[test]
    fn recipe_display_type_0_is_shapeless_not_shaped() {
        let mut buf = BytesMut::new();
        write_varint(&mut buf, 0); // CRAFTING_SHAPELESS
        write_varint(&mut buf, 1); // 1 ingredient
        item_slot_display(&mut buf, 5);
        empty_slot_display(&mut buf); // result
        empty_slot_display(&mut buf); // crafting_station
        let mut frozen: Bytes = buf.freeze();
        let display = read_recipe_display(&mut frozen).expect("should decode");
        assert!(
            matches!(display, RecipeDisplayData::Shapeless { .. }),
            "ordinal 0 should decode as Shapeless (RecipeDisplayType.CRAFTING_SHAPELESS), got {display:?}"
        );
    }

    #[test]
    fn recipe_display_type_1_is_shaped_not_shapeless() {
        let mut buf = BytesMut::new();
        write_varint(&mut buf, 1); // CRAFTING_SHAPED
        write_varint(&mut buf, 2); // width
        write_varint(&mut buf, 2); // height
        write_varint(&mut buf, 1); // 1 ingredient (out of 4 grid slots, rest implied elsewhere)
        item_slot_display(&mut buf, 5);
        empty_slot_display(&mut buf); // result
        empty_slot_display(&mut buf); // crafting_station
        let mut frozen: Bytes = buf.freeze();
        let display = read_recipe_display(&mut frozen).expect("should decode");
        match display {
            RecipeDisplayData::Shaped { width, height, .. } => {
                assert_eq!(width, 2);
                assert_eq!(height, 2);
            }
            other => panic!("ordinal 1 should decode as Shaped (RecipeDisplayType.CRAFTING_SHAPED), got {other:?}"),
        }
    }

    #[test]
    fn group_is_a_single_offset_varint_not_a_bool_prefixed_pair() {
        let mut buf = BytesMut::new();
        write_varint(&mut buf, 1); // 1 entry
        write_varint(&mut buf, 42); // recipe id
        write_varint(&mut buf, 0); // CRAFTING_SHAPELESS
        write_varint(&mut buf, 0); // 0 ingredients
        empty_slot_display(&mut buf); // result
        empty_slot_display(&mut buf); // crafting_station
        write_varint(&mut buf, 7); // group: OptionalInt.of(6) (value - 1)
        write_varint(&mut buf, 3); // category
        buf.extend_from_slice(&[0]); // craftingRequirements: not present
        buf.extend_from_slice(&[0]); // flags: no notify/highlight
        buf.extend_from_slice(&[0]); // replace: false

        let mut frozen: Bytes = buf.freeze();
        let packet = ClientboundRecipeBookAddPacket::deserialize(&mut frozen)
            .expect("should decode with the current MCProtocolLib packet structure");
        assert_eq!(packet.entries.len(), 1);
        assert_eq!(packet.entries[0].group, Some(6));
        assert_eq!(packet.entries[0].category, 3);
        assert_eq!(packet.entries[0].crafting_requirements, None);
        assert!(!packet.replace);
    }

    #[test]
    fn crafting_requirements_present_is_read_as_holder_set_list() {
        let mut buf = BytesMut::new();
        write_varint(&mut buf, 1); // 1 entry
        write_varint(&mut buf, 99); // recipe id
        write_varint(&mut buf, 0); // CRAFTING_SHAPELESS
        write_varint(&mut buf, 0); // 0 ingredients
        empty_slot_display(&mut buf); // result
        empty_slot_display(&mut buf); // crafting_station
        write_varint(&mut buf, 0); // group: none
        write_varint(&mut buf, 1); // category
        buf.extend_from_slice(&[1]); // craftingRequirements: present
        write_varint(&mut buf, 1); // 1 HolderSet
        write_varint(&mut buf, 0); // HolderSet: tag reference (size=0)
        write_string(&mut buf, "minecraft:planks");
        buf.extend_from_slice(&[0]); // flags
        buf.extend_from_slice(&[0]); // replace

        let mut frozen: Bytes = buf.freeze();
        let packet = ClientboundRecipeBookAddPacket::deserialize(&mut frozen)
            .expect("should decode craftingRequirements");
        let reqs = packet.entries[0]
            .crafting_requirements
            .as_ref()
            .expect("craftingRequirements should be Some");
        assert_eq!(reqs.len(), 1);
        match &reqs[0] {
            super::HolderSet::Tag(tag) => assert_eq!(tag, "minecraft:planks"),
            other => panic!("expected HolderSet::Tag, got {other:?}"),
        }
    }
}
