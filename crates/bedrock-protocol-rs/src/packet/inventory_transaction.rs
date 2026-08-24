//! Inventory transaction packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/InventoryTransactionPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/InventoryTransactionPacket.java
//!
//! Serializers:
//! - v291: org/cloudburstmc/protocol/bedrock/codec/v291/serializer/InventoryTransactionSerializer_v291.java
//! - v407: org/cloudburstmc/protocol/bedrock/codec/v407/serializer/InventoryTransactionSerializer_v407.java
//!
//! Packet ID: 30
//!
//! Tier 2 packet: Complex transaction-type-based serialization with version changes.

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::packet::inventory_content::ItemData;
use crate::types::Vector3f;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Inventory transaction types
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/transaction/InventoryTransactionType.java
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum InventoryTransactionType {
    #[default]
    Normal = 0,
    InventoryMismatch = 1,
    ItemUse = 2,
    ItemUseOnEntity = 3,
    ItemRelease = 4,
}

impl InventoryTransactionType {
    pub fn from_id(id: u32) -> Option<Self> {
        match id {
            0 => Some(Self::Normal),
            1 => Some(Self::InventoryMismatch),
            2 => Some(Self::ItemUse),
            3 => Some(Self::ItemUseOnEntity),
            4 => Some(Self::ItemRelease),
            _ => None,
        }
    }

    pub fn id(&self) -> u32 {
        *self as u32
    }
}

/// Inventory source type
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/transaction/InventorySource.Type
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum InventorySourceType {
    #[default]
    Invalid = 0,
    Container,
    Global,
    WorldInteraction,
    Creative,
    UntrackedInteractionUi,
    NonImplementedTodo,
}

impl InventorySourceType {
    pub fn from_id(id: i32) -> Self {
        match id {
            -1 => Self::Invalid,
            0 => Self::Container,
            1 => Self::Global,
            2 => Self::WorldInteraction,
            3 => Self::Creative,
            100 => Self::UntrackedInteractionUi,
            99999 => Self::NonImplementedTodo,
            _ => Self::Invalid,
        }
    }

    pub fn id(&self) -> i32 {
        match self {
            Self::Invalid => -1,
            Self::Container => 0,
            Self::Global => 1,
            Self::WorldInteraction => 2,
            Self::Creative => 3,
            Self::UntrackedInteractionUi => 100,
            Self::NonImplementedTodo => 99999,
        }
    }
}

/// Inventory source flag
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/transaction/InventorySource.Flag
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum InventorySourceFlag {
    DropItem = 0,
    PickupItem = 1,
    #[default]
    None = 2,
}

impl InventorySourceFlag {
    pub fn from_id(id: u32) -> Self {
        match id {
            0 => Self::DropItem,
            1 => Self::PickupItem,
            _ => Self::None,
        }
    }

    pub fn id(&self) -> u32 {
        *self as u32
    }
}

/// Inventory source data
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/transaction/InventorySource.java
#[derive(Debug, Clone, Default)]
pub struct InventorySource {
    pub source_type: InventorySourceType,
    pub container_id: i32,
    pub flag: InventorySourceFlag,
}

impl InventorySource {
    pub fn container(container_id: i32) -> Self {
        Self {
            source_type: InventorySourceType::Container,
            container_id,
            flag: InventorySourceFlag::None,
        }
    }

    pub fn creative() -> Self {
        Self {
            source_type: InventorySourceType::Creative,
            container_id: -1,
            flag: InventorySourceFlag::None,
        }
    }

    pub fn world_interaction(flag: InventorySourceFlag) -> Self {
        Self {
            source_type: InventorySourceType::WorldInteraction,
            container_id: -1,
            flag,
        }
    }

    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.write_unsigned_var_int(self.source_type.id() as u32);
        match self.source_type {
            InventorySourceType::Container | InventorySourceType::UntrackedInteractionUi | InventorySourceType::NonImplementedTodo => {
                buf.write_var_int(self.container_id);
            }
            InventorySourceType::WorldInteraction => {
                buf.write_unsigned_var_int(self.flag.id());
            }
            _ => {}
        }
    }

    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let source_type_id = buf.read_unsigned_var_int()? as i32;
        let source_type = InventorySourceType::from_id(source_type_id);

        let (container_id, flag) = match source_type {
            InventorySourceType::Container | InventorySourceType::UntrackedInteractionUi | InventorySourceType::NonImplementedTodo => {
                (buf.read_var_int()?, InventorySourceFlag::None)
            }
            InventorySourceType::WorldInteraction => {
                let flag_id = buf.read_unsigned_var_int()?;
                (-1, InventorySourceFlag::from_id(flag_id))
            }
            _ => (-1, InventorySourceFlag::None),
        };

        Ok(Self {
            source_type,
            container_id,
            flag,
        })
    }

    fn serialize_v1001(&self, buf: &mut BytesMut) {
        buf.write_unsigned_var_int(self.source_type.id() as u32);
        buf.write_bool(true);
        match self.source_type {
            InventorySourceType::Container | InventorySourceType::NonImplementedTodo => {
                buf.write_bool(true);
                buf.put_i8(self.container_id as i8);
            }
            _ => buf.write_bool(false),
        }

        buf.write_bool(true);
        if self.source_type == InventorySourceType::WorldInteraction {
            buf.write_bool(true);
            buf.write_unsigned_var_int(self.flag.id());
        } else {
            buf.write_bool(false);
        }
    }

    fn deserialize_v1001(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let source_type = InventorySourceType::from_id(buf.read_unsigned_var_int()? as i32);
        let container_outer = buf.read_bool()?;
        let container_id = if container_outer && buf.read_bool()? {
            if !buf.has_remaining() {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_i8() as i32
        } else {
            0
        };

        let flag_outer = buf.read_bool()?;
        let flag = if flag_outer && buf.read_bool()? {
            InventorySourceFlag::from_id(buf.read_unsigned_var_int()?)
        } else {
            InventorySourceFlag::None
        };

        if source_type == InventorySourceType::WorldInteraction && flag == InventorySourceFlag::None {
            return Err(ProtocolError::DeserializeError(
                "v1001 world-interaction source is missing its flag".into(),
            ));
        }
        Ok(Self { source_type, container_id, flag })
    }
}

/// Inventory action data
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/transaction/InventoryActionData.java
#[derive(Debug, Clone, Default)]
pub struct InventoryActionData {
    pub source: InventorySource,
    pub slot: u32,
    pub from_item: ItemData,
    pub to_item: ItemData,
    pub stack_network_id: i32,
}

impl InventoryActionData {
    pub fn new(source: InventorySource, slot: u32, from_item: ItemData, to_item: ItemData) -> Self {
        Self {
            source,
            slot,
            from_item,
            to_item,
            stack_network_id: 0,
        }
    }

    pub fn serialize(&self, buf: &mut BytesMut, version: i32, has_network_ids: bool) {
        self.source.serialize(buf);
        buf.write_unsigned_var_int(self.slot);

        if version >= 407 {
            self.from_item.serialize_net_item(buf);
            self.to_item.serialize_net_item(buf);
        } else {
            self.from_item.serialize_v291(buf);
            self.to_item.serialize_v291(buf);
        }

        if has_network_ids {
            buf.write_var_int(self.stack_network_id);
        }
    }

    pub fn deserialize(buf: &mut Bytes, version: i32, has_network_ids: bool) -> Result<Self, ProtocolError> {
        let source = InventorySource::deserialize(buf)?;
        let slot = buf.read_unsigned_var_int()?;

        let (from_item, to_item) = if version >= 407 {
            (ItemData::deserialize_net_item(buf)?, ItemData::deserialize_net_item(buf)?)
        } else {
            (ItemData::deserialize_v291(buf)?, ItemData::deserialize_v291(buf)?)
        };

        let stack_network_id = if has_network_ids {
            buf.read_var_int()?
        } else {
            0
        };

        Ok(Self {
            source,
            slot,
            from_item,
            to_item,
            stack_network_id,
        })
    }

    fn serialize_v1001(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        self.source.serialize_v1001(buf);
        buf.write_unsigned_var_int(self.slot);
        self.from_item.serialize_network_item_stack_descriptor(buf, version)?;
        self.to_item.serialize_network_item_stack_descriptor(buf, version)?;
        Ok(())
    }

    fn deserialize_v1001(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        Ok(Self {
            source: InventorySource::deserialize_v1001(buf)?,
            slot: buf.read_unsigned_var_int()?,
            from_item: ItemData::deserialize_network_item_stack_descriptor(buf, version)?,
            to_item: ItemData::deserialize_network_item_stack_descriptor(buf, version)?,
            stack_network_id: 0,
        })
    }
}

/// Legacy set item slot data (v407+)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/transaction/LegacySetItemSlotData.java
#[derive(Debug, Clone, Default)]
pub struct LegacySetItemSlotData {
    pub container_id: i8,
    pub slots: Vec<u8>,
}

impl LegacySetItemSlotData {
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i8(self.container_id);
        buf.write_unsigned_var_int(self.slots.len() as u32);
        buf.extend_from_slice(&self.slots);
    }

    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let container_id = buf.read_i8()?;
        let len = buf.read_unsigned_var_int()? as usize;
        if buf.remaining() < len {
            return Err(ProtocolError::BufferUnderflow);
        }
        let mut slots = vec![0u8; len];
        buf.copy_to_slice(&mut slots);
        Ok(Self { container_id, slots })
    }
}

/// Block position (signed VarInt x, unsigned VarInt y, signed VarInt z)
#[derive(Debug, Clone, Default)]
pub struct BlockPosition {
    pub x: i32,
    pub y: u32,
    pub z: i32,
}

impl BlockPosition {
    pub fn new(x: i32, y: u32, z: i32) -> Self {
        Self { x, y, z }
    }

    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.write_var_int(self.x);
        buf.write_unsigned_var_int(self.y);
        buf.write_var_int(self.z);
    }

    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        Ok(Self {
            x: buf.read_var_int()?,
            y: buf.read_unsigned_var_int()?,
            z: buf.read_var_int()?,
        })
    }

    /// Serialize through the codec helper boundary where v944 changed Y to a signed VarInt.
    pub fn serialize_versioned(&self, buf: &mut BytesMut, version: i32) {
        buf.write_var_int(self.x);
        if version >= 944 {
            buf.write_var_int(self.y as i32);
        } else {
            buf.write_unsigned_var_int(self.y);
        }
        buf.write_var_int(self.z);
    }

    /// Deserialize through the codec helper boundary where v944 changed Y to a signed VarInt.
    pub fn deserialize_versioned(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        Ok(Self {
            x: buf.read_var_int()?,
            y: if version >= 944 {
                buf.read_var_int()? as u32
            } else {
                buf.read_unsigned_var_int()?
            },
            z: buf.read_var_int()?,
        })
    }
}

/// Item use trigger type (v712+)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum TriggerType {
    #[default]
    Unknown = 0,
    PlayerInput = 1,
    SimulationTick = 2,
}

impl TriggerType {
    pub fn from_id(id: u32) -> Self {
        match id {
            1 => Self::PlayerInput,
            2 => Self::SimulationTick,
            _ => Self::Unknown,
        }
    }

    pub fn id(&self) -> u32 {
        *self as u32
    }
}

/// Predicted result (v712+)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum PredictedResult {
    #[default]
    Failure = 0,
    Success = 1,
}

impl PredictedResult {
    pub fn from_id(u8: u8) -> Self {
        match u8 {
            1 => Self::Success,
            _ => Self::Failure,
        }
    }

    pub fn id(&self) -> u8 {
        *self as u8
    }
}

/// Packet ID: 30
///
/// Sent when a player performs inventory or item-related actions.
///
/// ## Transaction Types
/// - Normal: Simple inventory movement
/// - InventoryMismatch: Client detected inventory mismatch
/// - ItemUse: Player used item on block
/// - ItemUseOnEntity: Player used item on entity
/// - ItemRelease: Player released item (e.g., bow shot)
///
/// ## Version History
/// - v291: Base format
/// - v407: Added legacy request ID and legacy slots
/// - v712: Added trigger type and client interact prediction
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/InventoryTransactionPacket.java
#[derive(Debug, Clone, Default)]
pub struct InventoryTransactionPacket {
    /// Legacy request ID (v407+)
    /// If < -1 and even, has legacy slots
    pub legacy_request_id: i32,

    /// Legacy set item slots (v407+, only if legacy_request_id < -1 and even)
    pub legacy_slots: Vec<LegacySetItemSlotData>,

    /// Transaction type
    pub transaction_type: InventoryTransactionType,

    /// Inventory actions
    pub actions: Vec<InventoryActionData>,

    /// Action type (meaning depends on transaction type)
    pub action_type: u32,

    /// Runtime entity ID (for ItemUseOnEntity)
    pub runtime_entity_id: u64,

    /// Block position (for ItemUse)
    pub block_position: BlockPosition,

    /// Block face (for ItemUse)
    pub block_face: i32,

    /// Hotbar slot
    pub hotbar_slot: i32,

    /// Item in hand
    pub item_in_hand: ItemData,

    /// Player position
    pub player_position: Vector3f,

    /// Click position (for ItemUse and ItemUseOnEntity)
    pub click_position: Vector3f,

    /// Head position (for ItemRelease)
    pub head_position: Vector3f,

    /// Whether using network IDs for items (v407-v431)
    pub using_net_ids: bool,

    /// Block runtime ID (for ItemUse)
    pub block_runtime_id: u32,

    /// Trigger type (v712+)
    pub trigger_type: TriggerType,

    /// Client's prediction of the interaction result (v712+)
    pub client_interact_prediction: PredictedResult,

    /// Client cooldown state appended to item-use transactions in v1001+.
    pub client_cooldown_state: i8,
}

impl InventoryTransactionPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 30;

    /// Create a new InventoryTransactionPacket
    pub fn new(transaction_type: InventoryTransactionType) -> Self {
        Self {
            transaction_type,
            ..Default::default()
        }
    }

    fn serialize_item_use(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 1001 {
            buf.write_var_int(self.action_type as i32);
        } else {
            buf.write_unsigned_var_int(self.action_type);
        }

        // v712+: trigger_type comes right after action_type, before block_position
        // Ported from: BedrockCodecHelper_v712.java writeItemUse()
        if version >= 712 {
            if version >= 1001 {
                buf.put_u8(self.trigger_type.id() as u8);
            } else {
                buf.write_unsigned_var_int(self.trigger_type.id());
            }
        }

        self.block_position.serialize_versioned(buf, version);
        if version >= 1001 {
            buf.put_u8(u8::try_from(self.block_face).map_err(|_| {
                ProtocolError::SerializeError("v1001 block face exceeds u8".into())
            })?);
        } else {
            buf.write_var_int(self.block_face);
        }
        buf.write_var_int(self.hotbar_slot);

        if version >= 1001 {
            self.item_in_hand.serialize_network_item_stack_descriptor(buf, version)?;
        } else if version >= 407 {
            self.item_in_hand.serialize_net_item(buf);
        } else {
            self.item_in_hand.serialize_v291(buf);
        }

        buf.write_float_le(self.player_position.x);
        buf.write_float_le(self.player_position.y);
        buf.write_float_le(self.player_position.z);

        buf.write_float_le(self.click_position.x);
        buf.write_float_le(self.click_position.y);
        buf.write_float_le(self.click_position.z);

        // v712+: block_runtime_id and prediction at end
        if version >= 712 {
            buf.write_unsigned_var_int(self.block_runtime_id);
            if version >= 1001 {
                buf.put_u8(self.client_interact_prediction.id());
                buf.put_i8(self.client_cooldown_state);
            } else {
                buf.write_unsigned_var_int(self.client_interact_prediction.id() as u32);
            }
        }
        Ok(())
    }

    fn deserialize_item_use(buf: &mut Bytes, version: i32) -> Result<(u32, BlockPosition, i32, i32, ItemData, Vector3f, Vector3f, u32, TriggerType, PredictedResult, i8), ProtocolError> {
        let action_type = if version >= 1001 {
            u32::try_from(buf.read_var_int()?).map_err(|_| {
                ProtocolError::DeserializeError("negative inventory action type".into())
            })?
        } else {
            buf.read_unsigned_var_int()?
        };

        // v712+: trigger_type comes right after action_type, before block_position.
        // Ported from: BedrockCodecHelper_v712.java readItemUse()
        let trigger_type = if version >= 712 {
            if version >= 1001 {
                if !buf.has_remaining() {
                    return Err(ProtocolError::BufferUnderflow);
                }
                TriggerType::from_id(buf.get_u8() as u32)
            } else {
                TriggerType::from_id(buf.read_unsigned_var_int()?)
            }
        } else {
            TriggerType::default()
        };

        let block_position = BlockPosition::deserialize_versioned(buf, version)?;
        let block_face = if version >= 1001 {
            if !buf.has_remaining() {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_u8() as i32
        } else {
            buf.read_var_int()?
        };
        let hotbar_slot = buf.read_var_int()?;

        let item_in_hand = if version >= 1001 {
            ItemData::deserialize_network_item_stack_descriptor(buf, version)?
        } else if version >= 407 {
            ItemData::deserialize_net_item(buf)?
        } else {
            ItemData::deserialize_v291(buf)?
        };

        let player_position = Vector3f {
            x: buf.read_float_le()?,
            y: buf.read_float_le()?,
            z: buf.read_float_le()?,
        };

        let click_position = Vector3f {
            x: buf.read_float_le()?,
            y: buf.read_float_le()?,
            z: buf.read_float_le()?,
        };

        // v712+: block_runtime_id and predicted_result come at the end
        let block_runtime_id = if version >= 712 {
            buf.read_unsigned_var_int()?
        } else {
            0
        };

        let prediction = if version >= 712 {
            if version >= 1001 {
                if !buf.has_remaining() {
                    return Err(ProtocolError::BufferUnderflow);
                }
                PredictedResult::from_id(buf.get_u8())
            } else {
                PredictedResult::from_id(buf.read_unsigned_var_int()? as u8)
            }
        } else {
            PredictedResult::default()
        };

        let cooldown_state = if version >= 1001 {
            if !buf.has_remaining() {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_i8()
        } else {
            0
        };

        Ok((action_type, block_position, block_face, hotbar_slot, item_in_hand, player_position, click_position, block_runtime_id, trigger_type, prediction, cooldown_state))
    }

    fn serialize_item_use_on_entity(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_long(self.runtime_entity_id);
        if version >= 1001 {
            buf.write_var_int(self.action_type as i32);
        } else {
            buf.write_unsigned_var_int(self.action_type);
        }
        buf.write_var_int(self.hotbar_slot);

        if version >= 1001 {
            self.item_in_hand.serialize_network_item_stack_descriptor(buf, version)?;
        } else if version >= 407 {
            self.item_in_hand.serialize_net_item(buf);
        } else {
            self.item_in_hand.serialize_v291(buf);
        }

        buf.write_float_le(self.player_position.x);
        buf.write_float_le(self.player_position.y);
        buf.write_float_le(self.player_position.z);

        buf.write_float_le(self.click_position.x);
        buf.write_float_le(self.click_position.y);
        buf.write_float_le(self.click_position.z);
        Ok(())
    }

    fn deserialize_item_use_on_entity(buf: &mut Bytes, version: i32) -> Result<(u64, u32, i32, ItemData, Vector3f, Vector3f), ProtocolError> {
        let runtime_entity_id = buf.read_unsigned_var_long()?;
        let action_type = if version >= 1001 {
            u32::try_from(buf.read_var_int()?).map_err(|_| {
                ProtocolError::DeserializeError("negative inventory action type".into())
            })?
        } else {
            buf.read_unsigned_var_int()?
        };
        let hotbar_slot = buf.read_var_int()?;

        let item_in_hand = if version >= 1001 {
            ItemData::deserialize_network_item_stack_descriptor(buf, version)?
        } else if version >= 407 {
            ItemData::deserialize_net_item(buf)?
        } else {
            ItemData::deserialize_v291(buf)?
        };

        let player_position = Vector3f {
            x: buf.read_float_le()?,
            y: buf.read_float_le()?,
            z: buf.read_float_le()?,
        };

        let click_position = Vector3f {
            x: buf.read_float_le()?,
            y: buf.read_float_le()?,
            z: buf.read_float_le()?,
        };

        Ok((runtime_entity_id, action_type, hotbar_slot, item_in_hand, player_position, click_position))
    }

    fn serialize_item_release(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 1001 {
            buf.write_var_int(self.action_type as i32);
        } else {
            buf.write_unsigned_var_int(self.action_type);
        }
        buf.write_var_int(self.hotbar_slot);

        if version >= 1001 {
            self.item_in_hand.serialize_network_item_stack_descriptor(buf, version)?;
        } else if version >= 407 {
            self.item_in_hand.serialize_net_item(buf);
        } else {
            self.item_in_hand.serialize_v291(buf);
        }

        buf.write_float_le(self.head_position.x);
        buf.write_float_le(self.head_position.y);
        buf.write_float_le(self.head_position.z);
        Ok(())
    }

    fn deserialize_item_release(buf: &mut Bytes, version: i32) -> Result<(u32, i32, ItemData, Vector3f), ProtocolError> {
        let action_type = if version >= 1001 {
            u32::try_from(buf.read_var_int()?).map_err(|_| {
                ProtocolError::DeserializeError("negative inventory action type".into())
            })?
        } else {
            buf.read_unsigned_var_int()?
        };
        let hotbar_slot = buf.read_var_int()?;

        let item_in_hand = if version >= 1001 {
            ItemData::deserialize_network_item_stack_descriptor(buf, version)?
        } else if version >= 407 {
            ItemData::deserialize_net_item(buf)?
        } else {
            ItemData::deserialize_v291(buf)?
        };

        let head_position = Vector3f {
            x: buf.read_float_le()?,
            y: buf.read_float_le()?,
            z: buf.read_float_le()?,
        };

        Ok((action_type, hotbar_slot, item_in_hand, head_position))
    }
}

impl BedrockPacket for InventoryTransactionPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::InventoryTransaction
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for InventoryTransactionPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // v407+: Legacy request ID
        if version >= 407 {
            buf.write_var_int(self.legacy_request_id);

            let has_legacy_slots =
                self.legacy_request_id < -1 && (self.legacy_request_id & 1) == 0;
            if version >= 1001 {
                buf.write_bool(has_legacy_slots);
            }

            // Legacy slots (only if legacy_request_id < -1 and even)
            if has_legacy_slots {
                buf.write_unsigned_var_int(self.legacy_slots.len() as u32);
                for slot in &self.legacy_slots {
                    slot.serialize(buf);
                }
            }
        }

        // Transaction type
        if version >= 1001 {
            buf.write_bool(true);
        }
        buf.write_unsigned_var_int(self.transaction_type.id());

        // Actions array
        // v407-v430: has_network_ids boolean + optional networkStackId per action
        // v431+: removed has_network_ids boolean entirely (CloudburstMC BedrockCodecHelper_v431)
        let has_network_ids = version >= 407 && version < 431 && self.using_net_ids;
        if version >= 407 && version < 431 {
            buf.write_bool(has_network_ids);
        }

        if version >= 1001 {
            buf.write_bool(true);
        }
        buf.write_unsigned_var_int(self.actions.len() as u32);
        for action in &self.actions {
            if version >= 1001 {
                action.serialize_v1001(buf, version)?;
            } else {
                action.serialize(buf, version, has_network_ids);
            }
        }

        // Transaction type specific data
        match self.transaction_type {
            InventoryTransactionType::ItemUse => {
                self.serialize_item_use(buf, version)?;
            }
            InventoryTransactionType::ItemUseOnEntity => {
                self.serialize_item_use_on_entity(buf, version)?;
            }
            InventoryTransactionType::ItemRelease => {
                self.serialize_item_release(buf, version)?;
            }
            _ => {}
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let mut packet = Self::default();

        // v407+: Legacy request ID
        if version >= 407 {
            packet.legacy_request_id = buf.read_var_int()?;

            let has_legacy_slots = if version >= 1001 {
                let present = buf.read_bool()?;
                present && packet.legacy_request_id < -1 && (packet.legacy_request_id & 1) == 0
            } else {
                packet.legacy_request_id < -1 && (packet.legacy_request_id & 1) == 0
            };
            // Legacy slots (only if represented by the version's one-of value)
            if has_legacy_slots {
                let len = buf.read_unsigned_var_int()? as usize;
                packet.legacy_slots.reserve(len);
                for _ in 0..len {
                    packet.legacy_slots.push(LegacySetItemSlotData::deserialize(buf)?);
                }
            }
        }

        // Transaction type
        if version >= 1001 && !buf.read_bool()? {
            return Err(ProtocolError::DeserializeError(
                "v1001 inventory transaction is missing its type".into(),
            ));
        }
        let type_id = buf.read_unsigned_var_int()?;
        packet.transaction_type = InventoryTransactionType::from_id(type_id)
            .ok_or_else(|| ProtocolError::DeserializeError(format!("Invalid transaction type: {type_id}")))?;

        // Actions array
        // v407-v430: has_network_ids boolean + optional networkStackId per action
        // v431+: removed has_network_ids boolean entirely (CloudburstMC BedrockCodecHelper_v431)
        let has_network_ids = if version >= 407 && version < 431 {
            buf.read_bool()?
        } else {
            false
        };
        packet.using_net_ids = has_network_ids;

        if version >= 1001 && !buf.read_bool()? {
            return Err(ProtocolError::DeserializeError(
                "v1001 inventory transaction is missing its actions".into(),
            ));
        }
        let action_count = buf.read_unsigned_var_int()? as usize;
        packet.actions.reserve(action_count);
        for _ in 0..action_count {
            packet.actions.push(if version >= 1001 {
                InventoryActionData::deserialize_v1001(buf, version)?
            } else {
                InventoryActionData::deserialize(buf, version, has_network_ids)?
            });
        }

        // Transaction type specific data
        match packet.transaction_type {
            InventoryTransactionType::ItemUse => {
                let (action_type, block_position, block_face, hotbar_slot, item_in_hand, player_position, click_position, block_runtime_id, trigger_type, prediction, cooldown_state) =
                    Self::deserialize_item_use(buf, version)?;
                packet.action_type = action_type;
                packet.block_position = block_position;
                packet.block_face = block_face;
                packet.hotbar_slot = hotbar_slot;
                packet.item_in_hand = item_in_hand;
                packet.player_position = player_position;
                packet.click_position = click_position;
                packet.block_runtime_id = block_runtime_id;
                packet.trigger_type = trigger_type;
                packet.client_interact_prediction = prediction;
                packet.client_cooldown_state = cooldown_state;
            }
            InventoryTransactionType::ItemUseOnEntity => {
                let (runtime_entity_id, action_type, hotbar_slot, item_in_hand, player_position, click_position) =
                    Self::deserialize_item_use_on_entity(buf, version)?;
                packet.runtime_entity_id = runtime_entity_id;
                packet.action_type = action_type;
                packet.hotbar_slot = hotbar_slot;
                packet.item_in_hand = item_in_hand;
                packet.player_position = player_position;
                packet.click_position = click_position;
            }
            InventoryTransactionType::ItemRelease => {
                let (action_type, hotbar_slot, item_in_hand, head_position) =
                    Self::deserialize_item_release(buf, version)?;
                packet.action_type = action_type;
                packet.hotbar_slot = hotbar_slot;
                packet.item_in_hand = item_in_hand;
                packet.head_position = head_position;
            }
            _ => {}
        }

        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transaction_type() {
        assert_eq!(InventoryTransactionType::from_id(0), Some(InventoryTransactionType::Normal));
        assert_eq!(InventoryTransactionType::from_id(2), Some(InventoryTransactionType::ItemUse));
        assert_eq!(InventoryTransactionType::from_id(10), None);
    }

    #[test]
    fn test_inventory_source_roundtrip() {
        let source = InventorySource::container(5);

        let mut buf = BytesMut::new();
        source.serialize(&mut buf);

        let mut read_buf = buf.freeze();
        let decoded = InventorySource::deserialize(&mut read_buf).unwrap();

        assert_eq!(decoded.source_type, InventorySourceType::Container);
        assert_eq!(decoded.container_id, 5);
    }

    #[test]
    fn test_roundtrip_normal_v291() {
        let mut packet = InventoryTransactionPacket::new(InventoryTransactionType::Normal);
        packet.actions.push(InventoryActionData::new(
            InventorySource::container(0),
            10,
            ItemData::new(100, 64, 0),
            ItemData::air(),
        ));

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InventoryTransactionPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.transaction_type, InventoryTransactionType::Normal);
        assert_eq!(decoded.actions.len(), 1);
        assert_eq!(decoded.actions[0].slot, 10);
    }

    #[test]
    fn test_roundtrip_item_use_v291() {
        let mut packet = InventoryTransactionPacket::new(InventoryTransactionType::ItemUse);
        packet.action_type = 0; // Click block
        packet.block_position = BlockPosition::new(10, 64, -20);
        packet.block_face = 1;
        packet.hotbar_slot = 0;
        packet.item_in_hand = ItemData::new(1, 1, 0);
        packet.player_position = Vector3f::new(10.5, 65.0, -20.5);
        packet.click_position = Vector3f::new(0.5, 1.0, 0.5);
        // Note: block_runtime_id is v712+ only, not serialized for v291

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InventoryTransactionPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.transaction_type, InventoryTransactionType::ItemUse);
        assert_eq!(decoded.action_type, 0);
        assert_eq!(decoded.block_position.x, 10);
        assert_eq!(decoded.block_position.y, 64);
        assert_eq!(decoded.block_position.z, -20);
        assert_eq!(decoded.block_face, 1);
    }

    #[test]
    fn test_roundtrip_item_use_v712() {
        let mut packet = InventoryTransactionPacket::new(InventoryTransactionType::ItemUse);
        packet.action_type = 0; // Click block
        packet.trigger_type = TriggerType::PlayerInput;
        packet.block_position = BlockPosition::new(10, 64, -20);
        packet.block_face = 1;
        packet.hotbar_slot = 0;
        packet.item_in_hand = ItemData::new(1, 1, 0);
        packet.player_position = Vector3f::new(10.5, 65.0, -20.5);
        packet.click_position = Vector3f::new(0.5, 1.0, 0.5);
        packet.block_runtime_id = 12345;
        packet.client_interact_prediction = PredictedResult::Success;

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 712).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InventoryTransactionPacket::deserialize(&mut read_buf, 712).unwrap();

        assert_eq!(decoded.transaction_type, InventoryTransactionType::ItemUse);
        assert_eq!(decoded.action_type, 0);
        assert_eq!(decoded.trigger_type, TriggerType::PlayerInput);
        assert_eq!(decoded.block_position.x, 10);
        assert_eq!(decoded.block_position.y, 64);
        assert_eq!(decoded.block_position.z, -20);
        assert_eq!(decoded.block_face, 1);
        assert_eq!(decoded.block_runtime_id, 12345);
        assert_eq!(decoded.client_interact_prediction, PredictedResult::Success);
    }

    #[test]
    fn test_roundtrip_v407_with_legacy() {
        let mut packet = InventoryTransactionPacket::new(InventoryTransactionType::Normal);
        packet.legacy_request_id = -4; // Even negative number triggers legacy slots
        packet.legacy_slots.push(LegacySetItemSlotData {
            container_id: 0,
            slots: vec![1, 2, 3],
        });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InventoryTransactionPacket::deserialize(&mut read_buf, 407).unwrap();

        assert_eq!(decoded.legacy_request_id, -4);
        assert_eq!(decoded.legacy_slots.len(), 1);
        assert_eq!(decoded.legacy_slots[0].slots, vec![1, 2, 3]);
    }

    #[test]
    fn test_roundtrip_item_use_on_entity() {
        let mut packet = InventoryTransactionPacket::new(InventoryTransactionType::ItemUseOnEntity);
        packet.runtime_entity_id = 12345;
        packet.action_type = 1; // Attack
        packet.hotbar_slot = 0;
        packet.item_in_hand = ItemData::new(276, 1, 0); // Diamond sword
        packet.player_position = Vector3f::new(0.0, 64.0, 0.0);
        packet.click_position = Vector3f::new(0.5, 1.0, 0.5);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InventoryTransactionPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.transaction_type, InventoryTransactionType::ItemUseOnEntity);
        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.action_type, 1);
    }

    #[test]
    fn test_roundtrip_item_release() {
        let mut packet = InventoryTransactionPacket::new(InventoryTransactionType::ItemRelease);
        packet.action_type = 0; // Release
        packet.hotbar_slot = 0;
        packet.item_in_hand = ItemData::new(261, 1, 0); // Bow
        packet.head_position = Vector3f::new(0.0, 65.62, 0.0);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InventoryTransactionPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.transaction_type, InventoryTransactionType::ItemRelease);
        assert_eq!(decoded.action_type, 0);
        assert!((decoded.head_position.y - 65.62).abs() < 0.01);
    }

    #[test]
    fn v1001_uses_one_of_wrappers_descriptors_and_cooldown_state() {
        let mut packet = InventoryTransactionPacket::new(InventoryTransactionType::ItemUse);
        packet.trigger_type = TriggerType::PlayerInput;
        packet.block_position = BlockPosition::new(10, (-64_i32) as u32, -20);
        packet.block_face = 1;
        packet.item_in_hand = ItemData::air();
        packet.player_position = Vector3f::new(10.5, -63.0, -20.5);
        packet.click_position = Vector3f::new(0.5, 1.0, 0.5);
        packet.block_runtime_id = 12345;
        packet.client_interact_prediction = PredictedResult::Success;
        packet.client_cooldown_state = -7;

        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 1001).unwrap();
        assert_eq!(&bytes[..6], &[0, 0, 1, 2, 1, 0]);

        let decoded = InventoryTransactionPacket::deserialize(&mut bytes.freeze(), 1001).unwrap();
        assert_eq!(decoded.transaction_type, InventoryTransactionType::ItemUse);
        assert_eq!(decoded.block_position.y as i32, -64);
        assert_eq!(decoded.client_cooldown_state, -7);
        assert_eq!(decoded.client_interact_prediction, PredictedResult::Success);
    }

}
