//! Serverbound packets (Client → Server)
//!
//! These packets are sent from the Geyser proxy to the Java server,
//! translated from Bedrock client packets.

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::error::Result;
use crate::packet::{read_string, read_varint, write_string, write_varint, write_varlong};

// Re-export common types for backward compatibility
pub use crate::packets::common::{Direction, GameMode};

/// Keep alive response packet
///
/// Reference: https://wiki.vg/Protocol#Keep_Alive_.28serverbound.29
#[derive(Debug, Clone)]
pub struct ServerboundKeepAlivePacket {
    /// Keep alive ID echoed from server
    pub id: i64,
}

impl ServerboundKeepAlivePacket {
    pub const PACKET_ID: i32 = 0x1C; // Protocol 774 (1.21.11)

    pub fn new(id: i64) -> Self {
        Self { id }
    }

    pub fn decode(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 8 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "KeepAlive packet too short".to_string(),
            ));
        }
        Ok(Self { id: buf.get_i64() })
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        buf.put_i64(self.id);
    }
}

/// Pong packet - response to ping
///
/// Reference: https://wiki.vg/Protocol#Pong_.28play.29
#[derive(Debug, Clone)]
pub struct ServerboundPongPacket {
    /// Ping ID echoed from server
    pub id: i32,
}

impl ServerboundPongPacket {
    pub const PACKET_ID: i32 = 0x2D; // Protocol 774 (1.21.11)

    pub fn new(id: i32) -> Self {
        Self { id }
    }

    pub fn decode(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 4 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Pong packet too short".to_string(),
            ));
        }
        Ok(Self { id: buf.get_i32() })
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        buf.put_i32(self.id);
    }
}

/// Chat message packet - player sends chat message
///
/// Reference: https://wiki.vg/Protocol#Chat_Message
#[derive(Debug, Clone)]
pub struct ServerboundChatPacket {
    /// Chat message content
    pub message: String,
    /// Timestamp when message was sent
    pub timestamp: i64,
    /// Salt for signature
    pub salt: i64,
    /// Whether message has signature
    pub has_signature: bool,
    /// Message signature (if present)
    pub signature: Option<Vec<u8>>,
    /// Message count for acknowledgement
    pub message_count: i32,
    /// Acknowledged messages bitset
    pub acknowledged: Vec<u8>,
    /// Checksum of the acknowledged messages
    pub checksum: u8,
}

impl ServerboundChatPacket {
    pub const PACKET_ID: i32 = 0x09; // ID 9 in game state registry

    pub fn new(message: String) -> Self {
        Self {
            message,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64,
            salt: 0,
            has_signature: false,
            signature: None,
            message_count: 0,
            acknowledged: vec![0; 3], // 20 bits = 3 bytes
            checksum: 0,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_string(buf, &self.message);
        buf.put_i64(self.timestamp);
        buf.put_i64(self.salt);
        buf.put_u8(if self.has_signature { 1 } else { 0 });
        if let Some(ref sig) = self.signature {
            buf.put_slice(sig);
        }
        write_varint(buf, self.message_count);
        buf.put_slice(&self.acknowledged);
        buf.put_u8(self.checksum);
    }
}

/// Chat command packet - player sends a command
///
/// Reference: https://wiki.vg/Protocol#Chat_Command
#[derive(Debug, Clone)]
pub struct ServerboundChatCommandPacket {
    /// Command without leading slash
    pub command: String,
}

impl ServerboundChatCommandPacket {
    pub const PACKET_ID: i32 = 0x07; // ID 7 in game state registry

    pub fn new(command: String) -> Self {
        Self { command }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        // Protocol 776 (Minecraft 26.2) reduced the unsigned command shape to
        // its command string. Sending the old timestamp/signature/ack fields
        // makes Paper reject the packet as trailing data.
        write_string(buf, &self.command);
    }
}

/// Signed chat command packet used by current Java servers.
///
/// Protocol 776 keeps the compact, unsigned `ChatCommand` at ID 7, while
/// Geyser sends Bedrock commands through `ChatCommandSigned` at ID 8. Its
/// layout is command, timestamp, salt, signature list, acknowledgement
/// offset, fixed 20-bit acknowledgement set, and checksum.
#[derive(Debug, Clone)]
pub struct ServerboundChatCommandSignedPacket {
    pub command: String,
    pub timestamp: i64,
    pub salt: i64,
    pub offset: i32,
    pub acknowledged: [u8; 3],
    pub checksum: u8,
}

impl ServerboundChatCommandSignedPacket {
    pub const PACKET_ID: i32 = 0x08;

    pub fn new(command: String) -> Self {
        Self {
            command,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system clock must be after Unix epoch")
                .as_millis() as i64,
            salt: 0,
            offset: 0,
            acknowledged: [0; 3],
            checksum: 0,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_string(buf, &self.command);
        buf.put_i64(self.timestamp);
        buf.put_i64(self.salt);
        // Bedrock has no Java chat signatures, matching Geyser's empty list.
        write_varint(buf, 0);
        write_varint(buf, self.offset);
        buf.put_slice(&self.acknowledged);
        buf.put_u8(self.checksum);
    }
}

/// Client command packet - respawn, request stats
///
/// Reference: https://wiki.vg/Protocol#Client_Command
#[derive(Debug, Clone, Copy)]
pub struct ServerboundClientCommandPacket {
    /// Action ID (0 = perform respawn, 1 = request stats)
    pub action: ClientCommand,
}

/// Client command actions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ClientCommand {
    /// Perform respawn after death
    PerformRespawn = 0,
    /// Request statistics
    RequestStats = 1,
    /// Request current gamerule values (protocol 775+ / MCProtocolLib 26.1-snapshot-3)
    RequestGameRuleValues = 2,
}

impl ServerboundClientCommandPacket {
    pub const PACKET_ID: i32 = 0x0C; // Protocol 774 (1.21.11)

    pub fn new(action: ClientCommand) -> Self {
        Self { action }
    }

    pub fn respawn() -> Self {
        Self::new(ClientCommand::PerformRespawn)
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.action as i32);
    }
}

/// Swing arm packet - player swings arm
///
/// Reference: https://wiki.vg/Protocol#Swing_Arm
#[derive(Debug, Clone, Copy)]
pub struct ServerboundSwingPacket {
    /// Hand used (0 = main hand, 1 = off hand)
    pub hand: Hand,
}

/// Player hand
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Hand {
    MainHand = 0,
    OffHand = 1,
}

impl ServerboundSwingPacket {
    pub const PACKET_ID: i32 = 0x3F; // Protocol 774 (1.21.11)

    pub fn new(hand: Hand) -> Self {
        Self { hand }
    }

    pub fn main_hand() -> Self {
        Self::new(Hand::MainHand)
    }

    pub fn off_hand() -> Self {
        Self::new(Hand::OffHand)
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.hand as i32);
    }
}

/// Client information packet - player settings
///
/// Reference: https://wiki.vg/Protocol#Client_Information_.28play.29
#[derive(Debug, Clone)]
pub struct ServerboundClientInformationPacket {
    /// Client locale (e.g., "en_US")
    pub locale: String,
    /// View distance in chunks
    pub view_distance: i8,
    /// Chat mode (0=enabled, 1=commands only, 2=hidden)
    pub chat_mode: i32,
    /// Chat colors enabled
    pub chat_colors: bool,
    /// Displayed skin parts bitmask
    pub displayed_skin_parts: u8,
    /// Main hand (0=left, 1=right)
    pub main_hand: i32,
    /// Enable text filtering
    pub enable_text_filtering: bool,
    /// Allow server listings
    pub allow_server_listings: bool,
    /// Particle status (0=all, 1=decreased, 2=minimal)
    pub particle_status: i32,
}

impl ServerboundClientInformationPacket {
    pub const PACKET_ID: i32 = 0x0E; // Protocol 774 (1.21.11)

    pub fn new(locale: String, view_distance: i8) -> Self {
        Self {
            locale,
            view_distance,
            chat_mode: 0,
            chat_colors: true,
            displayed_skin_parts: 0x7F, // All parts visible
            main_hand: 1,               // Right hand
            enable_text_filtering: false,
            allow_server_listings: true,
            particle_status: 0, // All particles
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_string(buf, &self.locale);
        buf.put_i8(self.view_distance);
        write_varint(buf, self.chat_mode);
        buf.put_u8(if self.chat_colors { 1 } else { 0 });
        buf.put_u8(self.displayed_skin_parts);
        write_varint(buf, self.main_hand);
        buf.put_u8(if self.enable_text_filtering { 1 } else { 0 });
        buf.put_u8(if self.allow_server_listings { 1 } else { 0 });
        write_varint(buf, self.particle_status);
    }
}

/// Accept teleportation packet - confirms a teleport from the server
///
/// Reference: https://wiki.vg/Protocol#Confirm_Teleportation
#[derive(Debug, Clone, Copy)]
pub struct ServerboundAcceptTeleportationPacket {
    /// Teleport ID from the server's player position packet
    pub teleport_id: i32,
}

impl ServerboundAcceptTeleportationPacket {
    pub const PACKET_ID: i32 = 0x00; // 1.21.4

    pub fn new(teleport_id: i32) -> Self {
        Self { teleport_id }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.teleport_id);
    }
}

/// Move player position+rotation packet - full position update
///
/// Reference: https://wiki.vg/Protocol#Set_Player_Position_and_Rotation
#[derive(Debug, Clone)]
pub struct ServerboundMovePlayerPosRotPacket {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub flags: u8,
}

impl ServerboundMovePlayerPosRotPacket {
    pub const PACKET_ID: i32 = 0x1F; // Protocol 774 (1.21.4) - ID 30 (MovePlayerPos is 29)

    pub fn new(x: f64, y: f64, z: f64, yaw: f32, pitch: f32, on_ground: bool, horizontal_collision: bool) -> Self {
        let mut flags = 0u8;
        if on_ground {
            flags |= 0x01;
        }
        if horizontal_collision {
            flags |= 0x02;
        }
        Self { x, y, z, yaw, pitch, flags }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        buf.put_f64(self.x);
        buf.put_f64(self.y);
        buf.put_f64(self.z);
        buf.put_f32(self.yaw);
        buf.put_f32(self.pitch);
        buf.put_u8(self.flags);
    }
}

/// Move player position packet - position only (no rotation)
///
/// Reference: https://wiki.vg/Protocol#Set_Player_Position
#[derive(Debug, Clone)]
pub struct ServerboundMovePlayerPosPacket {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub flags: u8,
}

impl ServerboundMovePlayerPosPacket {
    pub const PACKET_ID: i32 = 0x1E; // Protocol 774 (1.21.11) - ID 29 (PosRot is 30/0x1E)

    pub fn new(x: f64, y: f64, z: f64, on_ground: bool, horizontal_collision: bool) -> Self {
        let mut flags = 0u8;
        if on_ground {
            flags |= 0x01;
        }
        if horizontal_collision {
            flags |= 0x02;
        }
        Self { x, y, z, flags }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        buf.put_f64(self.x);
        buf.put_f64(self.y);
        buf.put_f64(self.z);
        buf.put_u8(self.flags);
    }
}

/// Move player rotation packet - rotation only (no position)
///
/// Reference: https://wiki.vg/Protocol#Set_Player_Rotation
#[derive(Debug, Clone)]
pub struct ServerboundMovePlayerRotPacket {
    pub yaw: f32,
    pub pitch: f32,
    pub flags: u8,
}

impl ServerboundMovePlayerRotPacket {
    pub const PACKET_ID: i32 = 0x20; // Protocol 774 (1.21.11)

    pub fn new(yaw: f32, pitch: f32, on_ground: bool, horizontal_collision: bool) -> Self {
        let mut flags = 0u8;
        if on_ground {
            flags |= 0x01;
        }
        if horizontal_collision {
            flags |= 0x02;
        }
        Self { yaw, pitch, flags }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        buf.put_f32(self.yaw);
        buf.put_f32(self.pitch);
        buf.put_u8(self.flags);
    }
}

// ============================================================================
// Move vehicle packet
// ============================================================================

/// Move vehicle packet - vehicle movement update
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/serverbound/level/ServerboundMoveVehiclePacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/serverbound/level/ServerboundMoveVehiclePacket.java
///
/// Sent when the player is riding a vehicle to update its position.
#[derive(Debug, Clone)]
pub struct ServerboundMoveVehiclePacket {
    /// X position
    pub x: f64,
    /// Y position
    pub y: f64,
    /// Z position
    pub z: f64,
    /// Yaw rotation (0 = south, increases counter-clockwise)
    pub yaw: f32,
    /// Pitch rotation (-90 = up, 90 = down)
    pub pitch: f32,
    /// Whether the vehicle is on ground
    pub on_ground: bool,
}

impl ServerboundMoveVehiclePacket {
    pub const PACKET_ID: i32 = 0x22; // 1.21.4

    pub fn new(x: f64, y: f64, z: f64, yaw: f32, pitch: f32, on_ground: bool) -> Self {
        Self {
            x,
            y,
            z,
            yaw,
            pitch,
            on_ground,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        buf.put_f64(self.x);
        buf.put_f64(self.y);
        buf.put_f64(self.z);
        buf.put_f32(self.yaw);
        buf.put_f32(self.pitch);
        buf.put_u8(if self.on_ground { 1 } else { 0 });
    }
}

// ============================================================================
// Paddle boat packet
// ============================================================================

/// Paddle boat packet - controls boat paddle animation
///
/// Reference: https://wiki.vg/Protocol#Paddle_Boat
/// Ported from: ServerboundPaddleBoatPacket in MCProtocolLib
///
/// Sent when the player starts/stops rowing a boat.
#[derive(Debug, Clone, Copy)]
pub struct ServerboundPaddleBoatPacket {
    /// Right paddle is turning (player pressing right or forward)
    pub right_paddle_turning: bool,
    /// Left paddle is turning (player pressing left or forward)
    pub left_paddle_turning: bool,
}

impl ServerboundPaddleBoatPacket {
    pub const PACKET_ID: i32 = 0x23; // 1.21.4

    pub fn new(right_paddle_turning: bool, left_paddle_turning: bool) -> Self {
        Self {
            right_paddle_turning,
            left_paddle_turning,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        buf.put_u8(if self.right_paddle_turning { 1 } else { 0 });
        buf.put_u8(if self.left_paddle_turning { 1 } else { 0 });
    }
}

// ============================================================================
// Chunk-related serverbound packets
// ============================================================================

/// Chunk batch received packet - acknowledges chunk batch from server
///
/// Sent in response to ClientboundChunkBatchFinishedPacket to tell the server
/// how many chunks per tick the client can handle.
#[derive(Debug, Clone, Copy)]
pub struct ServerboundChunkBatchReceivedPacket {
    /// Desired chunks per tick (server clamps between 0.01 and 64)
    pub desired_chunks_per_tick: f32,
}

impl ServerboundChunkBatchReceivedPacket {
    pub const PACKET_ID: i32 = 0x0B; // Protocol 774 (1.21.11)

    pub fn new(desired_chunks_per_tick: f32) -> Self {
        Self { desired_chunks_per_tick }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        buf.put_f32(self.desired_chunks_per_tick);
    }
}

// ============================================================================
// Cookie system packets
// ============================================================================

/// Cookie response packet - response to server's cookie request
///
/// Reference: https://wiki.vg/Protocol#Cookie_Response_(play)
/// Sent in response to ClientboundCookieRequestPacket
#[derive(Debug, Clone)]
pub struct ServerboundCookieResponsePacket {
    /// Cookie key (resource location)
    pub key: String,
    /// Cookie payload (None if cookie doesn't exist)
    pub payload: Option<Vec<u8>>,
}

impl ServerboundCookieResponsePacket {
    pub const PACKET_ID: i32 = 0x15; // Protocol 774 (1.21.11)

    pub fn new(key: String, payload: Option<Vec<u8>>) -> Self {
        Self { key, payload }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_string(buf, &self.key);
        // Write optional payload
        if let Some(ref data) = self.payload {
            buf.put_u8(1); // present
            write_varint(buf, data.len() as i32);
            buf.put_slice(data);
        } else {
            buf.put_u8(0); // not present
        }
    }
}

// ============================================================================
// Player loaded packet
// ============================================================================

/// Player loaded packet - acknowledges respawn to the server
///
/// Reference: ServerboundPlayerLoadedPacket in MCProtocolLib
/// This is an empty packet that tells the server the client is ready
/// after respawning or dimension change.
#[derive(Debug, Clone, Copy, Default)]
pub struct ServerboundPlayerLoadedPacket;

impl ServerboundPlayerLoadedPacket {
    pub const PACKET_ID: i32 = 0x2C; // ID 43 - Protocol 774 (1.21.11)

    pub fn new() -> Self {
        Self
    }

    pub fn encode(&self, _: &mut BytesMut) {
        // No payload - marker packet per protocol spec
    }
}

// ============================================================================
// Player command packet
// ============================================================================

/// Player state for player command packet
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum PlayerState {
    /// Start sneaking
    StartSneaking = 0,
    /// Stop sneaking
    StopSneaking = 1,
    /// Leave bed
    LeaveBed = 2,
    /// Start sprinting
    StartSprinting = 3,
    /// Stop sprinting
    StopSprinting = 4,
    /// Start horse jump
    StartHorseJump = 5,
    /// Stop horse jump
    StopHorseJump = 6,
    /// Open vehicle inventory
    OpenVehicleInventory = 7,
    /// Start flying with elytra
    StartFlyingWithElytra = 8,
}

/// Player command packet - sends player state changes
///
/// Reference: https://wiki.vg/Protocol#Player_Command
/// Used for sneaking, sprinting, leaving bed, horse jumping, opening vehicle inventory, elytra flying
#[derive(Debug, Clone)]
pub struct ServerboundPlayerCommandPacket {
    /// Entity ID of the player
    pub entity_id: i32,
    /// The state change action
    pub action: PlayerState,
    /// Jump boost (only for horse jump)
    pub data: i32,
}

impl ServerboundPlayerCommandPacket {
    pub const PACKET_ID: i32 = 0x2A; // ID 42 in game state registry

    pub fn new(entity_id: i32, action: PlayerState) -> Self {
        Self {
            entity_id,
            action,
            data: 0,
        }
    }

    pub fn with_data(entity_id: i32, action: PlayerState, data: i32) -> Self {
        Self {
            entity_id,
            action,
            data,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        write_varint(buf, self.action as i32);
        write_varint(buf, self.data);
    }
}

// ============================================================================
// Player Abilities packet
// ============================================================================

/// Player abilities packet - sent when player changes flying state
///
/// Reference: https://wiki.vg/Protocol#Player_Abilities_(serverbound)
/// Only the flying flag is used (bit 0x02)
#[derive(Debug, Clone)]
pub struct ServerboundPlayerAbilitiesPacket {
    /// Whether flying
    pub flying: bool,
}

impl ServerboundPlayerAbilitiesPacket {
    pub const PACKET_ID: i32 = 0x28; // Protocol 774 (1.21.11)

    pub fn new(flying: bool) -> Self {
        Self { flying }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        // Flags byte: bit 1 (0x02) = Flying
        let flags: u8 = if self.flying { 0x02 } else { 0 };
        buf.put_u8(flags);
    }
}

// ============================================================================
// Interact packet
// ============================================================================

/// Interact packet - interact with an entity
///
/// Protocol 775 (26.1) rewrote this packet: the old `InteractAction` (`INTERACT`/`ATTACK`/
/// `INTERACT_AT`) enum and its wire discriminant were removed entirely (`InteractAction.java`
/// was deleted upstream). `ATTACK` became its own packet, [`ServerboundAttackPacket`]. What
/// remains is always a plain "interact" - `hand` plus a `location` (the old `INTERACT_AT`
/// target coordinates, now always present rather than conditional on the removed action byte),
/// encoded as a Low-Precision Vector3d (`MinecraftTypes.readLpVec3`/`writeLpVec3` - the same
/// compact format used elsewhere in this codebase for entity velocities, see `read_lp_vec3` in
/// `packets::clientbound`), not a plain double-precision `Vector3d` despite the Java field type.
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/serverbound/player/ServerboundInteractPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/serverbound/player/ServerboundInteractPacket.java
#[derive(Debug, Clone)]
pub struct ServerboundInteractPacket {
    /// Entity ID being interacted with
    pub entity_id: i32,
    /// Hand used
    pub hand: Hand,
    /// Target location (LpVec3-encoded on the wire)
    pub location: (f64, f64, f64),
    /// Whether player is sneaking
    pub sneaking: bool,
}

impl ServerboundInteractPacket {
    pub const PACKET_ID: i32 = 0x1A; // ID 26 in protocol 775 game state registry (see minecraft_codec.rs)

    /// Create an interact (right-click) packet with no specific target location.
    ///
    /// Matches Java's `ServerboundInteractPacket(int entityId, Vector3d location, boolean
    /// isSneaking)` constructor, which defaults `hand` to `Hand.MAIN_HAND` - except this helper
    /// also defaults `location` to zero, matching this codebase's pre-775 behavior for plain
    /// (non-`INTERACT_AT`) interactions.
    pub fn interact(entity_id: i32, hand: Hand, sneaking: bool) -> Self {
        Self {
            entity_id,
            hand,
            location: (0.0, 0.0, 0.0),
            sneaking,
        }
    }

    /// Create an interact packet with an explicit target location (the old `INTERACT_AT` case).
    pub fn interact_at(entity_id: i32, x: f64, y: f64, z: f64, hand: Hand, sneaking: bool) -> Self {
        Self {
            entity_id,
            hand,
            location: (x, y, z),
            sneaking,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        write_varint(buf, self.hand as i32);
        crate::packets::clientbound::write_lp_vec3(buf, self.location.0, self.location.1, self.location.2);
        buf.put_u8(if self.sneaking { 1 } else { 0 });
    }
}

// ============================================================================
// Player action packet (digging, etc.)
// ============================================================================

/// Player action status
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum PlayerActionStatus {
    /// Started digging
    StartedDigging = 0,
    /// Cancelled digging
    CancelledDigging = 1,
    /// Finished digging
    FinishedDigging = 2,
    /// Drop item stack
    DropItemStack = 3,
    /// Drop item
    DropItem = 4,
    /// Shoot arrow / finish eating
    ReleaseUseItem = 5,
    /// Swap item in hand
    SwapItemInHand = 6,
}

/// Player action packet - block digging and item actions
///
/// Reference: https://wiki.vg/Protocol#Player_Action
#[derive(Debug, Clone)]
pub struct ServerboundPlayerActionPacket {
    /// Action status
    pub status: PlayerActionStatus,
    /// Block position
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// Block face
    pub face: Direction,
    /// Sequence number for prediction
    pub sequence: i32,
}

impl ServerboundPlayerActionPacket {
    pub const PACKET_ID: i32 = 0x29; // Protocol 774 (1.21.11)

    pub fn new(status: PlayerActionStatus, x: i32, y: i32, z: i32, face: Direction, sequence: i32) -> Self {
        Self {
            status,
            x,
            y,
            z,
            face,
            sequence,
        }
    }

    /// Create a start digging packet
    pub fn start_digging(x: i32, y: i32, z: i32, face: Direction, sequence: i32) -> Self {
        Self::new(PlayerActionStatus::StartedDigging, x, y, z, face, sequence)
    }

    /// Create a finish digging packet
    pub fn finish_digging(x: i32, y: i32, z: i32, face: Direction, sequence: i32) -> Self {
        Self::new(PlayerActionStatus::FinishedDigging, x, y, z, face, sequence)
    }

    /// Create a cancel digging packet
    pub fn cancel_digging(x: i32, y: i32, z: i32, face: Direction, sequence: i32) -> Self {
        Self::new(PlayerActionStatus::CancelledDigging, x, y, z, face, sequence)
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.status as i32);
        // Encode position as a packed i64 (x: 26 bits, z: 26 bits, y: 12 bits)
        let position = ((self.x as i64 & 0x3FFFFFF) << 38)
            | ((self.z as i64 & 0x3FFFFFF) << 12)
            | (self.y as i64 & 0xFFF);
        buf.put_i64(position);
        buf.put_u8(self.face as u8);
        write_varint(buf, self.sequence);
    }
}

// ============================================================================
// Use item on packet (place block, interact with block)
// ============================================================================

/// Use item on packet - place block or interact with block
///
/// Reference: https://wiki.vg/Protocol#Use_Item_On
#[derive(Debug, Clone)]
pub struct ServerboundUseItemOnPacket {
    /// Hand used
    pub hand: Hand,
    /// Block position
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// Face of block clicked
    pub face: Direction,
    /// Cursor position within block (0.0-1.0)
    pub cursor_x: f32,
    pub cursor_y: f32,
    pub cursor_z: f32,
    /// Whether head is inside block
    pub inside_block: bool,
    /// Whether world border prevents placement
    pub world_border_hit: bool,
    /// Sequence number
    pub sequence: i32,
}

impl ServerboundUseItemOnPacket {
    pub const PACKET_ID: i32 = 0x42; // ID 66 in game state registry

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        hand: Hand,
        x: i32,
        y: i32,
        z: i32,
        face: Direction,
        cursor_x: f32,
        cursor_y: f32,
        cursor_z: f32,
        inside_block: bool,
        world_border_hit: bool,
        sequence: i32,
    ) -> Self {
        Self {
            hand,
            x,
            y,
            z,
            face,
            cursor_x,
            cursor_y,
            cursor_z,
            inside_block,
            world_border_hit,
            sequence,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.hand as i32);
        // Encode position as a packed i64
        let position = ((self.x as i64 & 0x3FFFFFF) << 38)
            | ((self.z as i64 & 0x3FFFFFF) << 12)
            | (self.y as i64 & 0xFFF);
        buf.put_i64(position);
        write_varint(buf, self.face as i32);
        buf.put_f32(self.cursor_x);
        buf.put_f32(self.cursor_y);
        buf.put_f32(self.cursor_z);
        buf.put_u8(if self.inside_block { 1 } else { 0 });
        buf.put_u8(if self.world_border_hit { 1 } else { 0 });
        write_varint(buf, self.sequence);
    }
}

// ============================================================================
// Use item packet (use item in air - eat food, throw ender pearl, etc.)
// ============================================================================

/// Use item packet - use item without targeting a block
///
/// Reference: https://wiki.vg/Protocol#Use_Item
#[derive(Debug, Clone)]
pub struct ServerboundUseItemPacket {
    /// Hand used
    pub hand: Hand,
    /// Sequence number
    pub sequence: i32,
    /// Player yaw rotation
    pub yaw: f32,
    /// Player pitch rotation
    pub pitch: f32,
}

impl ServerboundUseItemPacket {
    pub const PACKET_ID: i32 = 0x43; // ID 67 in game state registry

    pub fn new(hand: Hand, sequence: i32, yaw: f32, pitch: f32) -> Self {
        Self {
            hand,
            sequence,
            yaw,
            pitch,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.hand as i32);
        write_varint(buf, self.sequence);
        buf.put_f32(self.yaw);
        buf.put_f32(self.pitch);
    }
}

// ============================================================================
// Pick item from block packet (creative mode middle-click)
// ============================================================================

/// Pick item from block packet - creative middle-click on block
///
/// Reference: https://wiki.vg/Protocol#Pick_Item_From_Block
#[derive(Debug, Clone)]
pub struct ServerboundPickItemFromBlockPacket {
    /// Block position X
    pub x: i32,
    /// Block position Y
    pub y: i32,
    /// Block position Z
    pub z: i32,
    /// Whether to include block entity data
    pub include_data: bool,
}

impl ServerboundPickItemFromBlockPacket {
    pub const PACKET_ID: i32 = 0x24; // ID 36 in game state registry

    pub fn new(x: i32, y: i32, z: i32, include_data: bool) -> Self {
        Self {
            x,
            y,
            z,
            include_data,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        // Position is encoded as long: ((x & 0x3FFFFFF) << 38) | ((z & 0x3FFFFFF) << 12) | (y & 0xFFF)
        let position = ((self.x as i64 & 0x3FFFFFF) << 38)
            | ((self.z as i64 & 0x3FFFFFF) << 12)
            | (self.y as i64 & 0xFFF);
        buf.put_i64(position);
        buf.put_u8(if self.include_data { 1 } else { 0 });
    }
}

// ============================================================================
// Pick item from entity packet (creative mode middle-click on entity)
// ============================================================================

/// Pick item from entity packet - creative middle-click on entity
///
/// Reference: https://wiki.vg/Protocol#Pick_Item_From_Entity
#[derive(Debug, Clone)]
pub struct ServerboundPickItemFromEntityPacket {
    /// Entity ID
    pub entity_id: i32,
    /// Whether to include entity data
    pub include_data: bool,
}

impl ServerboundPickItemFromEntityPacket {
    pub const PACKET_ID: i32 = 0x25; // ID 37 in game state registry

    pub fn new(entity_id: i32, include_data: bool) -> Self {
        Self {
            entity_id,
            include_data,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        buf.put_u8(if self.include_data { 1 } else { 0 });
    }
}

// ============================================================================
// Set carried item packet (hotbar slot selection)
// ============================================================================

/// Set carried item packet - player changes hotbar slot selection
///
/// Reference: https://wiki.vg/Protocol#Set_Held_Item_.28serverbound.29
#[derive(Debug, Clone)]
pub struct ServerboundSetCarriedItemPacket {
    /// Hotbar slot (0-8)
    pub slot: i16,
}

impl ServerboundSetCarriedItemPacket {
    pub const PACKET_ID: i32 = 0x35; // 1.21.4

    pub fn new(slot: i16) -> Self {
        Self { slot }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        buf.put_i16(self.slot);
    }
}

// ============================================================================
// Container close packet
// ============================================================================

/// Container close packet - player closes inventory screen
///
/// Reference: https://wiki.vg/Protocol#Close_Container
#[derive(Debug, Clone)]
pub struct ServerboundContainerClosePacket {
    /// Container ID (window ID)
    pub container_id: i32,
}

impl ServerboundContainerClosePacket {
    pub const PACKET_ID: i32 = 0x13; // ID 19 in game state registry

    pub fn new(container_id: i32) -> Self {
        Self { container_id }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.container_id);
    }
}

// ============================================================================
// Container slot state changed packet (crafter slot toggle)
// ============================================================================

/// Container slot state changed packet - toggle crafter slot enabled state
///
/// Reference: https://wiki.vg/Protocol#Container_Slot_State_Changed
/// Used for the crafter block to enable/disable slots
#[derive(Debug, Clone)]
pub struct ServerboundContainerSlotStateChangedPacket {
    /// Slot ID being changed
    pub slot_id: i32,
    /// Container ID (window ID)
    pub container_id: i32,
    /// New state (true = enabled, false = disabled)
    pub new_state: bool,
}

impl ServerboundContainerSlotStateChangedPacket {
    pub const PACKET_ID: i32 = 0x14; // ID 20 in game state registry

    pub fn new(slot_id: i32, container_id: i32, new_state: bool) -> Self {
        Self {
            slot_id,
            container_id,
            new_state,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.slot_id);
        write_varint(buf, self.container_id);
        buf.put_u8(if self.new_state { 1 } else { 0 });
    }
}

// ============================================================================
// Edit book packet
// ============================================================================

/// Edit book packet - player edits or signs a book
///
/// Reference: https://wiki.vg/Protocol#Edit_Book
#[derive(Debug, Clone)]
pub struct ServerboundEditBookPacket {
    /// Hotbar slot containing the book (0-8)
    pub slot: i32,
    /// Pages content
    pub pages: Vec<String>,
    /// Book title (Some = signing, None = just editing)
    pub title: Option<String>,
}

impl ServerboundEditBookPacket {
    pub const PACKET_ID: i32 = 0x18; // ID 24 in game state registry

    pub fn new(slot: i32, pages: Vec<String>, title: Option<String>) -> Self {
        Self { slot, pages, title }
    }

    /// Create a packet for editing (not signing)
    pub fn edit(slot: i32, pages: Vec<String>) -> Self {
        Self::new(slot, pages, None)
    }

    /// Create a packet for signing the book
    pub fn sign(slot: i32, pages: Vec<String>, title: String) -> Self {
        Self::new(slot, pages, Some(title))
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.slot);

        // Write pages as a length-prefixed list
        write_varint(buf, self.pages.len() as i32);
        for page in &self.pages {
            write_string(buf, page);
        }

        // Write title as optional (boolean + string if present)
        if let Some(ref title) = self.title {
            buf.put_u8(1);
            write_string(buf, title);
        } else {
            buf.put_u8(0);
        }
    }
}

// ============================================================================
// Container button click packet
// ============================================================================

/// Container button click packet - enchantment selection, lectern page turn, etc.
///
/// Reference: https://wiki.vg/Protocol#Click_Container_Button
#[derive(Debug, Clone)]
pub struct ServerboundContainerButtonClickPacket {
    /// Container ID (window ID)
    pub container_id: i32,
    /// Button ID (meaning depends on container type)
    pub button_id: i32,
}

impl ServerboundContainerButtonClickPacket {
    pub const PACKET_ID: i32 = 0x11; // ID 17 in game state registry

    pub fn new(container_id: i32, button_id: i32) -> Self {
        Self {
            container_id,
            button_id,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.container_id);
        write_varint(buf, self.button_id);
    }
}

// ============================================================================
// Change game mode packet
// ============================================================================

/// Change game mode packet - player requests game mode change (requires op)
///
/// Reference: https://wiki.vg/Protocol#Change_Game_Mode
#[derive(Debug, Clone)]
pub struct ServerboundChangeGameModePacket {
    /// Requested game mode
    pub mode: GameMode,
}

impl ServerboundChangeGameModePacket {
    pub const PACKET_ID: i32 = 0x05; // ID 5 in game state registry

    pub fn new(mode: GameMode) -> Self {
        Self { mode }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.mode as i32);
    }
}

// ============================================================================
// Command block packets
// ============================================================================

/// Command block mode for Java Edition
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum CommandBlockMode {
    /// Sequence (chain) - green command block
    Sequence = 0,
    /// Auto (repeating) - purple command block
    Auto = 1,
    /// Redstone (impulse) - orange command block
    Redstone = 2,
}

/// Set command block packet - update command block settings
///
/// Reference: https://wiki.vg/Protocol#Set_Command_Block
/// Ported from: ServerboundSetCommandBlockPacket in MCProtocolLib
#[derive(Debug, Clone)]
pub struct ServerboundSetCommandBlockPacket {
    /// Block position X
    pub x: i32,
    /// Block position Y
    pub y: i32,
    /// Block position Z
    pub z: i32,
    /// Command to execute
    pub command: String,
    /// Command block mode
    pub mode: CommandBlockMode,
    /// Track output flag
    pub track_output: bool,
    /// Conditional flag
    pub conditional: bool,
    /// Automatic (always active) flag
    pub automatic: bool,
}

impl ServerboundSetCommandBlockPacket {
    pub const PACKET_ID: i32 = 0x36; // ID 54 in game state registry

    const FLAG_TRACK_OUTPUT: u8 = 0x01;
    const FLAG_CONDITIONAL: u8 = 0x02;
    const FLAG_AUTOMATIC: u8 = 0x04;

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        x: i32,
        y: i32,
        z: i32,
        command: String,
        mode: CommandBlockMode,
        track_output: bool,
        conditional: bool,
        automatic: bool,
    ) -> Self {
        Self {
            x,
            y,
            z,
            command,
            mode,
            track_output,
            conditional,
            automatic,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        // Encode position as a packed i64 (x: 26 bits, z: 26 bits, y: 12 bits)
        let position = ((self.x as i64 & 0x3FFFFFF) << 38)
            | ((self.z as i64 & 0x3FFFFFF) << 12)
            | (self.y as i64 & 0xFFF);
        buf.put_i64(position);
        write_string(buf, &self.command);
        write_varint(buf, self.mode as i32);

        let mut flags: u8 = 0;
        if self.track_output {
            flags |= Self::FLAG_TRACK_OUTPUT;
        }
        if self.conditional {
            flags |= Self::FLAG_CONDITIONAL;
        }
        if self.automatic {
            flags |= Self::FLAG_AUTOMATIC;
        }
        buf.put_u8(flags);
    }
}

// ============================================================================
// Beacon packet
// ============================================================================

/// Set beacon effect packet
///
/// Reference: https://wiki.vg/Protocol#Set_Beacon_Effect
/// Ported from: ServerboundSetBeaconPacket in MCProtocolLib
///
/// Sent when a player selects beacon effects and clicks "Done".
#[derive(Debug, Clone)]
pub struct ServerboundSetBeaconPacket {
    /// Primary effect (potion effect ID), None if not selected
    pub primary_effect: Option<i32>,
    /// Secondary effect (potion effect ID), None if not selected
    pub secondary_effect: Option<i32>,
}

impl ServerboundSetBeaconPacket {
    pub const PACKET_ID: i32 = 0x34; // 1.21.4

    pub fn new(primary_effect: Option<i32>, secondary_effect: Option<i32>) -> Self {
        Self {
            primary_effect,
            secondary_effect,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        // Primary effect
        match self.primary_effect {
            Some(effect) => {
                buf.put_u8(1); // present
                write_varint(buf, effect);
            }
            None => {
                buf.put_u8(0); // not present
            }
        }

        // Secondary effect
        match self.secondary_effect {
            Some(effect) => {
                buf.put_u8(1); // present
                write_varint(buf, effect);
            }
            None => {
                buf.put_u8(0); // not present
            }
        }
    }
}

/// Set command minecart packet - update command block minecart settings
///
/// Reference: https://wiki.vg/Protocol#Set_Command_Block_Minecart
/// Ported from: ServerboundSetCommandMinecartPacket in MCProtocolLib
#[derive(Debug, Clone)]
pub struct ServerboundSetCommandMinecartPacket {
    /// Entity ID of the minecart
    pub entity_id: i32,
    /// Command to execute
    pub command: String,
    /// Track output flag
    pub track_output: bool,
}

impl ServerboundSetCommandMinecartPacket {
    pub const PACKET_ID: i32 = 0x37; // 1.21.4 (was incorrect at 0x33)

    pub fn new(entity_id: i32, command: String, track_output: bool) -> Self {
        Self {
            entity_id,
            command,
            track_output,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        write_string(buf, &self.command);
        buf.put_u8(if self.track_output { 1 } else { 0 });
    }
}

// ============================================================================
// Set creative mode slot packet
// ============================================================================

/// Set creative mode slot packet - creative-mode inventory edits (place/destroy/drag) that
/// bypass the normal click-simulation protocol.
///
/// Ported from: `ServerboundSetCreativeModeSlotPacket` in MCProtocolLib
/// (`org/geysermc/mcprotocollib/protocol/packet/ingame/serverbound/inventory/ServerboundSetCreativeModeSlotPacket.java`).
///
/// Used by Java Geyser's `PlayerInventoryTranslator` (see `translateRequest`/
/// `translateCreativeRequest`/`sendCreativeAction`) to sync the Java server's view of a
/// creative-mode player's inventory after actions - most relevantly here, `DESTROY` - that it
/// handles by mutating `Inventory`/`GeyserItemStack` state directly instead of going through
/// `ClickPlan`/`ServerboundContainerClickPacket`.
#[derive(Debug, Clone)]
pub struct ServerboundSetCreativeModeSlotPacket {
    /// Slot index. `-1` means "no slot" (e.g. dropping directly from the creative menu).
    pub slot: i16,
    /// The item now in that slot (or `None`/empty to clear it).
    pub clicked_item: crate::packets::clientbound::ItemStackJava,
}

impl ServerboundSetCreativeModeSlotPacket {
    pub const PACKET_ID: i32 = 0x38; // ID 56 in game state registry

    pub fn new(slot: i16, clicked_item: crate::packets::clientbound::ItemStackJava) -> Self {
        Self { slot, clicked_item }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        buf.put_i16(self.slot);
        crate::packets::clientbound::write_optional_item_stack(buf, &self.clicked_item);
    }
}

// ============================================================================
// Sign update packet
// ============================================================================

/// Sign update packet - player edits a sign
///
/// Reference: https://wiki.vg/Protocol#Update_Sign
/// Ported from: ServerboundSignUpdatePacket in MCProtocolLib
#[derive(Debug, Clone)]
pub struct ServerboundSignUpdatePacket {
    /// Block position X
    pub x: i32,
    /// Block position Y
    pub y: i32,
    /// Block position Z
    pub z: i32,
    /// Whether editing front text (true) or back text (false)
    pub is_front_text: bool,
    /// Sign lines (exactly 4 lines)
    pub lines: [String; 4],
}

impl ServerboundSignUpdatePacket {
    pub const PACKET_ID: i32 = 0x3D; // ID 61 in game state registry

    pub fn new(x: i32, y: i32, z: i32, is_front_text: bool, lines: [String; 4]) -> Self {
        Self {
            x,
            y,
            z,
            is_front_text,
            lines,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        // Encode position as a packed i64 (x: 26 bits, z: 26 bits, y: 12 bits)
        let position = ((self.x as i64 & 0x3FFFFFF) << 38)
            | ((self.z as i64 & 0x3FFFFFF) << 12)
            | (self.y as i64 & 0xFFF);
        buf.put_i64(position);
        buf.put_u8(if self.is_front_text { 1 } else { 0 });
        for line in &self.lines {
            write_string(buf, line);
        }
    }
}

// ============================================================================
// Set game rule packet
// ============================================================================

/// Set game rule packet - sent when a player edits a game rule via the client's game rule UI
///
/// New in protocol 775 (26.1).
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/serverbound/ServerboundSetGameRulePacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/serverbound/ServerboundSetGameRulePacket.java
#[derive(Debug, Clone, Default)]
pub struct ServerboundSetGameRulePacket {
    /// Game rule key -> string value, e.g. ("minecraft:do_daylight_cycle", "true")
    pub entries: std::collections::HashMap<crate::data::ResourceKey, String>,
}

impl ServerboundSetGameRulePacket {
    /// ID 57 (0x39) at protocol 775 - see `minecraft_codec.rs`'s serverbound registration.
    pub const PACKET_ID: i32 = 0x39;

    pub fn new(entries: std::collections::HashMap<crate::data::ResourceKey, String>) -> Self {
        Self { entries }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entries.len() as i32);
        for (key, value) in &self.entries {
            key.write(buf);
            write_string(buf, value);
        }
    }
}

impl MinecraftPacket for ServerboundSetGameRulePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let size = read_varint(buf)? as usize;
        let mut entries = std::collections::HashMap::with_capacity(size);
        for _ in 0..size {
            let key = crate::data::ResourceKey::read(buf)?;
            let value = read_string(buf)?;
            entries.insert(key, value);
        }
        Ok(Self { entries })
    }
}

#[cfg(test)]
mod set_game_rule_tests {
    use super::*;

    #[test]
    fn round_trips() {
        let mut entries = std::collections::HashMap::new();
        entries.insert(crate::data::ResourceKey::minecraft("keep_inventory"), "true".to_string());
        let packet = ServerboundSetGameRulePacket::new(entries);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        let mut frozen: Bytes = buf.freeze();
        let decoded = ServerboundSetGameRulePacket::deserialize(&mut frozen).expect("should decode");
        assert_eq!(decoded.entries.len(), 1);
        assert_eq!(
            decoded.entries.get(&crate::data::ResourceKey::minecraft("keep_inventory")),
            Some(&"true".to_string())
        );
    }
}

// ============================================================================
// Set jigsaw block packet
// ============================================================================

/// Set jigsaw block packet - player edits a jigsaw block
///
/// Reference: https://wiki.vg/Protocol#Set_Jigsaw_Block
/// Ported from: ServerboundSetJigsawBlockPacket in MCProtocolLib
#[derive(Debug, Clone)]
pub struct ServerboundSetJigsawBlockPacket {
    /// Block position X
    pub x: i32,
    /// Block position Y
    pub y: i32,
    /// Block position Z
    pub z: i32,
    /// Jigsaw name (resource location)
    pub name: String,
    /// Target name (resource location)
    pub target: String,
    /// Pool name (resource location)
    pub pool: String,
    /// Final state string
    pub final_state: String,
    /// Joint type ("rollable" or "aligned")
    pub joint_type: String,
    /// Selection priority
    pub selection_priority: i32,
    /// Placement priority
    pub placement_priority: i32,
}

impl ServerboundSetJigsawBlockPacket {
    pub const PACKET_ID: i32 = 0x3A; // ID 58 in game state registry

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        x: i32,
        y: i32,
        z: i32,
        name: String,
        target: String,
        pool: String,
        final_state: String,
        joint_type: String,
        selection_priority: i32,
        placement_priority: i32,
    ) -> Self {
        Self {
            x,
            y,
            z,
            name,
            target,
            pool,
            final_state,
            joint_type,
            selection_priority,
            placement_priority,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        // Encode position as a packed i64 (x: 26 bits, z: 26 bits, y: 12 bits)
        let position = ((self.x as i64 & 0x3FFFFFF) << 38)
            | ((self.z as i64 & 0x3FFFFFF) << 12)
            | (self.y as i64 & 0xFFF);
        buf.put_i64(position);
        write_string(buf, &self.name);
        write_string(buf, &self.target);
        write_string(buf, &self.pool);
        write_string(buf, &self.final_state);
        write_string(buf, &self.joint_type);
        write_varint(buf, self.selection_priority);
        write_varint(buf, self.placement_priority);
    }
}

// ============================================================================
// Set structure block packet
// ============================================================================

/// Structure block action
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateStructureBlockAction {
    /// Update data only
    UpdateData = 0,
    /// Save structure
    SaveStructure = 1,
    /// Load structure
    LoadStructure = 2,
    /// Detect size
    DetectSize = 3,
}

/// Structure block mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateStructureBlockMode {
    /// Save mode
    Save = 0,
    /// Load mode
    Load = 1,
    /// Corner mode
    Corner = 2,
    /// Data mode
    Data = 3,
}

/// Structure mirror type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaStructureMirror {
    /// No mirror
    None = 0,
    /// Mirror left/right
    LeftRight = 1,
    /// Mirror front/back
    FrontBack = 2,
}

/// Structure rotation type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaStructureRotation {
    /// No rotation
    None = 0,
    /// 90 degrees clockwise
    Clockwise90 = 1,
    /// 180 degrees
    Clockwise180 = 2,
    /// 270 degrees (90 counterclockwise)
    Counterclockwise90 = 3,
}

/// Set structure block packet - configure a structure block
///
/// Reference: https://wiki.vg/Protocol#Set_Structure_Block
/// Ported from: ServerboundSetStructureBlockPacket in MCProtocolLib
#[derive(Debug, Clone)]
pub struct ServerboundSetStructureBlockPacket {
    /// Block position X
    pub x: i32,
    /// Block position Y
    pub y: i32,
    /// Block position Z
    pub z: i32,
    /// Action to perform
    pub action: UpdateStructureBlockAction,
    /// Structure block mode
    pub mode: UpdateStructureBlockMode,
    /// Structure name
    pub name: String,
    /// Offset X
    pub offset_x: i8,
    /// Offset Y
    pub offset_y: i8,
    /// Offset Z
    pub offset_z: i8,
    /// Size X
    pub size_x: u8,
    /// Size Y
    pub size_y: u8,
    /// Size Z
    pub size_z: u8,
    /// Mirror setting
    pub mirror: JavaStructureMirror,
    /// Rotation setting
    pub rotation: JavaStructureRotation,
    /// Metadata string
    pub metadata: String,
    /// Integrity (0.0-1.0)
    pub integrity: f32,
    /// Seed for randomization
    pub seed: i64,
    /// Ignore entities flag
    pub ignore_entities: bool,
    /// Show air blocks flag
    pub show_air: bool,
    /// Show bounding box flag
    pub show_bounding_box: bool,
    /// Strict mode flag
    pub strict: bool,
}

impl ServerboundSetStructureBlockPacket {
    // Bug fix: this previously collided with ServerboundSetCommandMinecartPacket
    // (both 0x36/54). Per the game state registry order in minecraft_codec.rs,
    // SetJigsawBlock is ID 56 (0x38) and SetStructureBlock is registered right
    // after it at ID 57 (0x39, intentionally left as a `skip_serverbound` slot
    // there since only the packet ID is needed for sending - the type itself is
    // used directly by session.rs for structure block editing, not deserialized
    // through the registry).
    pub const PACKET_ID: i32 = 0x3B; // ID 59 in game state registry

    const FLAG_IGNORE_ENTITIES: u8 = 0x01;
    const FLAG_SHOW_AIR: u8 = 0x02;
    const FLAG_SHOW_BOUNDING_BOX: u8 = 0x04;
    const FLAG_STRICT: u8 = 0x08;

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        x: i32,
        y: i32,
        z: i32,
        action: UpdateStructureBlockAction,
        mode: UpdateStructureBlockMode,
        name: String,
        offset_x: i8,
        offset_y: i8,
        offset_z: i8,
        size_x: u8,
        size_y: u8,
        size_z: u8,
        mirror: JavaStructureMirror,
        rotation: JavaStructureRotation,
        integrity: f32,
        seed: i64,
        ignore_entities: bool,
        show_bounding_box: bool,
    ) -> Self {
        Self {
            x,
            y,
            z,
            action,
            mode,
            name,
            offset_x,
            offset_y,
            offset_z,
            size_x,
            size_y,
            size_z,
            mirror,
            rotation,
            metadata: String::new(),
            integrity,
            seed,
            ignore_entities,
            show_air: false,
            show_bounding_box,
            strict: false,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        // Encode position as a packed i64 (x: 26 bits, z: 26 bits, y: 12 bits)
        let position = ((self.x as i64 & 0x3FFFFFF) << 38)
            | ((self.z as i64 & 0x3FFFFFF) << 12)
            | (self.y as i64 & 0xFFF);
        buf.put_i64(position);
        write_varint(buf, self.action as i32);
        write_varint(buf, self.mode as i32);
        write_string(buf, &self.name);
        buf.put_i8(self.offset_x);
        buf.put_i8(self.offset_y);
        buf.put_i8(self.offset_z);
        buf.put_u8(self.size_x);
        buf.put_u8(self.size_y);
        buf.put_u8(self.size_z);
        write_varint(buf, self.mirror as i32);
        write_varint(buf, self.rotation as i32);
        write_string(buf, &self.metadata);
        buf.put_f32(self.integrity);
        write_varlong(buf, self.seed);

        let mut flags: u8 = 0;
        if self.ignore_entities {
            flags |= Self::FLAG_IGNORE_ENTITIES;
        }
        if self.show_air {
            flags |= Self::FLAG_SHOW_AIR;
        }
        if self.show_bounding_box {
            flags |= Self::FLAG_SHOW_BOUNDING_BOX;
        }
        if self.strict {
            flags |= Self::FLAG_STRICT;
        }
        buf.put_u8(flags);
    }
}

#[cfg(test)]
mod set_structure_block_id_tests {
    use super::*;

    #[test]
    fn packet_id_does_not_collide_with_set_command_minecart() {
        // Regression test: ServerboundSetStructureBlockPacket previously used the
        // same wire ID as ServerboundSetCommandMinecartPacket, so the
        // Java server would misinterpret one as the other. SetStructureBlock is
        // registered after SetJigsawBlock in the game state registry, so its real ID
        // is one higher. Protocol 775 (26.1) shifted both IDs by +2 vs. protocol 774
        // (SetJigsawBlock 56->58, SetStructureBlock 57->59) due to `ServerboundSetGameRulePacket`
        // being inserted before SetJigsawBlock - see minecraft_codec.rs.
        assert_eq!(ServerboundSetJigsawBlockPacket::PACKET_ID, 0x3A);
        assert_eq!(ServerboundSetStructureBlockPacket::PACKET_ID, 0x3B);
        assert_ne!(
            ServerboundSetStructureBlockPacket::PACKET_ID,
            ServerboundSetCommandMinecartPacket::PACKET_ID
        );
    }
}

// ============================================================================
// Select trade packet (villager trading)
// ============================================================================

/// Select merchant trade packet
///
/// Sent when the player selects a trade from a villager's trade list.
///
/// Reference: https://wiki.vg/Protocol#Select_Merchant_Trade
#[derive(Debug, Clone)]
pub struct ServerboundSelectTradePacket {
    /// The slot index of the selected trade (0-indexed)
    pub slot: i32,
}

impl ServerboundSelectTradePacket {
    pub const PACKET_ID: i32 = 0x33; // ID 51 in game state registry

    pub fn new(slot: i32) -> Self {
        Self { slot }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.slot);
    }
}

// ============================================================================
// Container click packet
// ============================================================================

/// Container action type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ContainerActionType {
    /// Normal click on item
    ClickItem = 0,
    /// Shift-click on item
    ShiftClickItem = 1,
    /// Move to hotbar (number keys)
    MoveToHotbarSlot = 2,
    /// Creative grab max stack
    CreativeGrabMaxStack = 3,
    /// Drop item (Q key)
    DropItem = 4,
    /// Spread item (drag)
    SpreadItem = 5,
    /// Fill stack (double-click)
    FillStack = 6,
}

/// Click item action (for ContainerActionType::ClickItem)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ClickItemAction {
    LeftClick = 0,
    RightClick = 1,
}

/// Shift click action
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ShiftClickItemAction {
    LeftClick = 0,
    RightClick = 1,
}

/// Drop item action
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DropItemAction {
    /// Drop single item
    DropOne = 0,
    /// Drop entire stack
    DropStack = 1,
    /// Left click outside (drop entire held stack)
    DropAllOutside = 2,
    /// Right click outside (drop single item from held stack)
    DropOneOutside = 3,
}

// ============================================================================
// Client tick end packet
// ============================================================================

/// Client tick end packet - sent after each client tick
///
/// Reference: https://wiki.vg/Protocol#Client_Tick_End
/// Ported from: ServerboundClientTickEndPacket in MCProtocolLib
///
/// This is an empty packet that signals the end of a client tick.
/// It should be sent after movement packets to keep anticheat systems happy.
#[derive(Debug, Clone, Copy, Default)]
pub struct ServerboundClientTickEndPacket;

impl ServerboundClientTickEndPacket {
    pub const PACKET_ID: i32 = 0x0D; // 1.21.4

    pub fn new() -> Self {
        Self
    }

    pub fn encode(&self, _: &mut BytesMut) {
        // No payload - marker packet per protocol spec
    }
}

// ============================================================================
// Custom query answer packet (login phase)
// ============================================================================

/// Custom query answer packet - response to server's custom query during login
///
/// Reference: https://wiki.vg/Protocol#Login_Plugin_Response
/// Ported from: ServerboundCustomQueryAnswerPacket in MCProtocolLib
///
/// A vanilla client doesn't know any plugin messages in the login state,
/// so it responds with null (None) for all queries. This is required for
/// compatibility with mods like Fabric API.
#[derive(Debug, Clone)]
pub struct ServerboundCustomQueryAnswerPacket {
    /// Message ID from the server's query
    pub message_id: i32,
    /// Response data (None = "don't understand this query")
    pub data: Option<Vec<u8>>,
}

impl ServerboundCustomQueryAnswerPacket {
    /// Packet ID in login phase (not play phase!)
    pub const PACKET_ID: i32 = 0x02; // Login phase packet ID

    pub fn new(message_id: i32, data: Option<Vec<u8>>) -> Self {
        Self { message_id, data }
    }

    /// Create a null response (standard for vanilla-compatible response)
    pub fn null_response(message_id: i32) -> Self {
        Self {
            message_id,
            data: None,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.message_id);
        match &self.data {
            Some(payload) => {
                buf.put_u8(1); // present
                buf.put_slice(payload);
            }
            None => {
                buf.put_u8(0); // not present (null response)
            }
        }
    }

    pub fn decode(buf: &mut Bytes) -> Result<Self> {
        let message_id = read_varint(buf)?;
        let has_data = buf.get_u8() != 0;
        let data = if has_data {
            Some(buf.to_vec())
        } else {
            None
        };
        Ok(Self { message_id, data })
    }
}

// ============================================================================
// Container click packet
// ============================================================================

/// Container click packet - inventory interactions
///
/// Reference: https://wiki.vg/Protocol#Click_Container
/// Ported from: ServerboundContainerClickPacket in MCProtocolLib
///
/// This is the main packet for inventory interactions (clicking slots,
/// shift-clicking, dropping items, etc.)
#[derive(Debug, Clone)]
pub struct ServerboundContainerClickPacket {
    /// Container ID (window ID, 0 for player inventory)
    pub container_id: i32,
    /// State ID from server (for synchronization)
    pub state_id: i32,
    /// Slot that was clicked (-999 for outside click)
    pub slot: i16,
    /// Action type
    pub action_type: ContainerActionType,
    /// Action parameter (meaning depends on action_type)
    pub action_param: u8,
    /// Changed slots: map of slot -> new item state
    pub changed_slots: Vec<(i16, Option<HashedStack>)>,
    /// Carried item (cursor) state after action
    pub carried_item: Option<HashedStack>,
}

/// Hashed representation of an item stack, as sent since Java 1.21.5.
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/HashedStack.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/item/HashedStack.java
///
/// Unlike a full `ItemStack`, this does not carry component *values* - only a
/// per-component `crc32c` hash (see `geyserite-core`'s `item::hashing` module,
/// which ports `org/geysermc/geyser/item/hashing/DataComponentHashers.java`),
/// plus the set of default components explicitly removed from this stack. The
/// server uses this to validate the client's predicted item state.
#[derive(Debug, Clone, Default)]
pub struct HashedStack {
    /// Item (registry) ID
    pub item_id: i32,
    /// Item count
    pub count: i32,
    /// Components patched onto the default item: (component type ID, crc32c hash of the value)
    pub added_components: Vec<(i32, i32)>,
    /// Default components explicitly removed from this stack (component type IDs)
    pub removed_components: Vec<i32>,
}

impl HashedStack {
    /// A stack with no data component patch (matches vanilla's un-patched item stacks).
    pub fn unpatched(item_id: i32, count: i32) -> Self {
        Self {
            item_id,
            count,
            added_components: Vec::new(),
            removed_components: Vec::new(),
        }
    }

    fn read(buf: &mut Bytes) -> Result<Self> {
        let item_id = read_varint(buf)?;
        let count = read_varint(buf)?;

        let added_len = read_varint(buf)?;
        let mut added_components = Vec::with_capacity(added_len.max(0) as usize);
        for _ in 0..added_len {
            let component_id = read_varint(buf)?;
            let hash = buf.get_i32();
            added_components.push((component_id, hash));
        }

        let removed_len = read_varint(buf)?;
        let mut removed_components = Vec::with_capacity(removed_len.max(0) as usize);
        for _ in 0..removed_len {
            removed_components.push(read_varint(buf)?);
        }

        Ok(Self {
            item_id,
            count,
            added_components,
            removed_components,
        })
    }

    fn write(&self, buf: &mut BytesMut) {
        write_varint(buf, self.item_id);
        write_varint(buf, self.count);

        write_varint(buf, self.added_components.len() as i32);
        for (component_id, hash) in &self.added_components {
            write_varint(buf, *component_id);
            buf.put_i32(*hash);
        }

        write_varint(buf, self.removed_components.len() as i32);
        for component_id in &self.removed_components {
            write_varint(buf, *component_id);
        }
    }
}

impl ServerboundContainerClickPacket {
    pub const PACKET_ID: i32 = 0x12; // ID 18 in game state registry

    /// Click outside slot for dropping cursor
    pub const CLICK_OUTSIDE_SLOT: i16 = -999;

    /// Create a left click on a slot
    pub fn left_click(container_id: i32, state_id: i32, slot: i16) -> Self {
        Self {
            container_id,
            state_id,
            slot,
            action_type: ContainerActionType::ClickItem,
            action_param: ClickItemAction::LeftClick as u8,
            changed_slots: vec![],
            carried_item: None,
        }
    }

    /// Create a right click on a slot
    pub fn right_click(container_id: i32, state_id: i32, slot: i16) -> Self {
        Self {
            container_id,
            state_id,
            slot,
            action_type: ContainerActionType::ClickItem,
            action_param: ClickItemAction::RightClick as u8,
            changed_slots: vec![],
            carried_item: None,
        }
    }

    /// Create a shift-left-click on a slot
    pub fn shift_click(container_id: i32, state_id: i32, slot: i16) -> Self {
        Self {
            container_id,
            state_id,
            slot,
            action_type: ContainerActionType::ShiftClickItem,
            action_param: ShiftClickItemAction::LeftClick as u8,
            changed_slots: vec![],
            carried_item: None,
        }
    }

    /// Create a drop single item action (Q key)
    pub fn drop_one(container_id: i32, state_id: i32, slot: i16) -> Self {
        Self {
            container_id,
            state_id,
            slot,
            action_type: ContainerActionType::DropItem,
            action_param: DropItemAction::DropOne as u8,
            changed_slots: vec![],
            carried_item: None,
        }
    }

    /// Create a drop entire stack action (Ctrl+Q)
    pub fn drop_stack(container_id: i32, state_id: i32, slot: i16) -> Self {
        Self {
            container_id,
            state_id,
            slot,
            action_type: ContainerActionType::DropItem,
            action_param: DropItemAction::DropStack as u8,
            changed_slots: vec![],
            carried_item: None,
        }
    }

    /// Create a click outside (drop held items)
    pub fn click_outside_drop_all(container_id: i32, state_id: i32) -> Self {
        Self {
            container_id,
            state_id,
            slot: Self::CLICK_OUTSIDE_SLOT,
            action_type: ContainerActionType::ClickItem,
            action_param: ClickItemAction::LeftClick as u8,
            changed_slots: vec![],
            carried_item: None,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.container_id);
        write_varint(buf, self.state_id);
        buf.put_i16(self.slot);

        // Action param - for DROP_ITEM, param is mod 2
        let param = if self.action_type == ContainerActionType::DropItem {
            self.action_param % 2
        } else {
            self.action_param
        };
        buf.put_u8(param);
        buf.put_u8(self.action_type as u8);

        // Changed slots
        write_varint(buf, self.changed_slots.len() as i32);
        for (slot, item) in &self.changed_slots {
            buf.put_i16(*slot);
            match item {
                Some(stack) => {
                    buf.put_u8(1); // present
                    stack.write(buf);
                }
                None => {
                    buf.put_u8(0); // not present
                }
            }
        }

        // Carried item
        match &self.carried_item {
            Some(stack) => {
                buf.put_u8(1);
                stack.write(buf);
            }
            None => {
                buf.put_u8(0);
            }
        }
    }
}

// ============================================================================
// Custom payload packet (plugin message)
// ============================================================================

/// Custom payload (plugin message) packet
///
/// Reference: https://wiki.vg/Protocol#Plugin_Message_.28serverbound.2C_play.29
/// Ported from: ServerboundCustomPayloadPacket in MCProtocolLib
///
/// Used to send custom data to the server, including the client brand.
#[derive(Debug, Clone)]
pub struct ServerboundCustomPayloadPacket {
    /// Channel identifier (resource location, e.g., "minecraft:brand")
    pub channel: String,
    /// Payload data
    pub data: Vec<u8>,
}

impl ServerboundCustomPayloadPacket {
    pub const PACKET_ID: i32 = 0x16; // Protocol 774 (1.21.11) play phase
    pub const CONFIG_PACKET_ID: i32 = 0x02; // Configuration phase

    pub fn new(channel: String, data: Vec<u8>) -> Self {
        Self { channel, data }
    }

    /// Create a brand packet with the given brand string
    pub fn brand(brand: &str) -> Self {
        // Brand is sent as a length-prefixed string in the payload
        let mut data = Vec::new();
        // Write string length as varint
        let len = brand.len();
        if len < 128 {
            data.push(len as u8);
        } else {
            // Multi-byte varint
            let mut val = len;
            while val >= 0x80 {
                data.push((val as u8 & 0x7F) | 0x80);
                val >>= 7;
            }
            data.push(val as u8);
        }
        // Write string bytes
        data.extend_from_slice(brand.as_bytes());

        Self {
            channel: "minecraft:brand".to_string(),
            data,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_string(buf, &self.channel);
        buf.put_slice(&self.data);
    }
}

// ============================================================================
// Select bundle item packet
// ============================================================================

/// Select bundle item packet - selects an item within a bundle
///
/// Reference: https://wiki.vg/Protocol#Select_Bundle_Item
/// Ported from: ServerboundSelectBundleItemPacket in MCProtocolLib
///
/// This packet is sent to select a specific item from within a bundle
/// before extracting it with a right-click.
#[derive(Debug, Clone)]
pub struct ServerboundSelectBundleItemPacket {
    /// The inventory slot containing the bundle
    pub slot_id: i32,
    /// The index of the item within the bundle to select
    pub selected_item_index: i32,
}

impl ServerboundSelectBundleItemPacket {
    pub const PACKET_ID: i32 = 0x03; // 1.21.4 (third serverbound packet in game state)

    pub fn new(slot_id: i32, selected_item_index: i32) -> Self {
        Self {
            slot_id,
            selected_item_index,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.slot_id);
        write_varint(buf, self.selected_item_index);
    }
}

/// Resource pack response status
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ResourcePackResponseStatus {
    /// Pack successfully downloaded
    SuccessfullyDownloaded = 0,
    /// Pack declined by client
    Declined = 1,
    /// Pack failed to download
    FailedDownload = 2,
    /// Pack accepted
    Accepted = 3,
    /// Pack downloaded (Java 1.20.3+)
    Downloaded = 4,
    /// Pack download request not valid
    InvalidUrl = 5,
    /// Pack failed to reload
    FailedReload = 6,
    /// Pack discarded
    Discarded = 7,
}

/// Resource pack response packet - client response to resource pack request
///
/// Reference: https://wiki.vg/Protocol#Resource_Pack_Response_.28configuration.29
#[derive(Debug, Clone)]
pub struct ServerboundResourcePackResponsePacket {
    /// Resource pack UUID
    pub pack_id: uuid::Uuid,
    /// Response status
    pub status: ResourcePackResponseStatus,
}

impl ServerboundResourcePackResponsePacket {
    pub const PACKET_ID: i32 = 0x06; // Configuration phase, 1.21.4

    pub fn new(pack_id: uuid::Uuid, status: ResourcePackResponseStatus) -> Self {
        Self { pack_id, status }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        // Write UUID (16 bytes, big-endian)
        buf.put_u64((self.pack_id.as_u128() >> 64) as u64);
        buf.put_u64(self.pack_id.as_u128() as u64);
        // Write status as VarInt
        write_varint(buf, self.status as i32);
    }
}

// ============================================================================
// Recipe book change settings packet
// ============================================================================

/// Crafting book state type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum CraftingBookStateType {
    /// 3x3 crafting table
    Crafting = 0,
    /// Furnace
    Furnace = 1,
    /// Blast furnace
    BlastFurnace = 2,
    /// Smoker
    Smoker = 3,
}

/// Recipe book change settings packet
///
/// Sent when player opens/closes recipe book or toggles filtering.
///
/// Reference: https://wiki.vg/Protocol#Recipe_Book_Change_Settings
/// Ported from: ServerboundRecipeBookChangeSettingsPacket in MCProtocolLib
#[derive(Debug, Clone)]
pub struct ServerboundRecipeBookChangeSettingsPacket {
    /// The book type (crafting, furnace, etc.)
    pub book_type: CraftingBookStateType,
    /// Whether the recipe book is open
    pub book_open: bool,
    /// Whether filtering is active
    pub filter_active: bool,
}

impl ServerboundRecipeBookChangeSettingsPacket {
    pub const PACKET_ID: i32 = 0x2E; // ID 46 in game state registry

    pub fn new(book_type: CraftingBookStateType, book_open: bool, filter_active: bool) -> Self {
        Self {
            book_type,
            book_open,
            filter_active,
        }
    }

    /// Create a crafting recipe book settings packet
    pub fn crafting(book_open: bool, filter_active: bool) -> Self {
        Self::new(CraftingBookStateType::Crafting, book_open, filter_active)
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.book_type as i32);
        buf.put_u8(if self.book_open { 1 } else { 0 });
        buf.put_u8(if self.filter_active { 1 } else { 0 });
    }
}

// ============================================================================
// Data packs / resource packs
// ============================================================================

// Use KnownPackEntry from clientbound module
pub use super::clientbound::KnownPackEntry;

/// Select known packs packet - response to server's known packs query
///
/// Sent during configuration phase to tell the server which data packs
/// the client recognizes.
///
/// Reference: https://wiki.vg/Protocol#Select_Known_Packs
#[derive(Debug, Clone)]
pub struct ServerboundSelectKnownPacksPacket {
    /// List of known packs that the client recognizes
    pub known_packs: Vec<KnownPackEntry>,
}

impl ServerboundSelectKnownPacksPacket {
    pub const PACKET_ID: i32 = 0x07; // Configuration phase, 1.21.4

    pub fn new(known_packs: Vec<KnownPackEntry>) -> Self {
        Self { known_packs }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.known_packs.len() as i32);
        for pack in &self.known_packs {
            write_string(buf, &pack.namespace);
            write_string(buf, &pack.id);
            write_string(buf, &pack.version);
        }
    }
}

/// Player input packet - sends player movement input state
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/serverbound/level/ServerboundPlayerInputPacket.java
///
/// Sent every tick when the player's input state changes. Contains flags for
/// directional movement, jumping, sneaking, and sprinting.
///
/// Reference: https://wiki.vg/Protocol#Player_Input
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerboundPlayerInputPacket {
    /// Moving forward
    pub forward: bool,
    /// Moving backward
    pub backward: bool,
    /// Strafing left
    pub left: bool,
    /// Strafing right
    pub right: bool,
    /// Jumping
    pub jump: bool,
    /// Sneaking/shifting
    pub shift: bool,
    /// Sprinting
    pub sprint: bool,
}

impl ServerboundPlayerInputPacket {
    // ID 42 in game state registry
    pub const PACKET_ID: i32 = 0x2B;

    // Flag constants
    const FLAG_FORWARD: u8 = 0x01;
    const FLAG_BACKWARD: u8 = 0x02;
    const FLAG_LEFT: u8 = 0x04;
    const FLAG_RIGHT: u8 = 0x08;
    const FLAG_JUMP: u8 = 0x10;
    const FLAG_SHIFT: u8 = 0x20;
    const FLAG_SPRINT: u8 = 0x40;

    pub fn new(
        forward: bool,
        backward: bool,
        left: bool,
        right: bool,
        jump: bool,
        shift: bool,
        sprint: bool,
    ) -> Self {
        Self {
            forward,
            backward,
            left,
            right,
            jump,
            shift,
            sprint,
        }
    }

    /// Create a packet with no input (all false)
    pub fn empty() -> Self {
        Self::new(false, false, false, false, false, false, false)
    }

    /// Create a packet from input flags byte
    pub fn from_flags(flags: u8) -> Self {
        Self {
            forward: (flags & Self::FLAG_FORWARD) != 0,
            backward: (flags & Self::FLAG_BACKWARD) != 0,
            left: (flags & Self::FLAG_LEFT) != 0,
            right: (flags & Self::FLAG_RIGHT) != 0,
            jump: (flags & Self::FLAG_JUMP) != 0,
            shift: (flags & Self::FLAG_SHIFT) != 0,
            sprint: (flags & Self::FLAG_SPRINT) != 0,
        }
    }

    /// Convert to flags byte
    pub fn to_flags(&self) -> u8 {
        let mut flags = 0u8;
        if self.forward {
            flags |= Self::FLAG_FORWARD;
        }
        if self.backward {
            flags |= Self::FLAG_BACKWARD;
        }
        if self.left {
            flags |= Self::FLAG_LEFT;
        }
        if self.right {
            flags |= Self::FLAG_RIGHT;
        }
        if self.jump {
            flags |= Self::FLAG_JUMP;
        }
        if self.shift {
            flags |= Self::FLAG_SHIFT;
        }
        if self.sprint {
            flags |= Self::FLAG_SPRINT;
        }
        flags
    }

    /// Builder pattern - set forward
    pub fn with_forward(mut self, forward: bool) -> Self {
        self.forward = forward;
        self
    }

    /// Builder pattern - set backward
    pub fn with_backward(mut self, backward: bool) -> Self {
        self.backward = backward;
        self
    }

    /// Builder pattern - set left
    pub fn with_left(mut self, left: bool) -> Self {
        self.left = left;
        self
    }

    /// Builder pattern - set right
    pub fn with_right(mut self, right: bool) -> Self {
        self.right = right;
        self
    }

    /// Builder pattern - set jump
    pub fn with_jump(mut self, jump: bool) -> Self {
        self.jump = jump;
        self
    }

    /// Builder pattern - set shift
    pub fn with_shift(mut self, shift: bool) -> Self {
        self.shift = shift;
        self
    }

    /// Builder pattern - set sprint
    pub fn with_sprint(mut self, sprint: bool) -> Self {
        self.sprint = sprint;
        self
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        buf.put_u8(self.to_flags());
    }

    pub fn decode(buf: &mut Bytes) -> Result<Self> {
        if buf.remaining() < 1 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "PlayerInput packet too short".to_string(),
            ));
        }
        Ok(Self::from_flags(buf.get_u8()))
    }
}

/// Custom click action packet - sends a custom click action from dialog to server
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/common/serverbound/ServerboundCustomClickActionPacket.java
///
/// Added in 1.21.6 for dialog system support. Sends a custom action identifier
/// along with optional NBT payload data.
///
/// Reference: https://wiki.vg/Protocol#Custom_Click_Action
#[derive(Debug, Clone)]
pub struct ServerboundCustomClickActionPacket {
    /// The action identifier (resource location like "minecraft:submit")
    pub id: String,
    /// Optional NBT payload data
    pub payload: Option<Vec<u8>>,
}

impl ServerboundCustomClickActionPacket {
    // Packet ID 0x41 in 1.21.6 (position 65 in serverbound GAME state)
    pub const PACKET_ID: i32 = 0x44;

    /// Maximum payload size
    const MAX_PAYLOAD_SIZE: usize = 65536;

    pub fn new(id: impl Into<String>, payload: Option<Vec<u8>>) -> Self {
        Self {
            id: id.into(),
            payload,
        }
    }

    /// Create a packet with just an action ID (no payload)
    pub fn with_id(id: impl Into<String>) -> Self {
        Self::new(id, None)
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_string(buf, &self.id);

        // Write payload as length-prefixed NBT
        // Format: varint length, then boolean (has NBT), then NBT if present
        match &self.payload {
            None => {
                // Empty payload: length prefix + boolean false
                write_varint(buf, 1); // length = 1 (just the boolean)
                buf.put_u8(0); // no NBT present
            }
            Some(nbt_data) => {
                // Has payload: length prefix + boolean true + NBT data
                let total_len = 1 + nbt_data.len();
                write_varint(buf, total_len as i32);
                buf.put_u8(1); // has NBT
                buf.put_slice(nbt_data);
            }
        }
    }

    pub fn decode(buf: &mut Bytes) -> Result<Self> {
        let id = read_string(buf)?;

        // Read length-prefixed payload
        let payload_len = read_varint(buf)? as usize;

        if payload_len > Self::MAX_PAYLOAD_SIZE {
            return Err(crate::error::JavaProtocolError::Decoding(
                format!("CustomClickAction payload too large: {payload_len}"),
            ));
        }

        if payload_len == 0 {
            return Ok(Self { id, payload: None });
        }

        if buf.remaining() < payload_len {
            return Err(crate::error::JavaProtocolError::Decoding(
                "CustomClickAction payload incomplete".to_string(),
            ));
        }

        let payload_bytes = buf.copy_to_bytes(payload_len);
        let has_nbt = payload_bytes.first().copied().unwrap_or(0) != 0;

        let payload = if has_nbt && payload_len > 1 {
            Some(payload_bytes[1..].to_vec())
        } else {
            None
        };

        Ok(Self { id, payload })
    }
}

/// Accept code of conduct packet - acknowledges server's code of conduct
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/configuration/serverbound/ServerboundAcceptCodeOfConductPacket.java
///
/// Sent during configuration phase to acknowledge acceptance of the server's
/// code of conduct. This is an empty packet (no data fields).
///
/// Reference: https://wiki.vg/Protocol#Accept_Code_of_Conduct
#[derive(Debug, Clone, Copy, Default)]
pub struct ServerboundAcceptCodeOfConductPacket;

// ============================================================================
// Rename item packet (anvil)
// ============================================================================

/// Rename item packet - sent when player renames item in anvil
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/serverbound/inventory/ServerboundRenameItemPacket.java
///
/// Sent whenever the player types/changes the name in an anvil.
///
/// Reference: https://wiki.vg/Protocol#Rename_Item
#[derive(Debug, Clone)]
pub struct ServerboundRenameItemPacket {
    /// The new name for the item
    pub name: String,
}

impl ServerboundRenameItemPacket {
    pub const PACKET_ID: i32 = 0x30; // ID 48 in game state registry

    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_string(buf, &self.name);
    }
}

impl ServerboundAcceptCodeOfConductPacket {
    // Packet ID 0x09 in 1.21.4 (position 9 in serverbound CONFIGURATION state)
    // Note: This is a configuration-phase packet, not game-phase
    pub const PACKET_ID: i32 = 0x09;

    /// Singleton instance (packet has no data)
    pub const INSTANCE: Self = Self;

    pub fn new() -> Self {
        Self
    }

    /// Encode the packet (no payload - marker packet)
    pub fn encode(&self, _: &mut BytesMut) {
        // No payload - marker packet per protocol spec
    }

    /// Decode the packet (no payload - marker packet)
    pub fn decode(_: &mut Bytes) -> Result<Self> {
        // No payload - marker packet per protocol spec
        Ok(Self)
    }
}

// ============================================================================
// MinecraftPacket trait implementations
// ============================================================================

use crate::registry::MinecraftPacket;

impl MinecraftPacket for ServerboundAcceptTeleportationPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            teleport_id: read_varint(buf)?,
        })
    }
}

impl MinecraftPacket for ServerboundSelectBundleItemPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            slot_id: read_varint(buf)?,
            selected_item_index: read_varint(buf)?,
        })
    }
}

impl MinecraftPacket for ServerboundChangeGameModePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let mode_id = read_varint(buf)?;
        let mode = match mode_id {
            0 => GameMode::Survival,
            1 => GameMode::Creative,
            2 => GameMode::Adventure,
            3 => GameMode::Spectator,
            _ => GameMode::Survival,
        };
        Ok(Self { mode })
    }
}

impl MinecraftPacket for ServerboundChatCommandPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let command = read_string(buf)?;
        Ok(Self { command })
    }
}

impl MinecraftPacket for ServerboundChatCommandSignedPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let command = read_string(buf)?;
        if buf.remaining() < 16 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Signed chat command packet missing timestamp or salt".to_string(),
            ));
        }
        let timestamp = buf.get_i64();
        let salt = buf.get_i64();
        let signature_count = read_varint(buf)?;
        if !(0..=8).contains(&signature_count) {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Signed chat command has too many argument signatures".to_string(),
            ));
        }
        for _ in 0..signature_count {
            let _name = read_string(buf)?;
            if buf.remaining() < 256 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "Signed chat command argument signature is truncated".to_string(),
                ));
            }
            buf.advance(256);
        }
        let offset = read_varint(buf)?;
        if buf.remaining() < 4 {
            return Err(crate::error::JavaProtocolError::Decoding(
                "Signed chat command acknowledgement is truncated".to_string(),
            ));
        }
        let mut acknowledged = [0; 3];
        buf.copy_to_slice(&mut acknowledged);
        Ok(Self {
            command,
            timestamp,
            salt,
            offset,
            acknowledged,
            checksum: buf.get_u8(),
        })
    }
}

impl MinecraftPacket for ServerboundChatPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let message = read_string(buf)?;
        let timestamp = buf.get_i64();
        let salt = buf.get_i64();
        let has_signature = buf.get_u8() != 0;
        let signature = if has_signature {
            let mut sig = vec![0u8; 256];
            buf.copy_to_slice(&mut sig);
            Some(sig)
        } else {
            None
        };
        let message_count = read_varint(buf)?;
        let mut acknowledged = vec![0u8; 3];
        buf.copy_to_slice(&mut acknowledged);
        Ok(Self {
            message,
            timestamp,
            salt,
            has_signature,
            signature,
            message_count,
            acknowledged,
            checksum: buf.try_get_u8().map_err(|_| crate::error::JavaProtocolError::Decoding("Chat packet without checksum".to_string()))?,
        })
    }
}

impl MinecraftPacket for ServerboundChunkBatchReceivedPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            desired_chunks_per_tick: buf.get_f32(),
        })
    }
}

impl MinecraftPacket for ServerboundClientCommandPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let action_id = read_varint(buf)?;
        let action = match action_id {
            0 => ClientCommand::PerformRespawn,
            1 => ClientCommand::RequestStats,
            2 => ClientCommand::RequestGameRuleValues,
            _ => ClientCommand::PerformRespawn,
        };
        Ok(Self { action })
    }
}

/// Client tick end packet singleton
#[derive(Debug, Clone, Copy, Default)]
pub struct ServerboundClientTickEndPacketSingleton;

impl MinecraftPacket for ServerboundClientTickEndPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(_: &mut Bytes) -> Result<Self> {
        // No payload - marker packet per protocol spec
        Ok(Self)
    }
}

impl MinecraftPacket for ServerboundClientInformationPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let locale = read_string(buf)?;
        let view_distance = buf.get_i8();
        let chat_mode = read_varint(buf)?;
        let chat_colors = buf.get_u8() != 0;
        let displayed_skin_parts = buf.get_u8();
        let main_hand = read_varint(buf)?;
        let enable_text_filtering = buf.get_u8() != 0;
        let allow_server_listings = buf.get_u8() != 0;
        let particle_status = read_varint(buf)?;
        Ok(Self {
            locale,
            view_distance,
            chat_mode,
            chat_colors,
            displayed_skin_parts,
            main_hand,
            enable_text_filtering,
            allow_server_listings,
            particle_status,
        })
    }
}

/// Configuration acknowledged packet - empty packet sent to acknowledge config finish
#[derive(Debug, Clone, Copy, Default)]
pub struct ServerboundConfigurationAcknowledgedPacket;

impl ServerboundConfigurationAcknowledgedPacket {
    pub const PACKET_ID: i32 = 0x10;

    pub fn new() -> Self {
        Self
    }

    pub fn encode(&self, _: &mut BytesMut) {
        // No payload - marker packet per protocol spec
    }
}

impl MinecraftPacket for ServerboundConfigurationAcknowledgedPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(_: &mut Bytes) -> Result<Self> {
        // No payload - marker packet per protocol spec
        Ok(Self)
    }
}

impl MinecraftPacket for ServerboundContainerButtonClickPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            container_id: read_varint(buf)?,
            button_id: read_varint(buf)?,
        })
    }
}

impl MinecraftPacket for ServerboundContainerClickPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let container_id = read_varint(buf)?;
        let state_id = read_varint(buf)?;
        let slot = buf.get_i16();
        let action_param = buf.get_u8();
        let action_type_id = buf.get_u8();
        let action_type = match action_type_id {
            0 => ContainerActionType::ClickItem,
            1 => ContainerActionType::ShiftClickItem,
            2 => ContainerActionType::MoveToHotbarSlot,
            3 => ContainerActionType::CreativeGrabMaxStack,
            4 => ContainerActionType::DropItem,
            5 => ContainerActionType::SpreadItem,
            6 => ContainerActionType::FillStack,
            _ => ContainerActionType::ClickItem,
        };
        let changed_slot_count = read_varint(buf)?;
        let mut changed_slots = Vec::new();
        for _ in 0..changed_slot_count {
            let s = buf.get_i16();
            let present = buf.get_u8() != 0;
            let item = if present {
                Some(HashedStack::read(buf)?)
            } else {
                None
            };
            changed_slots.push((s, item));
        }
        let carried_present = buf.get_u8() != 0;
        let carried_item = if carried_present {
            Some(HashedStack::read(buf)?)
        } else {
            None
        };
        Ok(Self {
            container_id,
            state_id,
            slot,
            action_type,
            action_param,
            changed_slots,
            carried_item,
        })
    }
}

#[cfg(test)]
mod container_click_hashed_stack_tests {
    use super::*;

    /// Regression test: `HashedStack` must serialize per MCProtocolLib's
    /// `MinecraftTypes.writeHashedStack`/`readHashedStack` (id: VarInt, count: VarInt,
    /// addedComponents: VarInt-prefixed list of (VarInt id, i32 hash), removedComponents:
    /// VarInt-prefixed list of VarInt ids). A previous version of this struct encoded
    /// `count` as a fixed 4-byte int and had no concept of a component patch at all,
    /// which would desync any real Java server on the first non-empty click.
    #[test]
    fn hashed_stack_round_trips_with_patch() {
        let stack = HashedStack {
            item_id: 5,
            count: 3,
            added_components: vec![(3, 1211405277), (4, -982207288)],
            removed_components: vec![19],
        };
        let mut buf = BytesMut::new();
        stack.write(&mut buf);
        let mut bytes = buf.freeze();
        let decoded = HashedStack::read(&mut bytes).unwrap();
        assert_eq!(decoded.item_id, stack.item_id);
        assert_eq!(decoded.count, stack.count);
        assert_eq!(decoded.added_components, stack.added_components);
        assert_eq!(decoded.removed_components, stack.removed_components);
        assert!(!bytes.has_remaining());
    }

    #[test]
    fn hashed_stack_round_trips_unpatched() {
        let stack = HashedStack::unpatched(1, 64);
        let mut buf = BytesMut::new();
        stack.write(&mut buf);
        let mut bytes = buf.freeze();
        let decoded = HashedStack::read(&mut bytes).unwrap();
        assert_eq!(decoded.item_id, 1);
        assert_eq!(decoded.count, 64);
        assert!(decoded.added_components.is_empty());
        assert!(decoded.removed_components.is_empty());
    }

    #[test]
    fn container_click_packet_round_trips_with_carried_item() {
        let packet = ServerboundContainerClickPacket {
            container_id: 0,
            state_id: 7,
            slot: 36,
            action_type: ContainerActionType::ClickItem,
            action_param: ClickItemAction::LeftClick as u8,
            changed_slots: vec![(36, Some(HashedStack::unpatched(1, 64)))],
            carried_item: Some(HashedStack {
                item_id: 5,
                count: 1,
                added_components: vec![(3, 1211405277)],
                removed_components: vec![],
            }),
        };

        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let mut bytes = buf.freeze();
        let decoded = ServerboundContainerClickPacket::deserialize(&mut bytes).unwrap();

        assert_eq!(decoded.container_id, packet.container_id);
        assert_eq!(decoded.state_id, packet.state_id);
        assert_eq!(decoded.slot, packet.slot);
        assert_eq!(decoded.changed_slots.len(), 1);
        let carried = decoded.carried_item.unwrap();
        assert_eq!(carried.item_id, 5);
        assert_eq!(carried.added_components, vec![(3, 1211405277)]);
        assert!(!bytes.has_remaining());
    }
}

#[cfg(test)]
mod set_creative_mode_slot_tests {
    use super::*;
    use crate::packets::clientbound::ItemStackJava;
    use crate::data::DataComponents;

    /// Regression test: a non-empty item must round-trip per MCProtocolLib's
    /// `MinecraftTypes.writeOptionalItemStack`/`readOptionalItemStack` - count (VarInt) first,
    /// then item id (VarInt), then an (empty, for this port) component patch - matching
    /// `write_optional_item_stack`'s doc comment on why the patch is always empty here.
    #[test]
    fn round_trips_with_item() {
        let packet = ServerboundSetCreativeModeSlotPacket::new(
            36,
            ItemStackJava {
                item_id: 5,
                count: 12,
                data_components: DataComponents::new(),
            },
        );

        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let mut bytes = buf.freeze();
        let decoded = ServerboundSetCreativeModeSlotPacket::deserialize(&mut bytes).unwrap();

        assert_eq!(decoded.slot, 36);
        assert_eq!(decoded.clicked_item.item_id, 5);
        assert_eq!(decoded.clicked_item.count, 12);
        assert!(!bytes.has_remaining());
    }

    /// An empty item (Java's `ItemStack(-1, 0, null)` for a cleared slot - see
    /// `PlayerInventoryTranslator.sendCreativeAction`) must encode as a single `count = 0`
    /// VarInt with nothing else following, and decode back to an empty stack rather than
    /// item id `-1`/count `0` verbatim.
    #[test]
    fn round_trips_empty_item() {
        let packet = ServerboundSetCreativeModeSlotPacket::new(-1, ItemStackJava::empty());

        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        // count=0 VarInt is a single zero byte; nothing else should be written for an empty item.
        assert_eq!(buf.len(), 2 /* i16 slot */ + 1 /* VarInt 0 */);

        let mut bytes = buf.freeze();
        let decoded = ServerboundSetCreativeModeSlotPacket::deserialize(&mut bytes).unwrap();
        assert_eq!(decoded.slot, -1);
        assert!(decoded.clicked_item.is_empty());
        assert!(!bytes.has_remaining());
    }

    /// `PACKET_ID` must stay in sync with the `minecraft_codec.rs` game-state serverbound
    /// registry position (ID 55) - see the `minecraft_codec.rs` comment at that registration
    /// site. A mismatch here would silently send this packet under the wrong id.
    #[test]
    fn packet_id_matches_registry_position() {
        // Protocol 775 (26.1): shifted from 55 to 56 vs. protocol 774 due to
        // `ServerboundAttackPacket` being inserted early in the registry - see minecraft_codec.rs.
        assert_eq!(ServerboundSetCreativeModeSlotPacket::PACKET_ID, 56);
    }
}

impl MinecraftPacket for ServerboundContainerClosePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            container_id: read_varint(buf)?,
        })
    }
}

impl MinecraftPacket for ServerboundContainerSlotStateChangedPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            slot_id: read_varint(buf)?,
            container_id: read_varint(buf)?,
            new_state: buf.get_u8() != 0,
        })
    }
}

impl MinecraftPacket for ServerboundCookieResponsePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let key = read_string(buf)?;
        let present = buf.get_u8() != 0;
        let payload = if present {
            let len = read_varint(buf)? as usize;
            let mut data = vec![0u8; len];
            buf.copy_to_slice(&mut data);
            Some(data)
        } else {
            None
        };
        Ok(Self { key, payload })
    }
}

impl MinecraftPacket for ServerboundCustomQueryAnswerPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Self::decode(buf)
    }
}

impl MinecraftPacket for ServerboundCustomPayloadPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let channel = read_string(buf)?;
        let data = buf.to_vec();
        Ok(Self { channel, data })
    }
}

impl MinecraftPacket for ServerboundEditBookPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let slot = read_varint(buf)?;
        let page_count = read_varint(buf)? as usize;
        let mut pages = Vec::with_capacity(page_count);
        for _ in 0..page_count {
            pages.push(read_string(buf)?);
        }
        let has_title = buf.get_u8() != 0;
        let title = if has_title {
            Some(read_string(buf)?)
        } else {
            None
        };
        Ok(Self { slot, pages, title })
    }
}

impl MinecraftPacket for ServerboundInteractPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        let hand_id = read_varint(buf)?;
        let hand = if hand_id == 0 { Hand::MainHand } else { Hand::OffHand };
        let location = crate::packets::clientbound::read_lp_vec3(buf)?;
        let sneaking = buf.get_u8() != 0;
        Ok(Self {
            entity_id,
            hand,
            location,
            sneaking,
        })
    }
}

/// Attack packet - left-click attack an entity
///
/// New in protocol 775 (26.1): split out of the old `ServerboundInteractPacket`'s `ATTACK`
/// action (see [`ServerboundInteractPacket`] doc).
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/serverbound/player/ServerboundAttackPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/serverbound/player/ServerboundAttackPacket.java
#[derive(Debug, Clone, Copy)]
pub struct ServerboundAttackPacket {
    /// Entity ID being attacked
    pub entity_id: i32,
}

impl ServerboundAttackPacket {
    pub const PACKET_ID: i32 = 0x01; // ID 1 in protocol 775 game state registry (see minecraft_codec.rs)

    pub fn new(entity_id: i32) -> Self {
        Self { entity_id }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
    }
}

impl MinecraftPacket for ServerboundAttackPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        Ok(Self { entity_id })
    }
}

/// Spectator action packet - teleport the spectator's camera to an entity, or stop spectating.
///
/// New in protocol 775 (26.1) as `ServerboundSpectateEntityPacket` with a required `entityId`.
/// Renamed to `ServerboundSpectatorActionPacket` in protocol 776 (26.2), and `entityId` became
/// an `OPTIONAL_VAR_INT` (MCProtocolLib commits `5b6f7a1c` + fixup `e1b1f39f`): wire value `0`
/// means "no entity" (`OptionalInt.empty()`), any other value `N` means entity ID `N - 1`.
///
/// Ported from: org/geysermc/mcprotocollib/protocol/packet/ingame/serverbound/player/ServerboundSpectatorActionPacket.java
/// Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/serverbound/player/ServerboundSpectatorActionPacket.java
#[derive(Debug, Clone, Copy)]
pub struct ServerboundSpectatorActionPacket {
    /// Entity ID to spectate, or `None` to stop spectating an entity.
    pub entity_id: Option<i32>,
}

impl ServerboundSpectatorActionPacket {
    /// Protocol 776 (26.2) play-state serverbound packet ID.
    pub const PACKET_ID: i32 = 0x3E;

    pub fn new(entity_id: Option<i32>) -> Self {
        Self { entity_id }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id.map(|id| id + 1).unwrap_or(0));
    }
}

impl MinecraftPacket for ServerboundSpectatorActionPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let raw = read_varint(buf)?;
        let entity_id = if raw == 0 { None } else { Some(raw - 1) };
        Ok(Self { entity_id })
    }
}

#[cfg(test)]
mod interact_attack_spectate_tests {
    use super::*;

    #[test]
    fn interact_round_trips_zero_location() {
        let packet = ServerboundInteractPacket::interact(42, Hand::MainHand, false);
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        let mut frozen: Bytes = buf.freeze();
        let decoded = ServerboundInteractPacket::deserialize(&mut frozen).expect("should decode");
        assert_eq!(decoded.entity_id, 42);
        assert_eq!(decoded.hand, Hand::MainHand);
        assert_eq!(decoded.location, (0.0, 0.0, 0.0));
        assert!(!decoded.sneaking);
    }

    #[test]
    fn interact_at_round_trips_nonzero_location() {
        // LpVec3 is a lossy, quantized encoding (see `read_lp_vec3`/`write_lp_vec3` in
        // `packets::clientbound`) - round-tripped values are only approximately equal, matching
        // the tolerance `lp_vec3_tests::small_velocity_round_trips_within_quantization_error`
        // already establishes for the same codec.
        let packet = ServerboundInteractPacket::interact_at(7, 1.5, 2.5, 3.5, Hand::OffHand, true);
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        let mut frozen: Bytes = buf.freeze();
        let decoded = ServerboundInteractPacket::deserialize(&mut frozen).expect("should decode");
        assert_eq!(decoded.entity_id, 7);
        assert_eq!(decoded.hand, Hand::OffHand);
        assert!((decoded.location.0 - 1.5).abs() < 0.001, "x={}", decoded.location.0);
        assert!((decoded.location.1 - 2.5).abs() < 0.001, "y={}", decoded.location.1);
        assert!((decoded.location.2 - 3.5).abs() < 0.001, "z={}", decoded.location.2);
        assert!(decoded.sneaking);
    }

    #[test]
    fn attack_packet_round_trips() {
        let packet = ServerboundAttackPacket::new(99);
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        let mut frozen: Bytes = buf.freeze();
        let decoded = ServerboundAttackPacket::deserialize(&mut frozen).expect("should decode");
        assert_eq!(decoded.entity_id, 99);
    }

    #[test]
    fn spectator_action_packet_round_trips_with_entity() {
        let packet = ServerboundSpectatorActionPacket::new(Some(123));
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        let mut frozen: Bytes = buf.freeze();
        let decoded =
            ServerboundSpectatorActionPacket::deserialize(&mut frozen).expect("should decode");
        assert_eq!(decoded.entity_id, Some(123));
    }

    #[test]
    fn spectator_action_packet_round_trips_none() {
        let packet = ServerboundSpectatorActionPacket::new(None);
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        let mut frozen: Bytes = buf.freeze();
        let decoded =
            ServerboundSpectatorActionPacket::deserialize(&mut frozen).expect("should decode");
        assert_eq!(decoded.entity_id, None);
    }

    #[test]
    fn spectator_action_packet_wire_uses_optional_var_int_offset() {
        // entity_id=0 must be distinguishable from "no entity" on the wire: it encodes as
        // VarInt(1), not VarInt(0) (which is reserved for `None`).
        let packet = ServerboundSpectatorActionPacket::new(Some(0));
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        let mut frozen: Bytes = buf.freeze();
        let raw = read_varint(&mut frozen).expect("should decode varint");
        assert_eq!(raw, 1);
    }

    #[test]
    fn spectator_action_packet_uses_26_2_id() {
        assert_eq!(ServerboundSpectatorActionPacket::PACKET_ID, 0x3E);
    }
}

impl MinecraftPacket for ServerboundKeepAlivePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Self::decode(buf)
    }
}

impl MinecraftPacket for ServerboundMovePlayerPosPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            x: buf.get_f64(),
            y: buf.get_f64(),
            z: buf.get_f64(),
            flags: buf.get_u8(),
        })
    }
}

impl MinecraftPacket for ServerboundMovePlayerPosRotPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            x: buf.get_f64(),
            y: buf.get_f64(),
            z: buf.get_f64(),
            yaw: buf.get_f32(),
            pitch: buf.get_f32(),
            flags: buf.get_u8(),
        })
    }
}

impl MinecraftPacket for ServerboundMovePlayerRotPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            yaw: buf.get_f32(),
            pitch: buf.get_f32(),
            flags: buf.get_u8(),
        })
    }
}

/// Move player status only packet - just on_ground status
#[derive(Debug, Clone, Copy)]
pub struct ServerboundMovePlayerStatusOnlyPacket {
    pub flags: u8,
}

impl ServerboundMovePlayerStatusOnlyPacket {
    pub const PACKET_ID: i32 = 0x21;

    pub fn new(on_ground: bool, horizontal_collision: bool) -> Self {
        let mut flags = 0u8;
        if on_ground {
            flags |= 0x01;
        }
        if horizontal_collision {
            flags |= 0x02;
        }
        Self { flags }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        buf.put_u8(self.flags);
    }
}

impl MinecraftPacket for ServerboundMovePlayerStatusOnlyPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            flags: buf.get_u8(),
        })
    }
}

impl MinecraftPacket for ServerboundMoveVehiclePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            x: buf.get_f64(),
            y: buf.get_f64(),
            z: buf.get_f64(),
            yaw: buf.get_f32(),
            pitch: buf.get_f32(),
            on_ground: buf.get_u8() != 0,
        })
    }
}

impl MinecraftPacket for ServerboundPaddleBoatPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            right_paddle_turning: buf.get_u8() != 0,
            left_paddle_turning: buf.get_u8() != 0,
        })
    }
}

impl MinecraftPacket for ServerboundPickItemFromBlockPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let position = buf.get_i64();
        let x = ((position >> 38) as i32) & 0x3FFFFFF;
        let y = (position & 0xFFF) as i32;
        let z = ((position >> 12) as i32) & 0x3FFFFFF;
        // Sign extend
        let x = if x >= 0x2000000 { x - 0x4000000 } else { x };
        let y = if y >= 0x800 { y - 0x1000 } else { y };
        let z = if z >= 0x2000000 { z - 0x4000000 } else { z };
        let include_data = buf.get_u8() != 0;
        Ok(Self {
            x,
            y,
            z,
            include_data,
        })
    }
}

impl MinecraftPacket for ServerboundPickItemFromEntityPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            entity_id: read_varint(buf)?,
            include_data: buf.get_u8() != 0,
        })
    }
}

impl MinecraftPacket for ServerboundPlayerAbilitiesPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let flags = buf.get_u8();
        Ok(Self {
            flying: (flags & 0x02) != 0,
        })
    }
}

impl MinecraftPacket for ServerboundPlayerActionPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let status_id = read_varint(buf)?;
        let status = match status_id {
            0 => PlayerActionStatus::StartedDigging,
            1 => PlayerActionStatus::CancelledDigging,
            2 => PlayerActionStatus::FinishedDigging,
            3 => PlayerActionStatus::DropItemStack,
            4 => PlayerActionStatus::DropItem,
            5 => PlayerActionStatus::ReleaseUseItem,
            6 => PlayerActionStatus::SwapItemInHand,
            _ => PlayerActionStatus::StartedDigging,
        };
        let position = buf.get_i64();
        let x = ((position >> 38) as i32) & 0x3FFFFFF;
        let y = (position & 0xFFF) as i32;
        let z = ((position >> 12) as i32) & 0x3FFFFFF;
        let x = if x >= 0x2000000 { x - 0x4000000 } else { x };
        let y = if y >= 0x800 { y - 0x1000 } else { y };
        let z = if z >= 0x2000000 { z - 0x4000000 } else { z };
        let face_id = buf.get_u8();
        let face = match face_id {
            0 => Direction::Down,
            1 => Direction::Up,
            2 => Direction::North,
            3 => Direction::South,
            4 => Direction::West,
            5 => Direction::East,
            _ => Direction::Down,
        };
        let sequence = read_varint(buf)?;
        Ok(Self {
            status,
            x,
            y,
            z,
            face,
            sequence,
        })
    }
}

impl MinecraftPacket for ServerboundPlayerCommandPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let entity_id = read_varint(buf)?;
        let action_id = read_varint(buf)?;
        let action = match action_id {
            0 => PlayerState::StartSneaking,
            1 => PlayerState::StopSneaking,
            2 => PlayerState::LeaveBed,
            3 => PlayerState::StartSprinting,
            4 => PlayerState::StopSprinting,
            5 => PlayerState::StartHorseJump,
            6 => PlayerState::StopHorseJump,
            7 => PlayerState::OpenVehicleInventory,
            8 => PlayerState::StartFlyingWithElytra,
            _ => PlayerState::StartSneaking,
        };
        let data = read_varint(buf)?;
        Ok(Self {
            entity_id,
            action,
            data,
        })
    }
}

impl MinecraftPacket for ServerboundPlayerInputPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Self::decode(buf)
    }
}

impl MinecraftPacket for ServerboundPlayerLoadedPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(_: &mut Bytes) -> Result<Self> {
        // No payload - marker packet per protocol spec
        Ok(Self)
    }
}

impl MinecraftPacket for ServerboundPongPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Self::decode(buf)
    }
}

impl MinecraftPacket for ServerboundRecipeBookChangeSettingsPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let book_type_id = read_varint(buf)?;
        let book_type = match book_type_id {
            0 => CraftingBookStateType::Crafting,
            1 => CraftingBookStateType::Furnace,
            2 => CraftingBookStateType::BlastFurnace,
            3 => CraftingBookStateType::Smoker,
            _ => CraftingBookStateType::Crafting,
        };
        let book_open = buf.get_u8() != 0;
        let filter_active = buf.get_u8() != 0;
        Ok(Self {
            book_type,
            book_open,
            filter_active,
        })
    }
}

impl MinecraftPacket for ServerboundRenameItemPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            name: read_string(buf)?,
        })
    }
}

impl MinecraftPacket for ServerboundResourcePackResponsePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let hi = buf.get_u64();
        let lo = buf.get_u64();
        let pack_id = uuid::Uuid::from_u128(((hi as u128) << 64) | (lo as u128));
        let status_id = read_varint(buf)?;
        let status = match status_id {
            0 => ResourcePackResponseStatus::SuccessfullyDownloaded,
            1 => ResourcePackResponseStatus::Declined,
            2 => ResourcePackResponseStatus::FailedDownload,
            3 => ResourcePackResponseStatus::Accepted,
            4 => ResourcePackResponseStatus::Downloaded,
            5 => ResourcePackResponseStatus::InvalidUrl,
            6 => ResourcePackResponseStatus::FailedReload,
            7 => ResourcePackResponseStatus::Discarded,
            _ => ResourcePackResponseStatus::Declined,
        };
        Ok(Self { pack_id, status })
    }
}

impl MinecraftPacket for ServerboundSelectTradePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            slot: read_varint(buf)?,
        })
    }
}

impl MinecraftPacket for ServerboundSetBeaconPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let has_primary = buf.get_u8() != 0;
        let primary_effect = if has_primary {
            Some(read_varint(buf)?)
        } else {
            None
        };
        let has_secondary = buf.get_u8() != 0;
        let secondary_effect = if has_secondary {
            Some(read_varint(buf)?)
        } else {
            None
        };
        Ok(Self {
            primary_effect,
            secondary_effect,
        })
    }
}

impl MinecraftPacket for ServerboundSetCarriedItemPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            slot: buf.get_i16(),
        })
    }
}

impl MinecraftPacket for ServerboundSetCommandBlockPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let position = buf.get_i64();
        let x = ((position >> 38) as i32) & 0x3FFFFFF;
        let y = (position & 0xFFF) as i32;
        let z = ((position >> 12) as i32) & 0x3FFFFFF;
        let x = if x >= 0x2000000 { x - 0x4000000 } else { x };
        let y = if y >= 0x800 { y - 0x1000 } else { y };
        let z = if z >= 0x2000000 { z - 0x4000000 } else { z };
        let command = read_string(buf)?;
        let mode_id = read_varint(buf)?;
        let mode = match mode_id {
            0 => CommandBlockMode::Sequence,
            1 => CommandBlockMode::Auto,
            2 => CommandBlockMode::Redstone,
            _ => CommandBlockMode::Redstone,
        };
        let flags = buf.get_u8();
        let track_output = (flags & 0x01) != 0;
        let conditional = (flags & 0x02) != 0;
        let automatic = (flags & 0x04) != 0;
        Ok(Self {
            x,
            y,
            z,
            command,
            mode,
            track_output,
            conditional,
            automatic,
        })
    }
}

impl MinecraftPacket for ServerboundSetCommandMinecartPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            entity_id: read_varint(buf)?,
            command: read_string(buf)?,
            track_output: buf.get_u8() != 0,
        })
    }
}

impl MinecraftPacket for ServerboundSetCreativeModeSlotPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let slot = buf.get_i16();
        let clicked_item = crate::packets::clientbound::read_optional_item_stack(buf)?;
        Ok(Self { slot, clicked_item })
    }
}

impl MinecraftPacket for ServerboundSetJigsawBlockPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let position = buf.get_i64();
        let x = ((position >> 38) as i32) & 0x3FFFFFF;
        let y = (position & 0xFFF) as i32;
        let z = ((position >> 12) as i32) & 0x3FFFFFF;
        let x = if x >= 0x2000000 { x - 0x4000000 } else { x };
        let y = if y >= 0x800 { y - 0x1000 } else { y };
        let z = if z >= 0x2000000 { z - 0x4000000 } else { z };
        Ok(Self {
            x,
            y,
            z,
            name: read_string(buf)?,
            target: read_string(buf)?,
            pool: read_string(buf)?,
            final_state: read_string(buf)?,
            joint_type: read_string(buf)?,
            selection_priority: read_varint(buf)?,
            placement_priority: read_varint(buf)?,
        })
    }
}

impl MinecraftPacket for ServerboundSignUpdatePacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let position = buf.get_i64();
        let x = ((position >> 38) as i32) & 0x3FFFFFF;
        let y = (position & 0xFFF) as i32;
        let z = ((position >> 12) as i32) & 0x3FFFFFF;
        let x = if x >= 0x2000000 { x - 0x4000000 } else { x };
        let y = if y >= 0x800 { y - 0x1000 } else { y };
        let z = if z >= 0x2000000 { z - 0x4000000 } else { z };
        let is_front_text = buf.get_u8() != 0;
        let lines = [
            read_string(buf)?,
            read_string(buf)?,
            read_string(buf)?,
            read_string(buf)?,
        ];
        Ok(Self {
            x,
            y,
            z,
            is_front_text,
            lines,
        })
    }
}

impl MinecraftPacket for ServerboundSwingPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let hand_id = read_varint(buf)?;
        let hand = if hand_id == 0 {
            Hand::MainHand
        } else {
            Hand::OffHand
        };
        Ok(Self { hand })
    }
}

impl MinecraftPacket for ServerboundUseItemOnPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let hand_id = read_varint(buf)?;
        let hand = if hand_id == 0 {
            Hand::MainHand
        } else {
            Hand::OffHand
        };
        let position = buf.get_i64();
        let x = ((position >> 38) as i32) & 0x3FFFFFF;
        let y = (position & 0xFFF) as i32;
        let z = ((position >> 12) as i32) & 0x3FFFFFF;
        let x = if x >= 0x2000000 { x - 0x4000000 } else { x };
        let y = if y >= 0x800 { y - 0x1000 } else { y };
        let z = if z >= 0x2000000 { z - 0x4000000 } else { z };
        let face_id = read_varint(buf)?;
        let face = match face_id {
            0 => Direction::Down,
            1 => Direction::Up,
            2 => Direction::North,
            3 => Direction::South,
            4 => Direction::West,
            5 => Direction::East,
            _ => Direction::Down,
        };
        let cursor_x = buf.get_f32();
        let cursor_y = buf.get_f32();
        let cursor_z = buf.get_f32();
        let inside_block = buf.get_u8() != 0;
        let world_border_hit = buf.get_u8() != 0;
        let sequence = read_varint(buf)?;
        Ok(Self {
            hand,
            x,
            y,
            z,
            face,
            cursor_x,
            cursor_y,
            cursor_z,
            inside_block,
            world_border_hit,
            sequence,
        })
    }
}

impl MinecraftPacket for ServerboundUseItemPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let hand_id = read_varint(buf)?;
        let hand = if hand_id == 0 {
            Hand::MainHand
        } else {
            Hand::OffHand
        };
        let sequence = read_varint(buf)?;
        let yaw = buf.get_f32();
        let pitch = buf.get_f32();
        Ok(Self {
            hand,
            sequence,
            yaw,
            pitch,
        })
    }
}

impl MinecraftPacket for ServerboundCustomClickActionPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Self::decode(buf)
    }
}

impl MinecraftPacket for ServerboundSelectKnownPacksPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let count = read_varint(buf)? as usize;
        let mut known_packs = Vec::with_capacity(count);
        for _ in 0..count {
            known_packs.push(KnownPackEntry {
                namespace: read_string(buf)?,
                id: read_string(buf)?,
                version: read_string(buf)?,
            });
        }
        Ok(Self { known_packs })
    }
}

impl MinecraftPacket for ServerboundAcceptCodeOfConductPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        Self::decode(buf)
    }
}

/// Finish configuration packet - sent to acknowledge end of config phase
#[derive(Debug, Clone, Copy, Default)]
pub struct ServerboundFinishConfigurationPacket;

impl ServerboundFinishConfigurationPacket {
    pub const PACKET_ID: i32 = 0x03;

    pub fn new() -> Self {
        Self
    }

    pub fn encode(&self, _: &mut BytesMut) {
        // No payload - marker packet per protocol spec
    }
}

impl MinecraftPacket for ServerboundFinishConfigurationPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        self.encode(buf);
    }
    fn deserialize(_: &mut Bytes) -> Result<Self> {
        // No payload - marker packet per protocol spec
        Ok(Self)
    }
}

#[cfg(test)]
mod gamerule_packet_tests {
    use super::*;

    #[test]
    fn client_command_round_trips_request_gamerule_values() {
        let packet = ServerboundClientCommandPacket::new(ClientCommand::RequestGameRuleValues);
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        let mut frozen: Bytes = buf.freeze();
        let decoded =
            ServerboundClientCommandPacket::deserialize(&mut frozen).expect("should decode");
        assert_eq!(decoded.action, ClientCommand::RequestGameRuleValues);
    }

    #[test]
    fn client_command_all_variants_round_trip() {
        for action in [
            ClientCommand::PerformRespawn,
            ClientCommand::RequestStats,
            ClientCommand::RequestGameRuleValues,
        ] {
            let packet = ServerboundClientCommandPacket::new(action);
            let mut buf = BytesMut::new();
            packet.serialize(&mut buf);
            let mut frozen: Bytes = buf.freeze();
            let decoded =
                ServerboundClientCommandPacket::deserialize(&mut frozen).expect("should decode");
            assert_eq!(decoded.action, action);
        }
    }

    #[test]
    fn set_game_rule_packet_id_matches_protocol_775_registration() {
        assert_eq!(ServerboundSetGameRulePacket::PACKET_ID, 0x39);
    }

    #[test]
    fn chat_command_776_contains_only_the_command_string() {
        let packet = ServerboundChatCommandPacket::new("geyseritee2e marker-v1".to_string());
        assert_eq!(ServerboundChatCommandPacket::PACKET_ID, 0x07);
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf);
        assert_eq!(buf.len(), 23); // one-byte string length plus 22 ASCII bytes

        let mut frozen = buf.freeze();
        let decoded = ServerboundChatCommandPacket::deserialize(&mut frozen).expect("should decode");
        assert_eq!(decoded.command, "geyseritee2e marker-v1");
        assert!(!frozen.has_remaining());
    }

    #[test]
    fn signed_chat_command_776_matches_geyser_fixture_including_checksum() {
        let packet = ServerboundChatCommandSignedPacket {
            command: "marker".to_string(),
            timestamp: 0x0102_0304_0506_0708,
            salt: 0x1112_1314_1516_1718,
            offset: 0,
            acknowledged: [0, 0, 0],
            checksum: 0xa5,
        };
        assert_eq!(ServerboundChatCommandSignedPacket::PACKET_ID, 0x08);
        let mut encoded = BytesMut::new();
        packet.serialize(&mut encoded);
        assert_eq!(
            encoded.as_ref(),
            [
                0x06, b'm', b'a', b'r', b'k', b'e', b'r',
                0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08,
                0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18,
                0x00, 0x00, 0x00, 0x00, 0x00, 0xa5,
            ]
        );
        let mut frozen = encoded.freeze();
        let decoded = ServerboundChatCommandSignedPacket::deserialize(&mut frozen).unwrap();
        assert_eq!(decoded.checksum, 0xa5);
        assert!(!frozen.has_remaining());
    }
}
