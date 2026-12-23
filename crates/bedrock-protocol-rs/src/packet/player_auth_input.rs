//! PlayerAuthInputPacket - client input for server-authoritative movement
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerAuthInputPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerAuthInputPacket.java
//!
//! Serializers: v388, v419, v428, v527, v575, v649, v662, v712, v748, v766, v944, v2168, v2193
//!
//! Packet ID: 144
//!
//! ## Version History
//! - v388: Base version with rotation, position, motion, input flags, modes
//! - v419: Added tick and delta
//! - v428: Added itemUseTransaction, itemStackRequest, playerActions (conditional)
//! - v527: Added inputInteractionModel
//! - v575: Added analogMoveVector
//! - v649: Added predictedVehicle (conditional on IN_CLIENT_PREDICTED_IN_VEHICLE)
//! - v662: Added vehicleRotation before predictedVehicle
//! - v712: Changed itemUseTransaction format (added triggerType, clientInteractPrediction)
//! - v748: Major restructure - added interactRotation, cameraOrientation, removed vrGazeDirection
//! - v766: Added rawMoveVector, changed flag encoding to large var int
//! - v2168: Input flags are a list of ordinals instead of a bit set, and every optional part is
//!   announced by its own pair of booleans instead of by an input flag
//! - v2193: A single boolean per optional part, the flag list is always present, and the item use
//!   transaction names the hand

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;
use std::collections::HashSet;

use crate::packet::inventory_content::ItemData;
use crate::packet::inventory_transaction::InventoryActionData;
use crate::packet::item_stack_request::ItemStackRequest;
use crate::packet::player_action::PlayerActionType;
use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Input data flags - each flag is a bit in the input data bitfield
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u64)]
pub enum PlayerAuthInputData {
    Ascend = 0,
    Descend = 1,
    NorthJump = 2, // @deprecated since v685
    JumpDown = 3,
    SprintDown = 4,
    ChangeHeight = 5,
    Jumping = 6,
    AutoJumpingInWater = 7,
    Sneaking = 8,
    SneakDown = 9,
    Up = 10,
    Down = 11,
    Left = 12,
    Right = 13,
    UpLeft = 14,
    UpRight = 15,
    WantUp = 16,
    WantDown = 17,
    WantDownSlow = 18,
    WantUpSlow = 19,
    Sprinting = 20,
    AscendBlock = 21,
    DescendBlock = 22,
    SneakToggleDown = 23,
    PersistSneak = 24,
    StartSprinting = 25,
    StopSprinting = 26,
    StartSneaking = 27,
    StopSneaking = 28,
    StartSwimming = 29,
    StopSwimming = 30,
    StartJumping = 31,
    StartGliding = 32,
    StopGliding = 33,
    PerformItemInteraction = 34,
    PerformBlockActions = 35,
    PerformItemStackRequest = 36,
    HandleTeleport = 37,        // @since v567
    Emoting = 38,               // @since v575
    MissedSwing = 39,           // @since v594
    StartCrawling = 40,         // @since v594
    StopCrawling = 41,          // @since v594
    StartFlying = 42,           // @since v618
    StopFlying = 43,            // @since v618
    ReceivedServerData = 44,    // @since v622
    InClientPredictedInVehicle = 45, // @since v649
    PaddleLeft = 46,            // @since v662
    PaddleRight = 47,           // @since v662
    BlockBreakingDelayEnabled = 48, // @since v685
    HorizontalCollision = 49,   // @since v729
    VerticalCollision = 50,     // @since v729
    DownLeft = 51,              // @since v729
    DownRight = 52,             // @since v729
    StartUsingItem = 53,        // @since v748
    CameraRelativeMovementEnabled = 54, // @since v748
    RotControlledByMoveDirection = 55, // @since v748
    StartSpinAttack = 56,       // @since v748
    StopSpinAttack = 57,        // @since v748
    HotbarOnlyTouch = 58,       // @since v766
    JumpReleasedRaw = 59,       // @since v766
    JumpPressedRaw = 60,        // @since v766
    JumpCurrentRaw = 61,        // @since v766
    SneakReleasedRaw = 62,      // @since v766
    SneakPressedRaw = 63,       // @since v766
    SneakCurrentRaw = 64,       // @since v766
}

impl PlayerAuthInputData {
    /// Get the bit index for this flag
    pub fn bit_index(&self) -> u64 {
        *self as u64
    }

    /// Get all variants (for iteration during deserialization)
    pub fn all_variants() -> &'static [PlayerAuthInputData] {
        use PlayerAuthInputData::*;
        &[
            Ascend, Descend, NorthJump, JumpDown, SprintDown, ChangeHeight,
            Jumping, AutoJumpingInWater, Sneaking, SneakDown, Up, Down,
            Left, Right, UpLeft, UpRight, WantUp, WantDown, WantDownSlow,
            WantUpSlow, Sprinting, AscendBlock, DescendBlock, SneakToggleDown,
            PersistSneak, StartSprinting, StopSprinting, StartSneaking,
            StopSneaking, StartSwimming, StopSwimming, StartJumping,
            StartGliding, StopGliding, PerformItemInteraction, PerformBlockActions,
            PerformItemStackRequest, HandleTeleport, Emoting, MissedSwing,
            StartCrawling, StopCrawling, StartFlying, StopFlying,
            ReceivedServerData, InClientPredictedInVehicle, PaddleLeft,
            PaddleRight, BlockBreakingDelayEnabled, HorizontalCollision,
            VerticalCollision, DownLeft, DownRight, StartUsingItem,
            CameraRelativeMovementEnabled, RotControlledByMoveDirection,
            StartSpinAttack, StopSpinAttack, HotbarOnlyTouch, JumpReleasedRaw,
            JumpPressedRaw, JumpCurrentRaw, SneakReleasedRaw, SneakPressedRaw,
            SneakCurrentRaw,
        ]
    }
}

/// Input mode enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum InputMode {
    #[default]
    Undefined = 0,
    Mouse = 1,
    Touch = 2,
    Gamepad = 3,
    MotionController = 4, // @deprecated since v859
}

impl InputMode {
    pub fn from_u32(value: u32) -> Self {
        match value {
            0 => Self::Undefined,
            1 => Self::Mouse,
            2 => Self::Touch,
            3 => Self::Gamepad,
            4 => Self::MotionController,
            _ => Self::Undefined,
        }
    }
}

/// Client play mode enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum ClientPlayMode {
    #[default]
    Normal = 0,
    Teaser = 1,
    Screen = 2,
    Viewer = 3,    // @deprecated since v859
    Reality = 4,   // @deprecated since v859
    Placement = 5, // @deprecated since v859
    LivingRoom = 6, // @deprecated since v859
    ExitLevel = 7,
    ExitLevelLivingRoom = 8, // @deprecated since v859
}

impl ClientPlayMode {
    pub fn from_u32(value: u32) -> Self {
        match value {
            0 => Self::Normal,
            1 => Self::Teaser,
            2 => Self::Screen,
            3 => Self::Viewer,
            4 => Self::Reality,
            5 => Self::Placement,
            6 => Self::LivingRoom,
            7 => Self::ExitLevel,
            8 => Self::ExitLevelLivingRoom,
            _ => Self::Normal,
        }
    }
}

/// Input interaction model enum (v527+)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum InputInteractionModel {
    #[default]
    Touch = 0,
    Crosshair = 1,
    Classic = 2,
}

impl InputInteractionModel {
    pub fn from_u32(value: u32) -> Self {
        match value {
            0 => Self::Touch,
            1 => Self::Crosshair,
            2 => Self::Classic,
            _ => Self::Touch,
        }
    }
}

/// Player block action data (v428+)
#[derive(Debug, Clone, Default)]
pub struct PlayerBlockActionData {
    /// The action type
    pub action: PlayerActionType,
    /// Block position (for break actions)
    pub block_position: (i32, i32, i32),
    /// Block face (for break actions)
    pub face: i32,
}

impl PlayerBlockActionData {
    /// Check if this action type requires position/face data
    fn requires_position(action: &PlayerActionType) -> bool {
        matches!(
            action,
            PlayerActionType::StartBreak
                | PlayerActionType::AbortBreak
                | PlayerActionType::ContinueBreak
                | PlayerActionType::BlockPredictDestroy
                | PlayerActionType::BlockContinueDestroy
        )
    }

    /// Serialize the action
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.write_var_int(self.action as i32);
        if Self::requires_position(&self.action) {
            buf.write_var_int(self.block_position.0);
            buf.write_var_int(self.block_position.1);
            buf.write_var_int(self.block_position.2);
            buf.write_var_int(self.face);
        }
    }

    /// Deserialize the action
    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let action_id = buf.read_var_int()?;
        let action = PlayerActionType::try_from(action_id).unwrap_or(PlayerActionType::StartBreak);

        let (block_position, face) = if Self::requires_position(&action) {
            let x = buf.read_var_int()?;
            let y = buf.read_var_int()?;
            let z = buf.read_var_int()?;
            let face = buf.read_var_int()?;
            ((x, y, z), face)
        } else {
            ((0, 0, 0), 0)
        };

        Ok(Self {
            action,
            block_position,
            face,
        })
    }
}

/// Legacy set item slot data for item use transactions
#[derive(Debug, Clone, Default)]
pub struct LegacySetItemSlotData {
    pub container_id: i8,
    pub slots: Vec<u8>,
}

/// Largest slot count of one legacy container (`packetHelper.readByteArray(buf, 89)`).
const MAX_LEGACY_SLOTS: usize = 89;

/// Most block actions of one packet (`PlayerAuthInputSerializer_v2168#deserialize`).
const MAX_BLOCK_ACTIONS: usize = 100;

/// `EncodingSettings.SERVER.maxInventoryActionsOrRequests()`.
const MAX_INVENTORY_ACTIONS: usize = 100;

fn read_u8(buf: &mut Bytes) -> Result<u8, ProtocolError> {
    if !buf.has_remaining() {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_u8())
}

fn read_vec2(buf: &mut Bytes) -> Result<(f32, f32), ProtocolError> {
    Ok((buf.read_float_le()?, buf.read_float_le()?))
}

fn read_vec3(buf: &mut Bytes) -> Result<(f32, f32, f32), ProtocolError> {
    Ok((buf.read_float_le()?, buf.read_float_le()?, buf.read_float_le()?))
}

fn read_count(buf: &mut Bytes, max: usize, what: &str) -> Result<usize, ProtocolError> {
    let count = buf.read_unsigned_var_int()? as usize;
    if count > max {
        return Err(ProtocolError::DeserializeError(format!(
            "tried to read {count} {what} but maximum is {max}"
        )));
    }
    Ok(count)
}

/// v2168 wraps every optional value in a second, always present boolean. v2193 dropped it.
fn write_presence(buf: &mut BytesMut, present: bool, version: i32) {
    if version < 2193 {
        buf.write_bool(true);
    }
    buf.write_bool(present);
}

/// Counterpart of [`write_presence`]. Like Java's `readBoolean() && readBoolean()`, the second
/// boolean is only on the wire if the first one is true.
fn read_presence(buf: &mut Bytes, version: i32) -> Result<bool, ProtocolError> {
    if version < 2193 && !buf.read_bool()? {
        return Ok(false);
    }
    buf.read_bool()
}

/// Item use transaction trigger type (v712+)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum ItemUseTriggerType {
    #[default]
    Unknown = 0,
    PlayerInput = 1,
    SimulationTick = 2,
}

impl ItemUseTriggerType {
    pub fn from_u32(value: u32) -> Self {
        match value {
            0 => Self::Unknown,
            1 => Self::PlayerInput,
            2 => Self::SimulationTick,
            _ => Self::Unknown,
        }
    }
}

/// Client interaction prediction result (v712+)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum PredictedResult {
    #[default]
    Failure = 0,
    Success = 1,
}

impl PredictedResult {
    pub fn from_u32(value: u32) -> Self {
        match value {
            0 => Self::Failure,
            1 => Self::Success,
            _ => Self::Failure,
        }
    }
}

/// Item use transaction data (v428+)
#[derive(Debug, Clone, Default)]
pub struct ItemUseTransaction {
    /// Legacy request ID
    pub legacy_request_id: i32,
    /// Legacy slots (if legacy_request_id < -1 && (legacy_request_id & 1) == 0)
    pub legacy_slots: Vec<LegacySetItemSlotData>,
    /// Inventory actions (InventoryActionData)
    pub actions: Vec<InventoryActionData>,
    /// Whether using net IDs
    pub using_net_ids: bool,
    /// Action type
    pub action_type: u32,
    /// Trigger type (v712+)
    pub trigger_type: ItemUseTriggerType,
    /// Block position
    pub block_position: (i32, i32, i32),
    /// Block face
    pub block_face: i32,
    /// Hotbar slot
    pub hotbar_slot: i32,
    /// Item in hand
    pub item_in_hand: ItemData,
    /// Player position
    pub player_position: (f32, f32, f32),
    /// Click position
    pub click_position: (f32, f32, f32),
    /// Block runtime ID
    pub block_runtime_id: u32,
    /// Client interact prediction (v712+)
    pub client_interact_prediction: PredictedResult,
    /// Client cooldown state (v944+). See `PlayerAuthInputSerializer_v944`.
    pub client_cooldown_state: u8,
    /// Hand the item is used with (v2193+): 0 = main hand, 1 = off hand
    pub hand: u8,
}

impl ItemUseTransaction {
    /// Serialize for v428-v711
    pub fn serialize_v428(&self, buf: &mut BytesMut, version: i32) {
        buf.write_var_int(self.legacy_request_id);

        if self.legacy_request_id < -1 && (self.legacy_request_id & 1) == 0 {
            buf.write_unsigned_var_int(self.legacy_slots.len() as u32);
            for slot in &self.legacy_slots {
                buf.put_i8(slot.container_id);
                buf.write_unsigned_var_int(slot.slots.len() as u32);
                buf.extend_from_slice(&slot.slots);
            }
        }

        // Actions (InventoryActionData)
        buf.write_unsigned_var_int(self.actions.len() as u32);
        for action in &self.actions {
            action.serialize(buf, version, self.using_net_ids);
        }

        buf.write_unsigned_var_int(self.action_type);
        buf.write_var_int(self.block_position.0);
        buf.write_block_y(self.block_position.1, version);
        buf.write_var_int(self.block_position.2);
        buf.write_var_int(self.block_face);
        buf.write_var_int(self.hotbar_slot);
        if version >= 431 {
            self.item_in_hand.serialize_net_item(buf);
        } else {
            self.item_in_hand.serialize_v291(buf);
        }
        buf.put_f32_le(self.player_position.0);
        buf.put_f32_le(self.player_position.1);
        buf.put_f32_le(self.player_position.2);
        buf.put_f32_le(self.click_position.0);
        buf.put_f32_le(self.click_position.1);
        buf.put_f32_le(self.click_position.2);
        buf.write_unsigned_var_int(self.block_runtime_id);
    }

    /// Serialize for v712+
    pub fn serialize_v712(&self, buf: &mut BytesMut, version: i32) {
        buf.write_var_int(self.legacy_request_id);

        if self.legacy_request_id < -1 && (self.legacy_request_id & 1) == 0 {
            buf.write_unsigned_var_int(self.legacy_slots.len() as u32);
            for slot in &self.legacy_slots {
                buf.put_i8(slot.container_id);
                buf.write_unsigned_var_int(slot.slots.len() as u32);
                buf.extend_from_slice(&slot.slots);
            }
        }

        // Actions (InventoryActionData)
        buf.write_unsigned_var_int(self.actions.len() as u32);
        for action in &self.actions {
            action.serialize(buf, version, self.using_net_ids);
        }

        buf.write_unsigned_var_int(self.action_type);
        buf.write_unsigned_var_int(self.trigger_type as u32);
        buf.write_var_int(self.block_position.0);
        buf.write_block_y(self.block_position.1, version);
        buf.write_var_int(self.block_position.2);
        buf.write_var_int(self.block_face);
        buf.write_var_int(self.hotbar_slot);
        self.item_in_hand.serialize_net_item(buf);
        buf.put_f32_le(self.player_position.0);
        buf.put_f32_le(self.player_position.1);
        buf.put_f32_le(self.player_position.2);
        buf.put_f32_le(self.click_position.0);
        buf.put_f32_le(self.click_position.1);
        buf.put_f32_le(self.click_position.2);
        buf.write_unsigned_var_int(self.block_runtime_id);
        buf.write_unsigned_var_int(self.client_interact_prediction as u32);
        if version >= 944 {
            buf.put_u8(self.client_cooldown_state);
        }
    }

    /// Deserialize for v428-v711
    pub fn deserialize_v428(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let legacy_request_id = buf.read_var_int()?;
        let using_net_ids = legacy_request_id < -1 && (legacy_request_id & 1) == 0;

        let legacy_slots = if using_net_ids {
            let count = buf.read_unsigned_var_int()? as usize;
            let mut slots = Vec::with_capacity(count);
            for _ in 0..count {
                if buf.remaining() < 1 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let container_id = buf.get_i8();
                let slot_len = buf.read_unsigned_var_int()? as usize;
                if buf.remaining() < slot_len {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let slot_data = buf.copy_to_bytes(slot_len).to_vec();
                slots.push(LegacySetItemSlotData {
                    container_id,
                    slots: slot_data,
                });
            }
            slots
        } else {
            Vec::new()
        };

        // Actions (InventoryActionData)
        let actions_count = buf.read_unsigned_var_int()? as usize;
        let mut actions = Vec::with_capacity(actions_count);
        for _ in 0..actions_count {
            actions.push(InventoryActionData::deserialize(buf, version, using_net_ids)?);
        }

        let action_type = buf.read_unsigned_var_int()?;
        let block_x = buf.read_var_int()?;
        let block_y = buf.read_block_y(version)?;
        let block_z = buf.read_var_int()?;
        let block_face = buf.read_var_int()?;
        let hotbar_slot = buf.read_var_int()?;
        let item_in_hand = if version >= 431 {
            ItemData::deserialize_net_item(buf)?
        } else {
            ItemData::deserialize_v291(buf)?
        };

        if buf.remaining() < 24 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let player_position = (buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le());
        let click_position = (buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le());

        let block_runtime_id = buf.read_unsigned_var_int()?;

        Ok(Self {
            legacy_request_id,
            legacy_slots,
            actions,
            using_net_ids,
            action_type,
            trigger_type: ItemUseTriggerType::Unknown,
            block_position: (block_x, block_y, block_z),
            block_face,
            hotbar_slot,
            item_in_hand,
            player_position,
            click_position,
            block_runtime_id,
            client_interact_prediction: PredictedResult::Failure,
            client_cooldown_state: 0,
            hand: 0,
        })
    }

    /// Deserialize for v712+
    pub fn deserialize_v712(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let legacy_request_id = buf.read_var_int()?;
        let using_net_ids = legacy_request_id < -1 && (legacy_request_id & 1) == 0;

        let legacy_slots = if using_net_ids {
            let count = buf.read_unsigned_var_int()? as usize;
            let mut slots = Vec::with_capacity(count);
            for _ in 0..count {
                if buf.remaining() < 1 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let container_id = buf.get_i8();
                let slot_len = buf.read_unsigned_var_int()? as usize;
                if buf.remaining() < slot_len {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let slot_data = buf.copy_to_bytes(slot_len).to_vec();
                slots.push(LegacySetItemSlotData {
                    container_id,
                    slots: slot_data,
                });
            }
            slots
        } else {
            Vec::new()
        };

        // Actions (InventoryActionData)
        let actions_count = buf.read_unsigned_var_int()? as usize;
        let mut actions = Vec::with_capacity(actions_count);
        for _ in 0..actions_count {
            actions.push(InventoryActionData::deserialize(buf, version, using_net_ids)?);
        }

        let action_type = buf.read_unsigned_var_int()?;
        let trigger_type = ItemUseTriggerType::from_u32(buf.read_unsigned_var_int()?);
        let block_x = buf.read_var_int()?;
        let block_y = buf.read_block_y(version)?;
        let block_z = buf.read_var_int()?;
        let block_face = buf.read_var_int()?;
        let hotbar_slot = buf.read_var_int()?;
        let item_in_hand = ItemData::deserialize_net_item(buf)?;

        if buf.remaining() < 24 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let player_position = (buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le());
        let click_position = (buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le());

        let block_runtime_id = buf.read_unsigned_var_int()?;
        let client_interact_prediction = PredictedResult::from_u32(buf.read_unsigned_var_int()?);
        let client_cooldown_state = if version >= 944 {
            if !buf.has_remaining() {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_u8()
        } else {
            0
        };

        Ok(Self {
            legacy_request_id,
            legacy_slots,
            actions,
            using_net_ids,
            action_type,
            trigger_type,
            block_position: (block_x, block_y, block_z),
            block_face,
            hotbar_slot,
            item_in_hand,
            player_position,
            click_position,
            block_runtime_id,
            client_interact_prediction,
            client_cooldown_state,
            hand: 0,
        })
    }
}

impl ItemUseTransaction {
    /// Serialize for v2168+
    ///
    /// Ported from: `PlayerAuthInputSerializer_v2168#writeItemUseTransaction` and
    /// `PlayerAuthInputSerializer_v2193#writeItemUseTransaction`
    /// Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v2193/serializer/PlayerAuthInputSerializer_v2193.java
    pub fn serialize_v2168(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_var_int(self.legacy_request_id);

        let has_legacy_slots = self.legacy_request_id < -1 && (self.legacy_request_id & 1) == 0;
        buf.write_bool(has_legacy_slots);
        if has_legacy_slots {
            buf.write_unsigned_var_int(self.legacy_slots.len() as u32);
            for slot in &self.legacy_slots {
                buf.put_i8(slot.container_id);
                buf.write_unsigned_var_int(slot.slots.len() as u32);
                buf.extend_from_slice(&slot.slots);
            }
        }

        if version < 2193 {
            buf.write_bool(true);
            buf.write_bool(true);
        }
        buf.write_unsigned_var_int(self.actions.len() as u32);
        for action in &self.actions {
            action.serialize_v1001(buf, version)?;
        }

        buf.write_var_int(self.action_type as i32);
        buf.put_u8(self.trigger_type as u8);
        buf.write_var_int(self.block_position.0);
        buf.write_var_int(self.block_position.1);
        buf.write_var_int(self.block_position.2);
        buf.put_u8(self.block_face as u8);
        buf.write_var_int(self.hotbar_slot);
        if version >= 2193 {
            buf.put_u8(self.hand);
        }
        self.item_in_hand.serialize_network_item_stack_descriptor(buf, version)?;
        buf.put_f32_le(self.player_position.0);
        buf.put_f32_le(self.player_position.1);
        buf.put_f32_le(self.player_position.2);
        buf.put_f32_le(self.click_position.0);
        buf.put_f32_le(self.click_position.1);
        buf.put_f32_le(self.click_position.2);
        buf.write_unsigned_var_int(self.block_runtime_id);
        buf.put_u8(self.client_interact_prediction as u8);
        buf.put_u8(self.client_cooldown_state);
        Ok(())
    }

    /// Deserialize for v2168+. See [`Self::serialize_v2168`].
    pub fn deserialize_v2168(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let legacy_request_id = buf.read_var_int()?;

        let mut legacy_slots = Vec::new();
        if buf.read_bool()? && legacy_request_id < -1 && (legacy_request_id & 1) == 0 {
            for _ in 0..buf.read_unsigned_var_int()? {
                let container_id = read_u8(buf)? as i8;
                let slot_len = read_count(buf, MAX_LEGACY_SLOTS, "legacy slots")?;
                if buf.remaining() < slot_len {
                    return Err(ProtocolError::BufferUnderflow);
                }
                legacy_slots.push(LegacySetItemSlotData {
                    container_id,
                    slots: buf.copy_to_bytes(slot_len).to_vec(),
                });
            }
        }

        let mut actions = Vec::new();
        if version >= 2193 || (buf.read_bool()? && buf.read_bool()?) {
            for _ in 0..read_count(buf, MAX_INVENTORY_ACTIONS, "inventory actions")? {
                actions.push(InventoryActionData::deserialize_v1001(buf, version)?);
            }
        }

        let action_type = u32::try_from(buf.read_var_int()?).map_err(|_| {
            ProtocolError::DeserializeError("negative item use action type".into())
        })?;
        let trigger_type = ItemUseTriggerType::from_u32(read_u8(buf)? as u32);
        let block_position = (buf.read_var_int()?, buf.read_var_int()?, buf.read_var_int()?);
        let block_face = read_u8(buf)? as i32;
        let hotbar_slot = buf.read_var_int()?;
        let hand = if version >= 2193 { read_u8(buf)? } else { 0 };
        let item_in_hand = ItemData::deserialize_network_item_stack_descriptor(buf, version)?;
        let player_position = read_vec3(buf)?;
        let click_position = read_vec3(buf)?;
        let block_runtime_id = buf.read_unsigned_var_int()?;
        let client_interact_prediction = PredictedResult::from_u32(read_u8(buf)? as u32);
        let client_cooldown_state = read_u8(buf)?;

        Ok(Self {
            legacy_request_id,
            legacy_slots,
            actions,
            using_net_ids: false,
            action_type,
            trigger_type,
            block_position,
            block_face,
            hotbar_slot,
            item_in_hand,
            player_position,
            click_position,
            block_runtime_id,
            client_interact_prediction,
            client_cooldown_state,
            hand,
        })
    }
}

/// Packet ID: 144
///
/// Client input packet for server-authoritative movement.
/// Contains player position, rotation, input flags, and various conditional data.
#[derive(Debug, Clone, Default)]
pub struct PlayerAuthInputPacket {
    /// Player rotation (pitch, yaw, head_yaw)
    pub rotation: (f32, f32, f32),
    /// Player position
    pub position: (f32, f32, f32),
    /// Player motion (x, y)
    pub motion: (f32, f32),
    /// Input data flags
    pub input_data: HashSet<PlayerAuthInputData>,
    /// Input mode
    pub input_mode: InputMode,
    /// Play mode
    pub play_mode: ClientPlayMode,
    /// Input interaction model (v527+)
    pub input_interaction_model: InputInteractionModel,
    /// VR gaze direction (if play_mode == Reality, deprecated v748)
    pub vr_gaze_direction: (f32, f32, f32),
    /// Game tick (v419+)
    pub tick: u64,
    /// Position delta (v419+)
    pub delta: (f32, f32, f32),
    /// Item use transaction (v428+, conditional on PerformItemInteraction flag)
    pub item_use_transaction: Option<ItemUseTransaction>,
    /// Item stack request (v428+, conditional on PerformItemStackRequest flag)
    pub item_stack_request: Option<ItemStackRequest>,
    /// Player block actions (v428+, conditional on PerformBlockActions flag)
    pub player_actions: Vec<PlayerBlockActionData>,
    /// Interact rotation (v748+)
    pub interact_rotation: (f32, f32),
    /// Analog move vector (v575+)
    pub analog_move_vector: (f32, f32),
    /// Predicted vehicle runtime entity ID (v649+, conditional on InClientPredictedInVehicle)
    pub predicted_vehicle: i64,
    /// Vehicle rotation (v662+, conditional on InClientPredictedInVehicle)
    pub vehicle_rotation: (f32, f32),
    /// Camera orientation (v748+)
    pub camera_orientation: (f32, f32, f32),
    /// Raw move vector (v766+)
    pub raw_move_vector: (f32, f32),
}

impl PlayerAuthInputPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 144;

    /// Create a new PlayerAuthInputPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Check if a flag is set
    pub fn has_flag(&self, flag: PlayerAuthInputData) -> bool {
        self.input_data.contains(&flag)
    }

    /// Set a flag
    pub fn set_flag(&mut self, flag: PlayerAuthInputData) {
        self.input_data.insert(flag);
    }

    /// Convert input flags to u64 bitfield (flags 0-63 only)
    fn flags_to_u64(&self) -> u64 {
        let mut value: u64 = 0;
        for flag in &self.input_data {
            let bit = flag.bit_index();
            if bit < 64 {
                value |= 1u64 << bit;
            }
        }
        value
    }

    /// Parse input flags from u64 bitfield (flags 0-63 only)
    fn flags_from_u64(value: u64) -> HashSet<PlayerAuthInputData> {
        let mut flags = HashSet::new();
        for flag in PlayerAuthInputData::all_variants() {
            let bit = flag.bit_index();
            if bit < 64 && (value & (1u64 << bit)) != 0 {
                flags.insert(*flag);
            }
        }
        flags
    }

    /// Write large var int flags (v766+)
    fn write_large_var_int_flags(&self, buf: &mut BytesMut) {
        // For flags beyond 64 bits, we need multiple var longs
        // Currently we have ~65 flags, so we need 2 var longs
        let flag_value = self.flags_to_u64();

        // Write as big varint (7 bits per byte, continue bit in high bit)
        // PlayerAuthInputData has 65 flags (0-64), so we need up to 10 bytes
        let high_flags: u128 = if self.has_flag(PlayerAuthInputData::SneakCurrentRaw) {
            1u128 << 64
        } else {
            0
        };
        let combined_flags = (flag_value as u128) | high_flags;
        Self::write_big_var_int(buf, combined_flags);
    }

    /// Write a big varint (arbitrary precision, up to 128 bits)
    fn write_big_var_int(buf: &mut BytesMut, mut value: u128) {
        loop {
            let mut byte = (value & 0x7F) as u8;
            value >>= 7;
            if value != 0 {
                byte |= 0x80;
            }
            buf.put_u8(byte);
            if value == 0 {
                break;
            }
        }
    }

    /// Read large var int flags (v766+)
    /// Uses BigVarInt format: 7 bits per byte, high bit indicates more bytes
    fn read_large_var_int_flags(buf: &mut Bytes) -> Result<HashSet<PlayerAuthInputData>, ProtocolError> {
        let flags_value = Self::read_big_var_int(buf, 65)?; // 65 enum values (0-64)

        let mut flags = Self::flags_from_u128(flags_value);
        Ok(flags)
    }

    /// Read a big varint (arbitrary precision, up to max_bits bits)
    fn read_big_var_int(buf: &mut Bytes, max_bits: usize) -> Result<u128, ProtocolError> {
        let mut value: u128 = 0;
        let mut shift = 0;

        loop {
            if shift >= max_bits {
                return Err(ProtocolError::VarIntTooLarge);
            }
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }

            let byte = buf.get_u8();
            value |= ((byte & 0x7F) as u128) << shift;

            if (byte & 0x80) == 0 {
                return Ok(value);
            }
            shift += 7;
        }
    }

    /// Serialize everything after the head yaw for v2168+
    ///
    /// Ported from: `PlayerAuthInputSerializer_v2168#serialize` and
    /// `PlayerAuthInputSerializer_v2193#serialize`
    /// Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v2168/serializer/PlayerAuthInputSerializer_v2168.java
    fn serialize_v2168(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version < 2193 {
            buf.write_bool(true);
        }
        let mut flags: Vec<i32> = self.input_data.iter().map(|flag| flag.bit_index() as i32).collect();
        flags.sort_unstable();
        buf.write_unsigned_var_int(flags.len() as u32);
        for flag in flags {
            buf.write_var_int(flag);
        }

        buf.write_unsigned_var_int(self.input_mode as u32);
        buf.write_unsigned_var_int(self.play_mode as u32);
        buf.write_var_int(self.input_interaction_model as i32);
        buf.put_f32_le(self.interact_rotation.0);
        buf.put_f32_le(self.interact_rotation.1);
        buf.write_unsigned_var_long(self.tick);
        buf.put_f32_le(self.delta.0);
        buf.put_f32_le(self.delta.1);
        buf.put_f32_le(self.delta.2);

        let item_use = self
            .item_use_transaction
            .as_ref()
            .filter(|_| self.has_flag(PlayerAuthInputData::PerformItemInteraction));
        write_presence(buf, item_use.is_some(), version);
        if let Some(transaction) = item_use {
            transaction.serialize_v2168(buf, version)?;
        }

        let request = self
            .item_stack_request
            .as_ref()
            .filter(|_| self.has_flag(PlayerAuthInputData::PerformItemStackRequest));
        write_presence(buf, request.is_some(), version);
        if let Some(request) = request {
            request.serialize(buf, version)?;
        }

        let has_block_actions = self.has_flag(PlayerAuthInputData::PerformBlockActions);
        write_presence(buf, has_block_actions, version);
        if has_block_actions {
            buf.write_unsigned_var_int(self.player_actions.len() as u32);
            for action in &self.player_actions {
                buf.write_var_int(action.action as i32);
                buf.write_var_int(action.block_position.0);
                buf.write_var_int(action.block_position.1);
                buf.write_var_int(action.block_position.2);
                buf.write_var_int(action.face);
            }
        }

        let in_vehicle = self.has_flag(PlayerAuthInputData::InClientPredictedInVehicle);
        write_presence(buf, in_vehicle, version);
        if in_vehicle {
            buf.put_f32_le(self.vehicle_rotation.0);
            buf.put_f32_le(self.vehicle_rotation.1);
        }
        write_presence(buf, in_vehicle, version);
        if in_vehicle {
            buf.write_var_long(self.predicted_vehicle);
        }

        buf.put_f32_le(self.analog_move_vector.0);
        buf.put_f32_le(self.analog_move_vector.1);
        buf.put_f32_le(self.camera_orientation.0);
        buf.put_f32_le(self.camera_orientation.1);
        buf.put_f32_le(self.camera_orientation.2);
        buf.put_f32_le(self.raw_move_vector.0);
        buf.put_f32_le(self.raw_move_vector.1);
        Ok(())
    }

    /// Deserialize for v2168+. See [`Self::serialize_v2168`].
    fn deserialize_v2168(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let (pitch, yaw) = read_vec2(buf)?;
        let position = read_vec3(buf)?;
        let motion = read_vec2(buf)?;
        let head_yaw = buf.read_float_le()?;
        let mut packet = Self {
            rotation: (pitch, yaw, head_yaw),
            position,
            motion,
            ..Default::default()
        };

        if version >= 2193 || buf.read_bool()? {
            let known = PlayerAuthInputData::all_variants();
            for _ in 0..read_count(buf, known.len(), "input flags")? {
                let index = buf.read_var_int()?;
                let flag = usize::try_from(index).ok().and_then(|index| known.get(index)).ok_or_else(|| {
                    ProtocolError::DeserializeError(format!("unknown input flag {index}"))
                })?;
                packet.input_data.insert(*flag);
            }
        }

        packet.input_mode = InputMode::from_u32(buf.read_unsigned_var_int()?);
        packet.play_mode = ClientPlayMode::from_u32(buf.read_unsigned_var_int()?);
        packet.input_interaction_model = InputInteractionModel::from_u32(buf.read_var_int()? as u32);
        packet.interact_rotation = read_vec2(buf)?;
        packet.tick = buf.read_unsigned_var_long()?;
        packet.delta = read_vec3(buf)?;

        if read_presence(buf, version)? {
            packet.item_use_transaction = Some(ItemUseTransaction::deserialize_v2168(buf, version)?);
        }
        if read_presence(buf, version)? {
            packet.item_stack_request = Some(ItemStackRequest::deserialize(buf, version)?);
        }
        if read_presence(buf, version)? {
            for _ in 0..read_count(buf, MAX_BLOCK_ACTIONS, "block actions")? {
                packet.player_actions.push(PlayerBlockActionData {
                    action: PlayerActionType::try_from(buf.read_var_int()?)?,
                    block_position: (buf.read_var_int()?, buf.read_var_int()?, buf.read_var_int()?),
                    face: buf.read_var_int()?,
                });
            }
        }
        if read_presence(buf, version)? {
            packet.vehicle_rotation = read_vec2(buf)?;
        }
        if read_presence(buf, version)? {
            packet.predicted_vehicle = buf.read_var_long()?;
        }

        packet.analog_move_vector = read_vec2(buf)?;
        packet.camera_orientation = read_vec3(buf)?;
        packet.raw_move_vector = read_vec2(buf)?;
        Ok(packet)
    }

    /// Convert u128 flags to HashSet
    fn flags_from_u128(value: u128) -> HashSet<PlayerAuthInputData> {
        let mut flags = HashSet::new();
        for flag in PlayerAuthInputData::all_variants() {
            let bit = flag.bit_index();
            if bit < 128 && (value & (1u128 << bit)) != 0 {
                flags.insert(*flag);
            }
        }
        flags
    }
}

impl BedrockPacket for PlayerAuthInputPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::PlayerAuthInput
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for PlayerAuthInputPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Rotation (x, y first, z after motion)
        buf.put_f32_le(self.rotation.0); // pitch
        buf.put_f32_le(self.rotation.1); // yaw

        // Position
        buf.put_f32_le(self.position.0);
        buf.put_f32_le(self.position.1);
        buf.put_f32_le(self.position.2);

        // Motion
        buf.put_f32_le(self.motion.0);
        buf.put_f32_le(self.motion.1);

        // Head yaw (rotation.z)
        buf.put_f32_le(self.rotation.2);

        if version >= 2168 {
            return self.serialize_v2168(buf, version);
        }

        // Input flags
        if version >= 766 {
            self.write_large_var_int_flags(buf);
        } else {
            buf.write_unsigned_var_long(self.flags_to_u64());
        }

        // Input mode
        buf.write_unsigned_var_int(self.input_mode as u32);

        // Play mode
        buf.write_unsigned_var_int(self.play_mode as u32);

        // Input interaction model (v527+)
        if version >= 527 {
            buf.write_unsigned_var_int(self.input_interaction_model as u32);
        }

        // v748+: interactRotation comes here
        if version >= 748 {
            buf.put_f32_le(self.interact_rotation.0);
            buf.put_f32_le(self.interact_rotation.1);
        } else if self.play_mode == ClientPlayMode::Reality {
            // VR gaze direction (pre-v748)
            buf.put_f32_le(self.vr_gaze_direction.0);
            buf.put_f32_le(self.vr_gaze_direction.1);
            buf.put_f32_le(self.vr_gaze_direction.2);
        }

        // v419+: tick and delta
        if version >= 419 {
            buf.write_unsigned_var_long(self.tick);
            buf.put_f32_le(self.delta.0);
            buf.put_f32_le(self.delta.1);
            buf.put_f32_le(self.delta.2);
        }

        // v428+: Conditional data based on flags
        if version >= 428 {
            // Item use transaction
            if self.has_flag(PlayerAuthInputData::PerformItemInteraction) {
                if let Some(ref txn) = self.item_use_transaction {
                    if version >= 712 {
                        txn.serialize_v712(buf, version);
                    } else {
                        txn.serialize_v428(buf, version);
                    }
                }
            }

            // Item stack request
            if self.has_flag(PlayerAuthInputData::PerformItemStackRequest) {
                if let Some(ref req) = self.item_stack_request {
                    req.serialize(buf, version)?;
                }
            }

            // Player block actions
            if self.has_flag(PlayerAuthInputData::PerformBlockActions) {
                buf.write_var_int(self.player_actions.len() as i32);
                for action in &self.player_actions {
                    action.serialize(buf);
                }
            }
        }

        // v649+: Predicted vehicle (conditional)
        if version >= 649 && self.has_flag(PlayerAuthInputData::InClientPredictedInVehicle) {
            // v662+: vehicle rotation comes before predicted vehicle
            if version >= 662 {
                buf.put_f32_le(self.vehicle_rotation.0);
                buf.put_f32_le(self.vehicle_rotation.1);
            }
            buf.write_var_long(self.predicted_vehicle);
        }

        // v575+: analog move vector
        if version >= 575 {
            buf.put_f32_le(self.analog_move_vector.0);
            buf.put_f32_le(self.analog_move_vector.1);
        }

        // v748+: camera orientation
        if version >= 748 {
            buf.put_f32_le(self.camera_orientation.0);
            buf.put_f32_le(self.camera_orientation.1);
            buf.put_f32_le(self.camera_orientation.2);
        }

        // v766+: raw move vector
        if version >= 766 {
            buf.put_f32_le(self.raw_move_vector.0);
            buf.put_f32_le(self.raw_move_vector.1);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if version >= 2168 {
            return Self::deserialize_v2168(buf, version);
        }

        // Rotation (x, y first)
        if buf.remaining() < 8 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let rot_x = buf.get_f32_le();
        let rot_y = buf.get_f32_le();

        // Position
        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let position = (buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le());

        // Motion
        if buf.remaining() < 8 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let motion = (buf.get_f32_le(), buf.get_f32_le());

        // Head yaw (rotation.z)
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let rot_z = buf.get_f32_le();
        let rotation = (rot_x, rot_y, rot_z);

        // Input flags
        let input_data = if version >= 766 {
            Self::read_large_var_int_flags(buf)?
        } else {
            let flag_value = buf.read_unsigned_var_long()?;
            Self::flags_from_u64(flag_value)
        };

        // Input mode
        let input_mode = InputMode::from_u32(buf.read_unsigned_var_int()?);

        // Play mode
        let play_mode = ClientPlayMode::from_u32(buf.read_unsigned_var_int()?);

        // Input interaction model (v527+)
        let input_interaction_model = if version >= 527 {
            InputInteractionModel::from_u32(buf.read_unsigned_var_int()?)
        } else {
            InputInteractionModel::Touch
        };

        // v748+: interactRotation
        let interact_rotation;
        let vr_gaze_direction;
        if version >= 748 {
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            interact_rotation = (buf.get_f32_le(), buf.get_f32_le());
            vr_gaze_direction = (0.0, 0.0, 0.0);
        } else if play_mode == ClientPlayMode::Reality {
            if buf.remaining() < 12 {
                return Err(ProtocolError::BufferUnderflow);
            }
            vr_gaze_direction = (buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le());
            interact_rotation = (0.0, 0.0);
        } else {
            vr_gaze_direction = (0.0, 0.0, 0.0);
            interact_rotation = (0.0, 0.0);
        }

        // v419+: tick and delta
        let (tick, delta) = if version >= 419 {
            let tick = buf.read_unsigned_var_long()?;
            if buf.remaining() < 12 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let delta = (buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le());
            (tick, delta)
        } else {
            (0, (0.0, 0.0, 0.0))
        };

        // v428+: Conditional data based on flags
        let mut item_use_transaction = None;
        let mut item_stack_request = None;
        let mut player_actions = Vec::new();

        if version >= 428 {
            // Item use transaction
            if input_data.contains(&PlayerAuthInputData::PerformItemInteraction) {
                item_use_transaction = Some(if version >= 712 {
                    ItemUseTransaction::deserialize_v712(buf, version)?
                } else {
                    ItemUseTransaction::deserialize_v428(buf, version)?
                });
            }

            // Item stack request
            if input_data.contains(&PlayerAuthInputData::PerformItemStackRequest) {
                item_stack_request = Some(ItemStackRequest::deserialize(buf, version)?);
            }

            // Player block actions
            if input_data.contains(&PlayerAuthInputData::PerformBlockActions) {
                let action_count = buf.read_var_int()? as usize;
                player_actions = Vec::with_capacity(action_count.min(32));
                for _ in 0..action_count.min(32) {
                    player_actions.push(PlayerBlockActionData::deserialize(buf)?);
                }
            }
        }

        // v649+: Predicted vehicle (conditional)
        let (predicted_vehicle, vehicle_rotation) =
            if version >= 649 && input_data.contains(&PlayerAuthInputData::InClientPredictedInVehicle) {
                let vehicle_rotation = if version >= 662 {
                    if buf.remaining() < 8 {
                        return Err(ProtocolError::BufferUnderflow);
                    }
                    (buf.get_f32_le(), buf.get_f32_le())
                } else {
                    (0.0, 0.0)
                };
                let predicted_vehicle = buf.read_var_long()?;
                (predicted_vehicle, vehicle_rotation)
            } else {
                (0, (0.0, 0.0))
            };

        // v575+: analog move vector
        let analog_move_vector = if version >= 575 {
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            (buf.get_f32_le(), buf.get_f32_le())
        } else {
            (0.0, 0.0)
        };

        // v748+: camera orientation
        let camera_orientation = if version >= 748 {
            if buf.remaining() < 12 {
                return Err(ProtocolError::BufferUnderflow);
            }
            (buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le())
        } else {
            (0.0, 0.0, 0.0)
        };

        // v766+: raw move vector
        let raw_move_vector = if version >= 766 {
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            (buf.get_f32_le(), buf.get_f32_le())
        } else {
            (0.0, 0.0)
        };

        Ok(Self {
            rotation,
            position,
            motion,
            input_data,
            input_mode,
            play_mode,
            input_interaction_model,
            vr_gaze_direction,
            tick,
            delta,
            item_use_transaction,
            item_stack_request,
            player_actions,
            interact_rotation,
            analog_move_vector,
            predicted_vehicle,
            vehicle_rotation,
            camera_orientation,
            raw_move_vector,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v388() {
        let mut packet = PlayerAuthInputPacket::new();
        packet.rotation = (10.0, 20.0, 30.0);
        packet.position = (100.0, 64.0, 200.0);
        packet.motion = (0.1, 0.2);
        packet.input_mode = InputMode::Mouse;
        packet.play_mode = ClientPlayMode::Normal;
        packet.set_flag(PlayerAuthInputData::Jumping);
        packet.set_flag(PlayerAuthInputData::Sprinting);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 388).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 388).unwrap();

        assert_eq!(decoded.rotation, (10.0, 20.0, 30.0));
        assert_eq!(decoded.position, (100.0, 64.0, 200.0));
        assert!((decoded.motion.0 - 0.1).abs() < 0.001);
        assert!(decoded.has_flag(PlayerAuthInputData::Jumping));
        assert!(decoded.has_flag(PlayerAuthInputData::Sprinting));
    }

    #[test]
    fn test_roundtrip_v419() {
        let mut packet = PlayerAuthInputPacket::new();
        packet.tick = 12345;
        packet.delta = (1.0, 2.0, 3.0);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.tick, 12345);
        assert_eq!(decoded.delta, (1.0, 2.0, 3.0));
    }

    #[test]
    fn test_roundtrip_v527() {
        let mut packet = PlayerAuthInputPacket::new();
        packet.input_interaction_model = InputInteractionModel::Crosshair;

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 527).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 527).unwrap();

        assert_eq!(decoded.input_interaction_model, InputInteractionModel::Crosshair);
    }

    #[test]
    fn test_roundtrip_v575() {
        let mut packet = PlayerAuthInputPacket::new();
        packet.analog_move_vector = (0.5, -0.5);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 575).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 575).unwrap();

        assert!((decoded.analog_move_vector.0 - 0.5).abs() < 0.001);
        assert!((decoded.analog_move_vector.1 - (-0.5)).abs() < 0.001);
    }

    #[test]
    fn test_roundtrip_v748() {
        let mut packet = PlayerAuthInputPacket::new();
        packet.interact_rotation = (45.0, 90.0);
        packet.camera_orientation = (1.0, 2.0, 3.0);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 748).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 748).unwrap();

        assert_eq!(decoded.interact_rotation, (45.0, 90.0));
        assert_eq!(decoded.camera_orientation, (1.0, 2.0, 3.0));
    }

    #[test]
    fn test_roundtrip_v766() {
        let mut packet = PlayerAuthInputPacket::new();
        packet.raw_move_vector = (0.25, 0.75);
        packet.set_flag(PlayerAuthInputData::JumpPressedRaw);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 766).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 766).unwrap();

        assert!((decoded.raw_move_vector.0 - 0.25).abs() < 0.001);
        assert!(decoded.has_flag(PlayerAuthInputData::JumpPressedRaw));
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(PlayerAuthInputPacket::PACKET_ID, 144);
        assert_eq!(PlayerAuthInputPacket::packet_id(), 144);
    }

    #[test]
    fn test_roundtrip_v944_client_cooldown_state() {
        // v944 (PlayerAuthInputSerializer_v944) appends a single clientCooldownState
        // byte after the item use transaction's existing v712+ fields.
        let mut packet = PlayerAuthInputPacket::new();
        packet.set_flag(PlayerAuthInputData::PerformItemInteraction);
        packet.item_use_transaction = Some(ItemUseTransaction {
            action_type: 2,
            block_position: (12, -64, -9),
            client_cooldown_state: 7,
            ..Default::default()
        });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 944).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 944).unwrap();

        let txn = decoded.item_use_transaction.expect("item_use_transaction");
        assert_eq!(txn.action_type, 2);
        assert_eq!(txn.block_position, (12, -64, -9));
        assert_eq!(txn.client_cooldown_state, 7);
    }

    #[test]
    fn test_roundtrip_pre_v944_no_client_cooldown_state_on_wire() {
        // Regression guard: v766 (just below the v944 boundary) must not read/write
        // the extra byte at all - the transaction only has the v712+ fields.
        let mut packet = PlayerAuthInputPacket::new();
        packet.set_flag(PlayerAuthInputData::PerformItemInteraction);
        packet.item_use_transaction = Some(ItemUseTransaction {
            action_type: 1,
            client_cooldown_state: 9, // must be ignored on the wire below v944
            ..Default::default()
        });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 766).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 766).unwrap();

        let txn = decoded.item_use_transaction.expect("item_use_transaction");
        assert_eq!(txn.action_type, 1);
        assert_eq!(txn.client_cooldown_state, 0, "no cooldown byte on the wire below v944");
    }

    /// A standing player as `PlayerAuthInputSerializer_v2168` writes it, byte by byte.
    fn v2168_bytes(version: i32) -> BytesMut {
        let two = version < 2193;
        let mut buf = BytesMut::new();
        for value in [10.0f32, 20.0, 1.5, 65.62, -2.5, 0.0, 1.0, 30.0] {
            buf.put_f32_le(value);
        }
        if two {
            buf.put_u8(1);
        }
        // three flags as zigzag VarInts: Up (10), VerticalCollision (50), SneakCurrentRaw (64)
        buf.extend_from_slice(&[3, 20, 100, 128, 1]);
        buf.extend_from_slice(&[1, 0]); // mouse, normal
        buf.put_u8(2); // crosshair, zigzag
        buf.put_f32_le(5.0);
        buf.put_f32_le(6.0);
        buf.extend_from_slice(&[0xAC, 0x02]); // tick 300
        for value in [0.0f32, -0.0784, 0.0] {
            buf.put_f32_le(value);
        }
        for _ in 0..5 {
            if two {
                buf.put_u8(1);
            }
            buf.put_u8(0);
        }
        for value in [0.0f32, 1.0, 0.1, 0.2, 0.3, 0.0, 1.0] {
            buf.put_f32_le(value);
        }
        buf
    }

    #[test]
    fn test_v2168_and_v2193_exact_bytes() {
        for version in [2168, 2169, 2193, 2225, 2259] {
            let bytes = v2168_bytes(version);
            let mut read_buf = bytes.clone().freeze();
            let packet = PlayerAuthInputPacket::deserialize(&mut read_buf, version).unwrap();
            assert!(read_buf.is_empty(), "v{version} leaves {} bytes", read_buf.len());
            assert_eq!(packet.rotation, (10.0, 20.0, 30.0));
            assert_eq!(packet.position, (1.5, 65.62, -2.5));
            assert_eq!(packet.tick, 300);
            assert_eq!(packet.input_interaction_model, InputInteractionModel::Crosshair);
            assert_eq!(packet.input_data.len(), 3);
            assert!(packet.has_flag(PlayerAuthInputData::Up));
            assert!(packet.has_flag(PlayerAuthInputData::VerticalCollision));
            assert!(packet.has_flag(PlayerAuthInputData::SneakCurrentRaw));
            assert_eq!(packet.raw_move_vector, (0.0, 1.0));

            let mut written = BytesMut::new();
            packet.serialize(&mut written, version).unwrap();
            assert_eq!(written, bytes, "v{version}");
        }
    }

    #[test]
    fn test_v2168_all_optional_parts() {
        for version in [2168, 2193] {
            let mut packet = PlayerAuthInputPacket::new();
            packet.set_flag(PlayerAuthInputData::PerformItemInteraction);
            packet.set_flag(PlayerAuthInputData::PerformItemStackRequest);
            packet.set_flag(PlayerAuthInputData::PerformBlockActions);
            packet.set_flag(PlayerAuthInputData::InClientPredictedInVehicle);
            packet.item_use_transaction = Some(ItemUseTransaction {
                legacy_request_id: -4,
                legacy_slots: vec![LegacySetItemSlotData { container_id: 28, slots: vec![3, 4] }],
                action_type: 1,
                trigger_type: ItemUseTriggerType::PlayerInput,
                block_position: (12, -61, -9),
                block_face: 255,
                hotbar_slot: 3,
                item_in_hand: ItemData { runtime_id: 7, count: 2, using_net_id: true, net_id: 11, ..Default::default() },
                block_runtime_id: 900,
                client_interact_prediction: PredictedResult::Success,
                client_cooldown_state: 7,
                hand: 1,
                ..Default::default()
            });
            packet.item_stack_request = Some(ItemStackRequest::new(-3, Vec::new()));
            // Unlike older versions, every action carries its position and face.
            packet.player_actions.push(PlayerBlockActionData {
                action: PlayerActionType::StopBreak,
                block_position: (10, 20, -30),
                face: 1,
            });
            packet.vehicle_rotation = (1.0, 2.0);
            packet.predicted_vehicle = -99;
            packet.raw_move_vector = (0.25, 0.75);

            let mut buf = BytesMut::new();
            packet.serialize(&mut buf, version).unwrap();
            let mut read_buf = buf.freeze();
            let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, version).unwrap();

            assert!(read_buf.is_empty());
            let transaction = decoded.item_use_transaction.expect("item_use_transaction");
            assert_eq!(transaction.legacy_slots[0].slots, vec![3, 4]);
            assert_eq!(transaction.block_position, (12, -61, -9));
            assert_eq!(transaction.block_face, 255);
            assert_eq!(transaction.item_in_hand.net_id, 11);
            assert_eq!(transaction.block_runtime_id, 900);
            assert_eq!(transaction.client_cooldown_state, 7);
            assert_eq!(transaction.hand, if version >= 2193 { 1 } else { 0 });
            assert_eq!(decoded.item_stack_request.expect("item_stack_request").request_id, -3);
            assert_eq!(decoded.player_actions[0].action, PlayerActionType::StopBreak);
            assert_eq!(decoded.player_actions[0].block_position, (10, 20, -30));
            assert_eq!(decoded.vehicle_rotation, (1.0, 2.0));
            assert_eq!(decoded.predicted_vehicle, -99);
            assert_eq!(decoded.raw_move_vector, (0.25, 0.75));
        }
    }

    #[test]
    fn test_v2168_refuses_unknown_flags() {
        let mut bytes = v2168_bytes(2168);
        bytes[34] = 130; // zigzag of 65
        bytes[35] = 1;
        assert!(PlayerAuthInputPacket::deserialize(&mut bytes.freeze(), 2168).is_err());
    }

    #[test]
    fn test_block_actions_v428() {
        let mut packet = PlayerAuthInputPacket::new();
        packet.set_flag(PlayerAuthInputData::PerformBlockActions);
        packet.player_actions.push(PlayerBlockActionData {
            action: PlayerActionType::StartBreak,
            block_position: (10, 20, 30),
            face: 1,
        });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 428).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerAuthInputPacket::deserialize(&mut read_buf, 428).unwrap();

        assert!(decoded.has_flag(PlayerAuthInputData::PerformBlockActions));
        assert_eq!(decoded.player_actions.len(), 1);
        assert_eq!(decoded.player_actions[0].block_position, (10, 20, 30));
        assert_eq!(decoded.player_actions[0].face, 1);
    }
}
