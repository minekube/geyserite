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
/// Game state packet ID: 114 (0x72)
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
/// Reference: https://wiki.vg/Protocol#Update_Time
/// Game state packet ID: 99 (0x63)
#[derive(Debug, Clone, Copy)]
pub struct ClientboundSetTimePacket {
    /// World age in ticks (always increasing)
    pub world_age: i64,
    /// Time of day (0-24000, negative = fixed time)
    pub time_of_day: i64,
}

impl MinecraftPacket for ClientboundSetTimePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i64(self.world_age);
        buf.put_i64(self.time_of_day);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 16 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SetTime packet too short".to_string(),
            ));
        }
        Ok(Self {
            world_age: buf.get_i64(),
            time_of_day: buf.get_i64(),
        })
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
                "Unknown effect ID: {}",
                effect_id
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
    /// Velocity X (blocks per tick * 8000)
    pub velocity_x: f64,
    /// Velocity Y
    pub velocity_y: f64,
    /// Velocity Z
    pub velocity_z: f64,
}

impl MinecraftPacket for ClientboundSetEntityMotionPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        buf.put_i16((self.velocity_x * 8000.0) as i16);
        buf.put_i16((self.velocity_y * 8000.0) as i16);
        buf.put_i16((self.velocity_z * 8000.0) as i16);
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        if buf.remaining() < 6 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "SetEntityMotion packet too short".to_string(),
            ));
        }
        // Velocity is encoded as short * 8000
        let velocity_x = buf.get_i16() as f64 / 8000.0;
        let velocity_y = buf.get_i16() as f64 / 8000.0;
        let velocity_z = buf.get_i16() as f64 / 8000.0;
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

/// Direction enum for hanging entities
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Direction {
    Down = 0,
    Up = 1,
    North = 2,
    South = 3,
    West = 4,
    East = 5,
}

impl Direction {
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Direction::Down),
            1 => Some(Direction::Up),
            2 => Some(Direction::North),
            3 => Some(Direction::South),
            4 => Some(Direction::West),
            5 => Some(Direction::East),
            _ => None,
        }
    }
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
        // LP Vec3 (low precision) - shorts divided by 8000
        buf.put_i16((self.velocity_x * 8000.0) as i16);
        buf.put_i16((self.velocity_y * 8000.0) as i16);
        buf.put_i16((self.velocity_z * 8000.0) as i16);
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

        if buf.remaining() < 30 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "AddEntity packet too short for position/rotation".to_string(),
            ));
        }

        let x = buf.get_f64();
        let y = buf.get_f64();
        let z = buf.get_f64();

        // LP Vec3 (low precision velocity) - shorts / 8000
        let velocity_x = buf.get_i16() as f64 / 8000.0;
        let velocity_y = buf.get_i16() as f64 / 8000.0;
        let velocity_z = buf.get_i16() as f64 / 8000.0;

        let pitch = buf.get_i8() as f32 * 360.0 / 256.0;
        let yaw = buf.get_i8() as f32 * 360.0 / 256.0;
        let head_yaw = buf.get_i8() as f32 * 360.0 / 256.0;

        let data_value = read_varint(buf)?;

        // Parse data based on entity type
        // Entity type IDs based on Java's EntityType enum
        const FALLING_BLOCK: i32 = 40;
        const ITEM_FRAME: i32 = 63;
        const GLOW_ITEM_FRAME: i32 = 49;
        const PAINTING: i32 = 76;
        const WARDEN: i32 = 120;
        // Projectile types
        const ARROW: i32 = 2;
        const SPECTRAL_ARROW: i32 = 103;
        const TRIDENT: i32 = 113;
        const FIREBALL: i32 = 41;
        const SMALL_FIREBALL: i32 = 98;
        const DRAGON_FIREBALL: i32 = 26;
        const WITHER_SKULL: i32 = 125;
        const FISHING_BOBBER: i32 = 43;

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

/// Game mode enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i8)]
pub enum GameMode {
    Survival = 0,
    Creative = 1,
    Adventure = 2,
    Spectator = 3,
}

impl GameMode {
    pub fn from_id(id: i8) -> Option<Self> {
        match id {
            0 => Some(GameMode::Survival),
            1 => Some(GameMode::Creative),
            2 => Some(GameMode::Adventure),
            3 => Some(GameMode::Spectator),
            _ => None,
        }
    }

    /// Parse nullable game mode (used for previous game mode)
    pub fn from_nullable_id(id: i8) -> Option<Self> {
        if id == -1 {
            None
        } else {
            Self::from_id(id)
        }
    }

    pub fn id(&self) -> i8 {
        *self as i8
    }
}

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

        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Login packet too short for secure_chat".to_string(),
            ));
        }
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
            enforces_secure_chat,
        })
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
    fn serialize(&self, _buf: &mut BytesMut) {
        // Empty packet
    }

    fn deserialize(_buf: &mut Bytes) -> Result<Self> {
        Ok(Self)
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
            // INITIALIZE_CHAT is complex and rarely needed - skip for now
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
                // Chat session info - complex structure, skip for now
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
            crate::error::JavaProtocolError::Decoding(format!("Unknown effect ID: {}", effect_id))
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

        // Heightmaps
        let heightmap_count = read_varint(buf)?;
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
        if buf.remaining() < data_length {
            return Err(crate::error::JavaProtocolError::Decoding(
                "LevelChunkWithLight chunk data too short".to_string(),
            ));
        }
        let chunk_data = buf.copy_to_bytes(data_length).to_vec();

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

            // Read NBT compound tag (simplified - skip for now)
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
    fn read_nbt_tag(buf: &mut Bytes) -> Result<Option<NbtValue>> {
        if buf.remaining() < 1 {
            return Ok(None);
        }

        // Check tag type - 0 means empty/end tag
        let tag_type = buf.get_u8();
        if tag_type == 0 {
            return Ok(None);
        }

        // For non-empty tags, we need to parse the NBT
        // For now, skip the NBT data by reading until we find the end
        // This is a simplified approach - full NBT parsing would be more complex
        // TODO: Implement proper NBT parsing using nbtx
        Ok(None)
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
