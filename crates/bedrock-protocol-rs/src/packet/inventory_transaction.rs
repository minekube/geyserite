//! Ported from: org/cloudburstmc/protocol/bedrock/packet/InventoryTransactionPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/InventoryTransactionPacket.java

use crate::wire::prelude::*;
use bytes::{BufMut, Bytes, BytesMut};

use crate::types::{ItemData, ProtocolError, ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{
    check_len, limits, read_entries, read_len, read_list, write_list, BlockPos, Codec, StackSince, TwiceOpt, VarInt,
    VarUint, U8,
};

wire_enum! {
    pub enum InventoryTransactionType {
        Normal = 0,
        InventoryMismatch = 1,
        ItemUse = 2,
        ItemUseOnEntity = 3,
        ItemRelease = 4,
    }
}

/// Where the items of an action come from
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum InventorySourceType {
    #[default]
    Invalid = -1,
    Container = 0,
    Global = 1,
    WorldInteraction = 2,
    Creative = 3,
    UntrackedInteractionUi = 100,
    NonImplementedTodo = 99999,
}

impl InventorySourceType {
    /// `InventorySource.Type.byId`, which knows an answer for every id
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Self::Container,
            1 => Self::Global,
            2 => Self::WorldInteraction,
            3 => Self::Creative,
            100 => Self::UntrackedInteractionUi,
            99999 => Self::NonImplementedTodo,
            _ => Self::Invalid,
        }
    }
}

wire_enum! {
    pub enum InventorySourceFlag {
        DropItem = 0,
        PickupItem = 1,
        None = 2,
    }
}

#[derive(Debug, Clone, Default)]
pub struct InventorySource {
    pub source_type: InventorySourceType,
    pub container_id: i32,
    pub flag: InventorySourceFlag,
}

impl InventorySource {
    pub fn container(container_id: i32) -> Self {
        Self { source_type: InventorySourceType::Container, container_id, flag: InventorySourceFlag::None }
    }

    pub fn creative() -> Self {
        Self { source_type: InventorySourceType::Creative, container_id: -1, flag: InventorySourceFlag::None }
    }

    pub fn world_interaction(flag: InventorySourceFlag) -> Self {
        Self { source_type: InventorySourceType::WorldInteraction, container_id: -1, flag }
    }

    /// `writeSource` up to 2169
    fn write_plain(&self, buf: &mut BytesMut) {
        buf.write_unsigned_var_int(self.source_type as i32 as u32);
        match self.source_type {
            InventorySourceType::Container
            | InventorySourceType::UntrackedInteractionUi
            | InventorySourceType::NonImplementedTodo => {
                buf.write_var_int(self.container_id);
            }
            InventorySourceType::WorldInteraction => buf.write_unsigned_var_int(self.flag as u32),
            _ => {}
        }
    }

    fn read_plain(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let source_type = InventorySourceType::from_id(buf.read_unsigned_var_int()? as i32);
        let mut source = Self { source_type, container_id: -1, flag: InventorySourceFlag::None };
        match source_type {
            InventorySourceType::Container
            | InventorySourceType::UntrackedInteractionUi
            | InventorySourceType::NonImplementedTodo => {
                source.container_id = buf.read_var_int()?;
            }
            InventorySourceType::WorldInteraction => source.flag = VarUint::read(buf, version)?,
            _ => {}
        }
        Ok(source)
    }

    /// The container and the flag are optional values
    fn write_optional(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        buf.write_unsigned_var_int(self.source_type as i32 as u32);
        let container =
            matches!(self.source_type, InventorySourceType::Container | InventorySourceType::NonImplementedTodo);
        let container = container.then_some(self.container_id);
        let flag = (self.source_type == InventorySourceType::WorldInteraction).then_some(self.flag);
        TwiceOpt::<U8>::write(&container, buf, version)?;
        TwiceOpt::<VarUint>::write(&flag, buf, version)
    }

    fn read_optional(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let source_type = InventorySourceType::from_id(buf.read_unsigned_var_int()? as i32);
        let container_id: Option<i32> = TwiceOpt::<crate::wire::I8>::read(buf, version)?;
        let flag = TwiceOpt::<VarUint>::read(buf, version)?;
        if source_type == InventorySourceType::WorldInteraction && flag.is_none() {
            return Err(ProtocolError::DeserializeError("An interaction with the world needs a flag".into()));
        }
        Ok(Self {
            source_type,
            container_id: container_id.unwrap_or(0),
            flag: flag.unwrap_or(InventorySourceFlag::None),
        })
    }
}

/// A slot that the client has changed
#[derive(Debug, Clone, Default)]
pub struct InventoryActionData {
    pub source: InventorySource,
    pub slot: u32,
    pub from_item: ItemData,
    pub to_item: ItemData,
}

impl InventoryActionData {
    pub fn new(source: InventorySource, slot: u32, from_item: ItemData, to_item: ItemData) -> Self {
        Self { source, slot, from_item, to_item }
    }
}

/// `writeInventoryActions`. `InventoryTransaction` has its new form since 1001, `PlayerAuthInput` since 2168.
pub(super) struct Actions<const SINCE: i32>;
impl<const SINCE: i32> Codec<Vec<InventoryActionData>> for Actions<SINCE> {
    fn write(actions: &Vec<InventoryActionData>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        write_list(buf, actions, |buf, action| {
            if version >= SINCE {
                action.source.write_optional(buf, version)?;
            } else {
                action.source.write_plain(buf);
            }
            buf.write_unsigned_var_int(action.slot);
            StackSince::<SINCE>::write(&action.from_item, buf, version)?;
            StackSince::<SINCE>::write(&action.to_item, buf, version)
        })
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Vec<InventoryActionData>> {
        let len = read_len(buf, limits::INVENTORY_ACTIONS_OR_REQUESTS)?;
        read_entries(buf, len, |buf| {
            Ok(InventoryActionData {
                source: if version >= SINCE {
                    InventorySource::read_optional(buf, version)?
                } else {
                    InventorySource::read_plain(buf, version)?
                },
                slot: buf.read_unsigned_var_int()?,
                from_item: StackSince::<SINCE>::read(buf, version)?,
                to_item: StackSince::<SINCE>::read(buf, version)?,
            })
        })
    }
}

/// The slots of a container that a request has changed on the client
#[derive(Debug, Clone, Default)]
pub struct LegacySetItemSlotData {
    pub container_id: i8,
    pub slots: Vec<u8>,
}

/// Only even request ids below -1 have slots
fn has_legacy_slots(request_id: i32) -> bool {
    request_id < -1 && request_id & 1 == 0
}

/// The request id and its slots. Since `SINCE` a boolean says whether slots follow.
pub(super) fn write_legacy_request<const SINCE: i32>(
    id: i32,
    slots: &[LegacySetItemSlotData],
    buf: &mut BytesMut,
    version: i32,
) -> ProtocolResult<()> {
    buf.write_var_int(id);
    if version >= SINCE {
        buf.write_bool(has_legacy_slots(id));
    }
    if !has_legacy_slots(id) {
        return Ok(());
    }
    write_list(buf, slots, |buf, slot| {
        buf.put_i8(slot.container_id);
        buf.write_byte_array(&slot.slots);
        Ok(())
    })
}

pub(super) fn read_legacy_request<const SINCE: i32>(
    buf: &mut Bytes,
    version: i32,
) -> ProtocolResult<(i32, Vec<LegacySetItemSlotData>)> {
    let id = buf.read_var_int()?;
    let has_slots = if version >= SINCE { buf.read_bool()? } else { true };
    if !has_slots || !has_legacy_slots(id) {
        return Ok((id, Vec::new()));
    }
    let slots = read_list(buf, |buf| {
        let container_id = buf.read_i8()?;
        // No container has more slots
        let len = check_len(buf.read_unsigned_var_int()? as usize, 89)?;
        Ok(LegacySetItemSlotData { container_id, slots: read_entries(buf, len, VarIntRead::read_u8)? })
    })?;
    Ok((id, slots))
}

wire_enum! {
    /// What made the client use the item
    pub enum TriggerType {
        Unknown = 0,
        PlayerInput = 1,
        SimulationTick = 2,
    }
}

wire_enum! {
    /// Whether the client expects that using the item does something
    pub enum PredictedResult {
        Failure = 0,
        Success = 1,
    }
}

wire_enum! {
    pub enum HandSlot {
        MainHand = 0,
        OffHand = 1,
    }
}

/// A click with an item. `InventoryTransaction` has its new form since 1001, `PlayerAuthInput` since 2168.
#[derive(Debug, Clone, Default)]
pub struct ItemUse {
    pub action_type: u32,
    pub trigger_type: TriggerType,
    pub block_position: Vector3i,
    pub block_face: i32,
    pub hotbar_slot: i32,
    /// Since 2193
    pub hand: HandSlot,
    pub item_in_hand: ItemData,
    pub player_position: Vector3f,
    pub click_position: Vector3f,
    pub block_runtime_id: u32,
    pub client_interact_prediction: PredictedResult,
    /// Since 944
    pub client_cooldown_state: u8,
}

pub(super) struct ItemUseSince<const SINCE: i32>;
impl<const SINCE: i32> Codec<ItemUse> for ItemUseSince<SINCE> {
    fn write(item_use: &ItemUse, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        let new = version >= SINCE;
        if new {
            VarInt::write(&item_use.action_type, buf, version)?;
            U8::write(&item_use.trigger_type, buf, version)?;
        } else {
            VarUint::write(&item_use.action_type, buf, version)?;
            VarUint::write(&item_use.trigger_type, buf, version)?;
        }
        BlockPos::write(&item_use.block_position, buf, version)?;
        if new {
            U8::write(&item_use.block_face, buf, version)?;
        } else {
            buf.write_var_int(item_use.block_face);
        }
        buf.write_var_int(item_use.hotbar_slot);
        if version >= 2193 {
            U8::write(&item_use.hand, buf, version)?;
        }
        StackSince::<SINCE>::write(&item_use.item_in_hand, buf, version)?;
        item_use.player_position.write(buf, version)?;
        item_use.click_position.write(buf, version)?;
        buf.write_unsigned_var_int(item_use.block_runtime_id);
        if new {
            U8::write(&item_use.client_interact_prediction, buf, version)?;
        } else {
            VarUint::write(&item_use.client_interact_prediction, buf, version)?;
        }
        if version >= 944 {
            buf.put_u8(item_use.client_cooldown_state);
        }
        Ok(())
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<ItemUse> {
        let new = version >= SINCE;
        Ok(ItemUse {
            action_type: if new { VarInt::read(buf, version)? } else { VarUint::read(buf, version)? },
            trigger_type: if new { U8::read(buf, version)? } else { VarUint::read(buf, version)? },
            block_position: BlockPos::read(buf, version)?,
            block_face: if new { U8::read(buf, version)? } else { buf.read_var_int()? },
            hotbar_slot: buf.read_var_int()?,
            hand: if version >= 2193 { U8::read(buf, version)? } else { HandSlot::MainHand },
            item_in_hand: StackSince::<SINCE>::read(buf, version)?,
            player_position: Wire::read(buf, version)?,
            click_position: Wire::read(buf, version)?,
            block_runtime_id: buf.read_unsigned_var_int()?,
            client_interact_prediction: if new { U8::read(buf, version)? } else { VarUint::read(buf, version)? },
            client_cooldown_state: if version >= 944 { buf.read_u8()? } else { 0 },
        })
    }
}

/// What a client did with an item, outside of the requests of an inventory screen.
/// The type says which fields count.
#[derive(Debug, Clone, Default)]
pub struct InventoryTransactionPacket {
    pub legacy_request_id: i32,
    pub legacy_slots: Vec<LegacySetItemSlotData>,
    pub transaction_type: InventoryTransactionType,
    pub actions: Vec<InventoryActionData>,
    pub action_type: u32,
    pub runtime_entity_id: u64,
    pub block_position: Vector3i,
    pub block_face: i32,
    pub hotbar_slot: i32,
    pub item_in_hand: ItemData,
    pub player_position: Vector3f,
    pub click_position: Vector3f,
    pub head_position: Vector3f,
    pub block_runtime_id: u32,
    pub trigger_type: TriggerType,
    pub client_interact_prediction: PredictedResult,
    pub client_cooldown_state: u8,
    pub hand: HandSlot,
}

impl InventoryTransactionPacket {
    pub const PACKET_ID: u32 = 30;

    pub fn new(transaction_type: InventoryTransactionType) -> Self {
        Self { transaction_type, ..Self::default() }
    }

    fn item_use(&self) -> ItemUse {
        ItemUse {
            action_type: self.action_type,
            trigger_type: self.trigger_type,
            block_position: self.block_position,
            block_face: self.block_face,
            hotbar_slot: self.hotbar_slot,
            hand: self.hand,
            item_in_hand: self.item_in_hand.clone(),
            player_position: self.player_position,
            click_position: self.click_position,
            block_runtime_id: self.block_runtime_id,
            client_interact_prediction: self.client_interact_prediction,
            client_cooldown_state: self.client_cooldown_state,
        }
    }

    fn set_item_use(&mut self, item_use: ItemUse) {
        self.action_type = item_use.action_type;
        self.trigger_type = item_use.trigger_type;
        self.block_position = item_use.block_position;
        self.block_face = item_use.block_face;
        self.hotbar_slot = item_use.hotbar_slot;
        self.hand = item_use.hand;
        self.item_in_hand = item_use.item_in_hand;
        self.player_position = item_use.player_position;
        self.click_position = item_use.click_position;
        self.block_runtime_id = item_use.block_runtime_id;
        self.client_interact_prediction = item_use.client_interact_prediction;
        self.client_cooldown_state = item_use.client_cooldown_state;
    }
}

/// Signed since 1001
fn write_action_type(action_type: u32, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
    if version >= 1001 {
        VarInt::write(&action_type, buf, version)
    } else {
        VarUint::write(&action_type, buf, version)
    }
}

fn read_action_type(buf: &mut Bytes, version: i32) -> ProtocolResult<u32> {
    if version >= 1001 {
        VarInt::read(buf, version)
    } else {
        VarUint::read(buf, version)
    }
}

/// 1001 to 2169 have a boolean in front of the type and of the actions that has to be true
fn write_present(buf: &mut BytesMut, version: i32) {
    if (1001..2193).contains(&version) {
        buf.write_bool(true);
    }
}

fn read_present(buf: &mut Bytes, version: i32) -> ProtocolResult<()> {
    if (1001..2193).contains(&version) && !buf.read_bool()? {
        return Err(ProtocolError::DeserializeError("Inventory transaction without a type or actions".into()));
    }
    Ok(())
}

impl super::VersionedPacket for InventoryTransactionPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        write_legacy_request::<1001>(self.legacy_request_id, &self.legacy_slots, buf, version)?;
        write_present(buf, version);
        VarUint::write(&self.transaction_type, buf, version)?;
        write_present(buf, version);
        Actions::<1001>::write(&self.actions, buf, version)?;
        match self.transaction_type {
            InventoryTransactionType::Normal | InventoryTransactionType::InventoryMismatch => {}
            InventoryTransactionType::ItemUse => ItemUseSince::<1001>::write(&self.item_use(), buf, version)?,
            InventoryTransactionType::ItemUseOnEntity => {
                buf.write_unsigned_var_long(self.runtime_entity_id);
                write_action_type(self.action_type, buf, version)?;
                buf.write_var_int(self.hotbar_slot);
                if version >= 2225 {
                    U8::write(&self.hand, buf, version)?;
                }
                StackSince::<1001>::write(&self.item_in_hand, buf, version)?;
                self.player_position.write(buf, version)?;
                self.click_position.write(buf, version)?;
            }
            InventoryTransactionType::ItemRelease => {
                write_action_type(self.action_type, buf, version)?;
                buf.write_var_int(self.hotbar_slot);
                StackSince::<1001>::write(&self.item_in_hand, buf, version)?;
                self.head_position.write(buf, version)?;
                if version >= 2225 {
                    U8::write(&self.hand, buf, version)?;
                }
            }
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let (legacy_request_id, legacy_slots) = read_legacy_request::<1001>(buf, version)?;
        read_present(buf, version)?;
        let transaction_type = VarUint::read(buf, version)?;
        read_present(buf, version)?;
        let actions = Actions::<1001>::read(buf, version)?;
        let mut packet = Self { legacy_request_id, legacy_slots, transaction_type, actions, ..Self::default() };
        match transaction_type {
            InventoryTransactionType::Normal | InventoryTransactionType::InventoryMismatch => {}
            InventoryTransactionType::ItemUse => packet.set_item_use(ItemUseSince::<1001>::read(buf, version)?),
            InventoryTransactionType::ItemUseOnEntity => {
                packet.runtime_entity_id = buf.read_unsigned_var_long()?;
                packet.action_type = read_action_type(buf, version)?;
                packet.hotbar_slot = buf.read_var_int()?;
                if version >= 2225 {
                    packet.hand = U8::read(buf, version)?;
                }
                packet.item_in_hand = StackSince::<1001>::read(buf, version)?;
                packet.player_position = Wire::read(buf, version)?;
                packet.click_position = Wire::read(buf, version)?;
            }
            InventoryTransactionType::ItemRelease => {
                packet.action_type = read_action_type(buf, version)?;
                packet.hotbar_slot = buf.read_var_int()?;
                packet.item_in_hand = StackSince::<1001>::read(buf, version)?;
                packet.head_position = Wire::read(buf, version)?;
                if version >= 2225 {
                    packet.hand = U8::read(buf, version)?;
                }
            }
        }
        Ok(packet)
    }
}
