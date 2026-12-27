//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ItemStackResponsePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ItemStackResponsePacket.java

use crate::wire::prelude::*;
use bytes::{BufMut, Bytes, BytesMut};

use crate::types::{ContainerSlotType, FullContainerName, ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{Codec, Own, TwiceOpt, VarInt, U8};

wire_enum! {
    /// What became of a request. Everything but `Ok` is a reason why it failed.
    pub enum ItemStackResponseStatus {
        Ok = 0,
        Error = 1,
        InvalidRequestActionType = 2,
        ActionRequestNotAllowed = 3,
        ScreenHandlerEndRequestFailed = 4,
        ItemRequestActionHandlerCommitFailed = 5,
        InvalidRequestCraftActionType = 6,
        InvalidCraftRequest = 7,
        InvalidCraftRequestScreen = 8,
        InvalidCraftResult = 9,
        InvalidCraftResultIndex = 10,
        InvalidCraftResultItem = 11,
        InvalidItemNetId = 12,
        MissingCreatedOutputContainer = 13,
        FailedToSetCreatedItemOutputSlot = 14,
        RequestAlreadyInProgress = 15,
        FailedToInitSparseContainer = 16,
        ResultTransferFailed = 17,
        ExpectedItemSlotNotFullyConsumed = 18,
        ExpectedAnywhereItemNotFullyConsumed = 19,
        ItemAlreadyConsumedFromSlot = 20,
        ConsumedTooMuchFromSlot = 21,
        MismatchSlotExpectedConsumedItem = 22,
        MismatchSlotExpectedConsumedItemNetIdVariant = 23,
        FailedToMatchExpectedSlotConsumedItem = 24,
        FailedToMatchExpectedAllowedAnywhereConsumedItem = 25,
        ConsumedItemOutOfAllowedSlotRange = 26,
        ConsumedItemNotAllowed = 27,
        PlayerNotInCreativeMode = 28,
        InvalidExperimentalRecipeRequest = 29,
        FailedToCraftCreative = 30,
        FailedToGetLevelRecipe = 31,
        FailedToFindRecipeByNetId = 32,
        MismatchedCraftingSize = 33,
        MissingInputSparseContainer = 34,
        MismatchedRecipeForInputGridItems = 35,
        EmptyCraftResults = 36,
        FailedToEnchant = 37,
        MissingInputItem = 38,
        InsufficientPlayerLevelToEnchant = 39,
        MissingMaterialItem = 40,
        MissingActor = 41,
        UnknownPrimaryEffect = 42,
        PrimaryEffectOutOfRange = 43,
        PrimaryEffectUnavailable = 44,
        SecondaryEffectOutOfRange = 45,
        SecondaryEffectUnavailable = 46,
        DstContainerEqualToCreatedOutputContainer = 47,
        DstContainerAndSlotEqualToSrcContainerAndSlot = 48,
        FailedToValidateSrcSlot = 49,
        FailedToValidateDstSlot = 50,
        InvalidAdjustedAmount = 51,
        InvalidItemSetType = 52,
        InvalidTransferAmount = 53,
        CannotSwapItem = 54,
        CannotPlaceItem = 55,
        UnhandledItemSetType = 56,
        InvalidRemovedAmount = 57,
        InvalidRegion = 58,
        CannotDropItem = 59,
        CannotDestroyItem = 60,
        InvalidSourceContainer = 61,
        ItemNotConsumed = 62,
        InvalidNumCrafts = 63,
        InvalidCraftResultStackSize = 64,
        CannotRemoveItem = 65,
        CannotConsumeItem = 66,
        ScreenStackError = 67,
    }
}

/// A slot after the request
#[derive(Debug, Clone, Default)]
pub struct ItemStackResponseSlot {
    pub slot: u8,
    pub hotbar_slot: u8,
    pub count: u8,
    pub stack_network_id: i32,
    pub custom_name: String,
    pub filtered_custom_name: Option<String>,
    pub durability_correction: i32,
}

impl ItemStackResponseSlot {
    pub fn new(slot: u8, hotbar_slot: u8, count: u8, stack_network_id: i32) -> Self {
        Self {
            slot,
            hotbar_slot,
            count,
            stack_network_id,
            filtered_custom_name: Some(String::new()),
            ..Self::default()
        }
    }
}

/// `writeItemEntry`
impl Wire for ItemStackResponseSlot {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        buf.put_slice(&[self.slot, self.hotbar_slot, self.count]);
        if version >= 2168 {
            let id = (self.stack_network_id > 0).then_some(self.stack_network_id);
            <TwiceOpt<VarInt> as Codec<_>>::write(&id, buf, version)?;
        } else {
            buf.write_var_int(self.stack_network_id);
        }
        buf.write_string(&self.custom_name);
        if version >= 2168 {
            self.filtered_custom_name.write(buf, version)?;
        } else {
            buf.write_string(self.filtered_custom_name.as_deref().unwrap_or_default());
        }
        buf.write_var_int(self.durability_correction);
        Ok(())
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        Ok(Self {
            slot: buf.read_u8()?,
            hotbar_slot: buf.read_u8()?,
            count: buf.read_u8()?,
            stack_network_id: if version >= 2168 {
                <TwiceOpt<VarInt> as Codec<Option<i32>>>::read(buf, version)?.unwrap_or(0)
            } else {
                buf.read_var_int()?
            },
            custom_name: buf.read_string()?,
            filtered_custom_name: if version >= 2168 { Wire::read(buf, version)? } else { Some(buf.read_string()?) },
            durability_correction: buf.read_var_int()?,
        })
    }
}

/// The changed slots of a container
#[derive(Wire, Debug, Clone, Default)]
pub struct ItemStackResponseContainer {
    pub container: FullContainerName,
    pub items: Vec<ItemStackResponseSlot>,
}

impl ItemStackResponseContainer {
    pub fn new(container: ContainerSlotType, items: Vec<ItemStackResponseSlot>) -> Self {
        Self::with_full_name(FullContainerName::new(container), items)
    }

    pub fn with_full_name(container: FullContainerName, items: Vec<ItemStackResponseSlot>) -> Self {
        Self { container, items }
    }
}

/// The answer to one request
#[derive(Debug, Clone, Default)]
pub struct ItemStackResponse {
    pub result: ItemStackResponseStatus,
    pub request_id: i32,
    pub containers: Vec<ItemStackResponseContainer>,
}

impl ItemStackResponse {
    pub fn success(request_id: i32, containers: Vec<ItemStackResponseContainer>) -> Self {
        Self { result: ItemStackResponseStatus::Ok, request_id, containers }
    }

    pub fn error(request_id: i32) -> Self {
        Self { result: ItemStackResponseStatus::Error, request_id, containers: Vec::new() }
    }
}

impl Wire for ItemStackResponse {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        U8::write(&self.result, buf, version)?;
        buf.write_var_int(self.request_id);
        if version >= 2168 {
            let containers = (!self.containers.is_empty()).then(|| self.containers.clone());
            return <TwiceOpt<Own> as Codec<_>>::write(&containers, buf, version);
        }
        if self.result == ItemStackResponseStatus::Ok {
            self.containers.write(buf, version)
        } else {
            Ok(())
        }
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let result = U8::read(buf, version)?;
        let request_id = buf.read_var_int()?;
        let containers = if version >= 2168 {
            <TwiceOpt<Own> as Codec<Option<_>>>::read(buf, version)?.unwrap_or_default()
        } else if result == ItemStackResponseStatus::Ok {
            Wire::read(buf, version)?
        } else {
            Vec::new()
        };
        Ok(Self { result, request_id, containers })
    }
}

/// The answers to an [`ItemStackRequestPacket`](super::ItemStackRequestPacket)
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 148, internal = true)]
pub struct ItemStackResponsePacket {
    pub entries: Vec<ItemStackResponse>,
}

impl ItemStackResponsePacket {
    pub fn with_entries(entries: Vec<ItemStackResponse>) -> Self {
        Self { entries }
    }
}
