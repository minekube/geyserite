//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ItemStackRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ItemStackRequestPacket.java

use crate::wire::prelude::*;
use bytes::{BufMut, Bytes, BytesMut};

use super::item_descriptor::{ItemDescriptorWithCount, RequestIngredient};
use crate::types::{
    ContainerSlotType, FullContainerName, ItemData, ProtocolError, ProtocolResult, VarIntRead, VarIntWrite,
};
use crate::wire::{
    check_len, limits, read_entries, read_len, write_list, Codec, I32Le, ItemInstance, VarInt, VarUint, WireInt, U8,
};

wire_enum! {
    /// Where a text comes from that the client has to filter. The ids are the ones of
    /// `TEXT_PROCESSING_ORIGINS`, not the order of the Java enum.
    pub enum TextProcessingEventOrigin {
        ServerChatPublic = 0,
        ServerChatWhisper = 1,
        SignText = 2,
        AnvilText = 3,
        BookAndQuillText = 4,
        CommandBlockText = 5,
        BlockEntityDataText = 6,
        JoinEventText = 7,
        LeaveEventText = 8,
        SlashCommandText = 9,
        CartographyText = 10,
        KickCommand = 11,
        TitleCommand = 12,
        SummonCommand = 13,
        ServerForm = 14,
    }
}

/// What a request asks for, without its parameters. The numbers are `ItemStackRequestActionType.ordinal()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ItemStackRequestActionType {
    Take = 0,
    Place = 1,
    Swap = 2,
    Drop = 3,
    Destroy = 4,
    Consume = 5,
    Create = 6,
    PlaceInItemContainer = 7,
    TakeFromItemContainer = 8,
    LabTableCombine = 9,
    BeaconPayment = 10,
    MineBlock = 11,
    CraftRecipe = 12,
    CraftRecipeAuto = 13,
    CraftCreative = 14,
    CraftRecipeOptional = 15,
    CraftRepairAndDisenchant = 16,
    CraftLoom = 17,
    CraftDiscPress = 18,
    CraftNonImplementedDeprecated = 19,
    CraftResultsDeprecated = 20,
}

impl ItemStackRequestActionType {
    /// `ITEM_STACK_REQUEST_TYPES`: the actions a version knows, in the order of their ids.
    fn known(version: i32) -> impl Iterator<Item = u32> {
        (0..=Self::CraftResultsDeprecated as u32).filter(move |action| match action {
            7 | 8 => version < 2168,
            18 => version >= 2225,
            _ => true,
        })
    }
}

/// The id of an action in its version. Since 2168 the ordinal follows.
struct ActionId;
impl Codec<u32> for ActionId {
    fn write(ordinal: &u32, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        let id = ItemStackRequestActionType::known(version).position(|action| action == *ordinal).ok_or_else(|| {
            ProtocolError::SerializeError(format!("{version} has no item stack request action {ordinal}"))
        })?;
        buf.put_u8(id as u8);
        if version >= 2168 {
            buf.put_u8(*ordinal as u8);
        }
        Ok(())
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<u32> {
        let id: u32 = if version >= 2168 { VarUint::read(buf, version)? } else { U8::read(buf, version)? };
        let ordinal = ItemStackRequestActionType::known(version)
            .nth(id as usize)
            .ok_or(ProtocolError::InvalidEnumValue(id as i32))?;
        if version >= 2168 {
            buf.read_u8()?;
        }
        Ok(ordinal)
    }
}

/// Net ids and grindstone recipes: an int since 2168
struct IntSince2168<C>(std::marker::PhantomData<C>);
impl<T: WireInt, C: Codec<T>> Codec<T> for IntSince2168<C> {
    fn write(value: &T, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= 2168 {
            I32Le::write(value, buf, version)
        } else {
            C::write(value, buf, version)
        }
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<T> {
        if version >= 2168 {
            I32Le::read(buf, version)
        } else {
            C::read(buf, version)
        }
    }
}

/// An item that a client says it has crafted. Since 2168 it is named by its identifier.
#[derive(Debug, Clone, Default)]
pub struct CraftResultItem {
    /// Everything of the stack. The runtime id is only known before 2168.
    pub item: ItemData,
    /// Since 2168, nothing for air
    pub identifier: Option<String>,
}

/// `writeItemStackRequestNetworkItemInstanceDescriptor`, `writeItemInstance` before
impl Wire for CraftResultItem {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version < 2168 {
            return ItemInstance::write(&self.item, buf, version);
        }
        let descriptor = self.identifier.is_some() as u8;
        buf.put_slice(&[descriptor, descriptor]);
        if let Some(identifier) = &self.identifier {
            buf.write_string(identifier);
            buf.write_var_int(self.item.damage);
        }
        buf.put_u16_le(self.item.count);
        if self.identifier.is_none() {
            buf.put_slice(&[0, 0]);
            return Ok(());
        }
        buf.write_unsigned_var_int(self.item.block_runtime_id as u32);
        self.item.write_user_data(buf)
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        if version < 2168 {
            return Ok(Self { item: ItemInstance::read(buf, version)?, identifier: None });
        }
        let descriptor = check_len(buf.read_unsigned_var_int()? as usize, 5)?;
        buf.read_u8()?;
        let mut result = Self::default();
        if descriptor != 0 {
            result.identifier = Some(buf.read_string()?);
            result.item.damage = buf.read_var_int()?;
        }
        result.item.count = buf.read_u16_le()?;
        result.item.block_runtime_id = buf.read_unsigned_var_int()? as i32;
        result.item.read_user_data(buf)?;
        Ok(result)
    }
}

/// A slot of a request, and the net id that the client expects there
#[derive(Debug, Clone, Default)]
pub struct ItemStackRequestSlotData {
    pub container: ContainerSlotType,
    pub slot: u8,
    pub stack_network_id: i32,
    /// The container with its number, if it is a bundle
    pub container_name: Option<FullContainerName>,
}

impl ItemStackRequestSlotData {
    pub fn new(container: ContainerSlotType, slot: u8, stack_network_id: i32) -> Self {
        Self { container, slot, stack_network_id, container_name: None }
    }

    pub fn with_container_name(name: FullContainerName, slot: u8, stack_network_id: i32) -> Self {
        Self { container: name.container, slot, stack_network_id, container_name: Some(name) }
    }
}

/// `writeStackRequestSlotInfo`
impl Wire for ItemStackRequestSlotData {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        match &self.container_name {
            Some(name) => name.write(buf, version)?,
            None => FullContainerName::new(self.container).write(buf, version)?,
        }
        buf.put_u8(self.slot);
        IntSince2168::<VarInt>::write(&self.stack_network_id, buf, version)
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let name = FullContainerName::read(buf, version)?;
        let slot = buf.read_u8()?;
        Ok(Self::with_container_name(name, slot, IntSince2168::<VarInt>::read(buf, version)?))
    }
}

/// How often the client crafts, and what it takes for it
#[derive(Debug, Clone, Default)]
pub struct AutoCraft {
    pub number_of_requested_crafts: u8,
    /// The same number again, in the versions before 2168
    pub times_crafted: u8,
    pub ingredients: Vec<ItemDescriptorWithCount>,
}

impl Wire for AutoCraft {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        buf.put_u8(self.number_of_requested_crafts);
        if version >= 2168 {
            return write_list(buf, &self.ingredients, |buf, entry| RequestIngredient::write(entry, buf, version));
        }
        buf.put_u8(self.times_crafted);
        buf.put_u8(self.ingredients.len() as u8);
        self.ingredients.iter().try_for_each(|entry| entry.write(buf, version))
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let number_of_requested_crafts = buf.read_u8()?;
        if version >= 2168 {
            let len = read_len(buf, limits::LIST)?;
            let ingredients = read_entries(buf, len, |buf| RequestIngredient::read(buf, version))?;
            return Ok(Self { number_of_requested_crafts, times_crafted: number_of_requested_crafts, ingredients });
        }
        let times_crafted = buf.read_u8()?;
        // Cloudburst writes this length twice, but reads it once, like the game.
        let len = check_len(buf.read_u8()? as usize, limits::LIST)?;
        let ingredients = read_entries(buf, len, |buf| Wire::read(buf, version))?;
        Ok(Self { number_of_requested_crafts, times_crafted, ingredients })
    }
}

/// One step of a request
#[derive(Wire, Debug, Clone)]
#[tag(ActionId)]
pub enum ItemStackRequestAction {
    #[id(0)]
    Take { count: u8, source: ItemStackRequestSlotData, destination: ItemStackRequestSlotData },
    #[id(1)]
    Place { count: u8, source: ItemStackRequestSlotData, destination: ItemStackRequestSlotData },
    #[id(2)]
    Swap { source: ItemStackRequestSlotData, destination: ItemStackRequestSlotData },
    #[id(3)]
    Drop { count: u8, source: ItemStackRequestSlotData, randomly: bool },
    #[id(4)]
    Destroy { count: u8, source: ItemStackRequestSlotData },
    #[id(5)]
    Consume { count: u8, source: ItemStackRequestSlotData },
    #[id(6)]
    Create { slot: u8 },
    #[id(7)]
    PlaceInItemContainer { count: u8, source: ItemStackRequestSlotData, destination: ItemStackRequestSlotData },
    #[id(8)]
    TakeFromItemContainer { count: u8, source: ItemStackRequestSlotData, destination: ItemStackRequestSlotData },
    #[id(9)]
    LabTableCombine,
    #[id(10)]
    BeaconPayment { primary_effect: i32, secondary_effect: i32 },
    #[id(11)]
    MineBlock {
        hotbar_slot: i32,
        predicted_durability: i32,
        #[wire(IntSince2168<VarInt>)]
        stack_network_id: i32,
    },
    #[id(12)]
    CraftRecipe {
        #[wire(VarUint)]
        recipe_network_id: u32,
        number_of_requested_crafts: u8,
    },
    #[id(13)]
    CraftRecipeAuto {
        #[wire(VarUint)]
        recipe_network_id: u32,
        craft: AutoCraft,
    },
    #[id(14)]
    CraftCreative {
        #[wire(VarUint)]
        creative_item_network_id: u32,
        number_of_requested_crafts: u8,
    },
    /// Anvil and cartography table
    #[id(15)]
    CraftRecipeOptional {
        #[wire(VarUint)]
        recipe_network_id: u32,
        #[wire(I32Le)]
        filtered_string_index: i32,
    },
    /// Grindstone
    #[id(16)]
    CraftRepairAndDisenchant {
        #[wire(IntSince2168<VarUint>)]
        recipe_network_id: u32,
        number_of_requested_crafts: u8,
        repair_cost: i32,
    },
    #[id(17)]
    CraftLoom { pattern_id: String, times_crafted: u8 },
    #[id(18)]
    CraftDiscPress { track_sound_event_id: String, num_crafts: u8 },
    #[id(19)]
    CraftNonImplementedDeprecated,
    #[id(20)]
    CraftResultsDeprecated {
        #[wire(List<Own, { limits::CRAFT_RESULTS }>)]
        result_items: Vec<CraftResultItem>,
        times_crafted: u8,
    },
}

/// The changes to the inventory that a client wants to make at once
#[derive(Debug, Clone, Default)]
pub struct ItemStackRequest {
    pub request_id: i32,
    pub actions: Vec<ItemStackRequestAction>,
    /// The texts that were typed, for example the name in an anvil
    pub filter_strings: Vec<String>,
    pub text_processing_event_origin: Option<TextProcessingEventOrigin>,
}

impl ItemStackRequest {
    pub fn new(request_id: i32, actions: Vec<ItemStackRequestAction>) -> Self {
        Self { request_id, actions, ..Self::default() }
    }
}

/// `writeItemStackRequest`
impl Wire for ItemStackRequest {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        buf.write_var_int(self.request_id);
        self.actions.write(buf, version)?;
        self.filter_strings.write(buf, version)?;
        buf.put_i32_le(self.text_processing_event_origin.map_or(-1, |origin| origin as i32));
        Ok(())
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let request_id = buf.read_var_int()?;
        let max = if version >= 2168 { limits::INVENTORY_ACTIONS_OR_REQUESTS } else { 32 };
        let len = read_len(buf, max)?;
        let actions = read_entries(buf, len, |buf| Wire::read(buf, version))?;
        let len = read_len(buf, limits::LIST)?;
        let max = if version >= 2168 { 1000 } else { limits::STRING };
        let filter_strings = read_entries(buf, len, |buf| buf.read_string_max(max))?;
        let text_processing_event_origin = match buf.read_i32_le()? {
            -1 => None,
            origin => Some(WireInt::from_wire(origin as i64)?),
        };
        Ok(Self { request_id, actions, filter_strings, text_processing_event_origin })
    }
}

/// The changes to its inventory that a client asks the server for
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 147, internal = true)]
pub struct ItemStackRequestPacket {
    #[wire(List<Own, { limits::INVENTORY_ACTIONS_OR_REQUESTS }>)]
    pub requests: Vec<ItemStackRequest>,
}

impl ItemStackRequestPacket {
    pub fn with_requests(requests: Vec<ItemStackRequest>) -> Self {
        Self { requests }
    }
}
