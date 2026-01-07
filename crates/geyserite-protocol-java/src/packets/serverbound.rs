//! Serverbound packets (Client → Server)
//!
//! These packets are sent from the Geyser proxy to the Java server,
//! translated from Bedrock client packets.

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::error::Result;
use crate::packet::{write_string, write_varint, write_varlong};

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
    pub const PACKET_ID: i32 = 0x18; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x26; // 1.21.4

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
}

impl ServerboundChatPacket {
    pub const PACKET_ID: i32 = 0x06; // 1.21.4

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
    }
}

/// Chat command packet - player sends a command
///
/// Reference: https://wiki.vg/Protocol#Chat_Command
#[derive(Debug, Clone)]
pub struct ServerboundChatCommandPacket {
    /// Command without leading slash
    pub command: String,
    /// Timestamp when command was sent
    pub timestamp: i64,
    /// Salt for signature
    pub salt: i64,
    /// Argument signatures (empty for unsigned)
    pub argument_signatures: Vec<(String, Vec<u8>)>,
    /// Message count for acknowledgement
    pub message_count: i32,
    /// Acknowledged messages bitset
    pub acknowledged: Vec<u8>,
}

impl ServerboundChatCommandPacket {
    pub const PACKET_ID: i32 = 0x04; // 1.21.4

    pub fn new(command: String) -> Self {
        Self {
            command,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64,
            salt: 0,
            argument_signatures: vec![],
            message_count: 0,
            acknowledged: vec![0; 3],
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_string(buf, &self.command);
        buf.put_i64(self.timestamp);
        buf.put_i64(self.salt);
        write_varint(buf, self.argument_signatures.len() as i32);
        for (name, sig) in &self.argument_signatures {
            write_string(buf, name);
            buf.put_slice(sig);
        }
        write_varint(buf, self.message_count);
        buf.put_slice(&self.acknowledged);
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
}

impl ServerboundClientCommandPacket {
    pub const PACKET_ID: i32 = 0x09; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x39; // 1.21.4 (after SignUpdate 0x38)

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
    pub const PACKET_ID: i32 = 0x0A; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x1C; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x1B; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x1D; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x08; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x11; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x29; // 1.21.4

    pub fn new() -> Self {
        Self
    }

    pub fn encode(&self, _buf: &mut BytesMut) {
        // Empty packet - no data to encode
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
    pub const PACKET_ID: i32 = 0x25; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x23; // 1.21.4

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

/// Interact action types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum InteractAction {
    /// Interact (right-click)
    Interact = 0,
    /// Attack (left-click)
    Attack = 1,
    /// Interact at specific location
    InteractAt = 2,
}

/// Interact packet - interact with or attack an entity
///
/// Reference: https://wiki.vg/Protocol#Interact
#[derive(Debug, Clone)]
pub struct ServerboundInteractPacket {
    /// Entity ID being interacted with
    pub entity_id: i32,
    /// The action type
    pub action: InteractAction,
    /// Target position (only for InteractAt)
    pub target_x: Option<f32>,
    pub target_y: Option<f32>,
    pub target_z: Option<f32>,
    /// Hand used (only for Interact and InteractAt)
    pub hand: Option<Hand>,
    /// Whether player is sneaking
    pub sneaking: bool,
}

impl ServerboundInteractPacket {
    pub const PACKET_ID: i32 = 0x16; // 1.21.4

    /// Create an interact (right-click) packet
    pub fn interact(entity_id: i32, hand: Hand, sneaking: bool) -> Self {
        Self {
            entity_id,
            action: InteractAction::Interact,
            target_x: None,
            target_y: None,
            target_z: None,
            hand: Some(hand),
            sneaking,
        }
    }

    /// Create an attack packet
    pub fn attack(entity_id: i32, sneaking: bool) -> Self {
        Self {
            entity_id,
            action: InteractAction::Attack,
            target_x: None,
            target_y: None,
            target_z: None,
            hand: None,
            sneaking,
        }
    }

    /// Create an interact-at packet
    pub fn interact_at(entity_id: i32, x: f32, y: f32, z: f32, hand: Hand, sneaking: bool) -> Self {
        Self {
            entity_id,
            action: InteractAction::InteractAt,
            target_x: Some(x),
            target_y: Some(y),
            target_z: Some(z),
            hand: Some(hand),
            sneaking,
        }
    }

    pub fn encode(&self, buf: &mut BytesMut) {
        write_varint(buf, self.entity_id);
        write_varint(buf, self.action as i32);

        match self.action {
            InteractAction::Interact => {
                write_varint(buf, self.hand.unwrap_or(Hand::MainHand) as i32);
            }
            InteractAction::Attack => {
                // No additional data for attack
            }
            InteractAction::InteractAt => {
                buf.put_f32(self.target_x.unwrap_or(0.0));
                buf.put_f32(self.target_y.unwrap_or(0.0));
                buf.put_f32(self.target_z.unwrap_or(0.0));
                write_varint(buf, self.hand.unwrap_or(Hand::MainHand) as i32);
            }
        }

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
    pub const PACKET_ID: i32 = 0x24; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x38; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x39; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x22; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x23; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x34; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x0F; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x10; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x14; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x0D; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x01; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x32; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x33; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x38; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x35; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x36; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x2D; // 1.21.4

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
    pub const PACKET_ID: i32 = 0x0C; // 1.21.4

    pub fn new() -> Self {
        Self
    }

    pub fn encode(&self, _buf: &mut BytesMut) {
        // Empty packet - no data to encode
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
    /// In 1.21.4, items are sent as "hashed stacks" but we simplify here
    pub changed_slots: Vec<(i16, Option<HashedStack>)>,
    /// Carried item (cursor) state after action
    pub carried_item: Option<HashedStack>,
}

/// Simplified hashed stack representation
/// In full implementation, this would include item hash for validation
#[derive(Debug, Clone)]
pub struct HashedStack {
    /// Item ID
    pub item_id: i32,
    /// Item count
    pub count: i32,
    /// Hash for validation (can be 0 for simple cases)
    pub hash: i32,
}

impl HashedStack {
    pub fn new(item_id: i32, count: i32) -> Self {
        Self {
            item_id,
            count,
            hash: 0,
        }
    }

    pub fn empty() -> Option<Self> {
        None
    }
}

impl ServerboundContainerClickPacket {
    pub const PACKET_ID: i32 = 0x0E; // 1.21.4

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
                    write_varint(buf, stack.item_id);
                    buf.put_i32(stack.count);
                    buf.put_i32(stack.hash);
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
                write_varint(buf, stack.item_id);
                buf.put_i32(stack.count);
                buf.put_i32(stack.hash);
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
    pub const PACKET_ID: i32 = 0x12; // 1.21.4 (play phase)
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
    pub const PACKET_ID: i32 = 0x02; // 1.21.4 (third serverbound packet in game state)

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

/// A known data pack entry
#[derive(Debug, Clone)]
pub struct KnownPackEntry {
    /// Namespace (usually "minecraft")
    pub namespace: String,
    /// Pack ID (e.g., "core", "trade_rebalance")
    pub id: String,
    /// Version string
    pub version: String,
}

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
