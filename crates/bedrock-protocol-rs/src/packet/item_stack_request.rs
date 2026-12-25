//! Item stack request packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ItemStackRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ItemStackRequestPacket.java
//!
//! Serializers: v407, v422, v448, v552, v557, v712
//!
//! Packet ID: 147
//!
//! Tier 2 packet: Complex polymorphic action types with extensive version changes.
//!
//! Version History:
//! - v407: Initial - requestId, actions array
//! - v422: Added filterStrings array, CRAFT_RECIPE_OPTIONAL action
//! - v448: Added timesCrafted to CRAFT_RECIPE_AUTO
//! - v552: Added textProcessingEventOrigin
//! - v557: Added ingredients to CRAFT_RECIPE_AUTO
//! - v712: FullContainerName in slot info, numberOfRequestedCrafts for recipe actions

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::packet::inventory_content::{ContainerSlotType, FullContainerName, ItemData};
use crate::packet::item_descriptor::{
    read_ingredient, read_request_ingredient_v2168, write_ingredient, write_request_ingredient_v2168,
    ItemDescriptorWithCount,
};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Text processing event origin for filter strings
///
/// Ported from: TextProcessingEventOrigin.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum TextProcessingEventOrigin {
    ServerChatPublic = 0,
    ServerChatWhisper = 1,
    SignText = 2,
    AnvilText = 3,
    BookAndQuillText = 4,
    CommandBlockText = 5,
    #[default]
    BlockEntityDataText = 6,
    JoinEventText = 7,
    LeaveEventText = 8,
    SlashCommandText = 9,
    CartographyText = 10,
    /// @deprecated since v589
    SlashCommandNonChat = 11,
    /// @deprecated since v575
    ScoreboardText = 12,
    /// @deprecated since v575
    TickingAreaText = 13,
    /// @since v589
    KickCommand = 14,
    /// @since v589
    TitleCommand = 15,
    /// @since v589
    SummonCommand = 16,
    /// @deprecated since v662
    PassThroughWithoutSift = 17,
    /// @since v662
    ServerForm = 18,
}

impl TextProcessingEventOrigin {
    pub fn from_ordinal(ordinal: i32) -> Option<Self> {
        match ordinal {
            0 => Some(Self::ServerChatPublic),
            1 => Some(Self::ServerChatWhisper),
            2 => Some(Self::SignText),
            3 => Some(Self::AnvilText),
            4 => Some(Self::BookAndQuillText),
            5 => Some(Self::CommandBlockText),
            6 => Some(Self::BlockEntityDataText),
            7 => Some(Self::JoinEventText),
            8 => Some(Self::LeaveEventText),
            9 => Some(Self::SlashCommandText),
            10 => Some(Self::CartographyText),
            11 => Some(Self::SlashCommandNonChat),
            12 => Some(Self::ScoreboardText),
            13 => Some(Self::TickingAreaText),
            14 => Some(Self::KickCommand),
            15 => Some(Self::TitleCommand),
            16 => Some(Self::SummonCommand),
            17 => Some(Self::PassThroughWithoutSift),
            18 => Some(Self::ServerForm),
            _ => None,
        }
    }

    pub fn ordinal(&self) -> i32 {
        *self as i32
    }
}

/// Item stack request action types
///
/// The discriminants are the ordinals of the Java enum, which v2168+ repeats on the wire. The number
/// that selects an action differs per version, see [`ItemStackRequestActionType::ids`].
///
/// Ported from: ItemStackRequestActionType.java
/// Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data/inventory/itemstack/request/action/ItemStackRequestActionType.java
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
    /// @since v486, @deprecated since v712, gone since v2168
    PlaceInItemContainer = 7,
    /// @since v486, @deprecated since v712, gone since v2168
    TakeFromItemContainer = 8,
    LabTableCombine = 9,
    BeaconPayment = 10,
    /// @since v428
    MineBlock = 11,
    CraftRecipe = 12,
    CraftRecipeAuto = 13,
    CraftCreative = 14,
    /// @since v422
    CraftRecipeOptional = 15,
    /// @since v471
    CraftRepairAndDisenchant = 16,
    /// @since v471
    CraftLoom = 17,
    /// @since v2225
    CraftDiscPress = 18,
    CraftNonImplementedDeprecated = 19,
    CraftResultsDeprecated = 20,
}

impl ItemStackRequestActionType {
    /// The action types of a version, in the order of their numbers.
    ///
    /// Ported from: `ITEM_STACK_REQUEST_TYPES` of Bedrock_v407, v422, v428, v471, v486, v2168 and
    /// v2225
    /// Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v2225/Bedrock_v2225.java
    fn ids(version: i32) -> impl Iterator<Item = Self> {
        use ItemStackRequestActionType::*;
        const ALL: [ItemStackRequestActionType; 21] = [
            Take, Place, Swap, Drop, Destroy, Consume, Create, PlaceInItemContainer,
            TakeFromItemContainer, LabTableCombine, BeaconPayment, MineBlock, CraftRecipe,
            CraftRecipeAuto, CraftCreative, CraftRecipeOptional, CraftRepairAndDisenchant, CraftLoom,
            CraftDiscPress, CraftNonImplementedDeprecated, CraftResultsDeprecated,
        ];
        ALL.into_iter().filter(move |action| match action {
            PlaceInItemContainer | TakeFromItemContainer => (486..2168).contains(&version),
            MineBlock => version >= 428,
            CraftRecipeOptional => version >= 422,
            CraftRepairAndDisenchant | CraftLoom => version >= 471,
            CraftDiscPress => version >= 2225,
            _ => true,
        })
    }

    pub fn from_id(id: u32, version: i32) -> Option<Self> {
        Self::ids(version).nth(id as usize)
    }

    pub fn id(&self, version: i32) -> Option<u8> {
        Self::ids(version).position(|action| action == *self).map(|id| id as u8)
    }

    pub fn ordinal(&self) -> u8 {
        *self as u8
    }
}

fn read_u8(buf: &mut Bytes) -> Result<u8, ProtocolError> {
    if !buf.has_remaining() {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_u8())
}

fn read_i32_le(buf: &mut Bytes) -> Result<i32, ProtocolError> {
    if buf.remaining() < 4 {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_i32_le())
}

/// v2168 writes network ids inside item stack requests as plain integers.
fn write_stack_network_id(buf: &mut BytesMut, id: i32, version: i32) {
    if version >= 2168 {
        buf.put_i32_le(id);
    } else {
        buf.write_var_int(id);
    }
}

fn read_stack_network_id(buf: &mut Bytes, version: i32) -> Result<i32, ProtocolError> {
    if version >= 2168 {
        read_i32_le(buf)
    } else {
        buf.read_var_int()
    }
}

/// A result the client expects from a craft (`CRAFT_RESULTS_DEPRECATED`).
#[derive(Debug, Clone, Default)]
pub struct CraftResultItem {
    /// Since v2168 without a runtime id, which this crate can't look up from the identifier.
    pub item: ItemData,
    /// Bedrock item identifier (v2168+), `None` for air
    pub identifier: Option<String>,
}

impl CraftResultItem {
    /// Ported from: `BedrockCodecHelper_v2168#writeItemStackRequestNetworkItemInstanceDescriptor`
    /// Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v2168/BedrockCodecHelper_v2168.java
    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version < 2168 {
            self.item.serialize_net_item(buf);
            return Ok(());
        }
        let descriptor_type = self.identifier.is_some() as u8;
        buf.write_unsigned_var_int(descriptor_type as u32);
        buf.put_u8(descriptor_type);
        if let Some(identifier) = &self.identifier {
            buf.write_string(identifier);
            buf.write_var_int(self.item.damage);
        }
        buf.put_u16_le(self.item.count);
        if self.identifier.is_none() {
            buf.write_unsigned_var_int(0);
            buf.write_unsigned_var_int(0);
            return Ok(());
        }
        buf.write_unsigned_var_int(self.item.block_runtime_id as u32);
        let user_data = self.item.v975_item_user_data()?;
        buf.write_unsigned_var_int(user_data.len() as u32);
        buf.extend_from_slice(&user_data);
        Ok(())
    }

    /// Ported from: `BedrockCodecHelper_v2168#readItemStackRequestNetworkItemInstanceDescriptor`
    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if version < 2168 {
            return Ok(Self { item: ItemData::deserialize_net_item(buf)?, identifier: None });
        }
        let descriptor_type = buf.read_unsigned_var_int()?;
        read_u8(buf)?; // the same type again
        let mut result = Self::default();
        if descriptor_type != 0 {
            result.identifier = Some(buf.read_string()?);
            result.item.damage = buf.read_var_int()?;
        }
        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }
        result.item.count = buf.get_u16_le();
        result.item.block_runtime_id = buf.read_unsigned_var_int()? as i32;
        let user_data_len = buf.read_unsigned_var_int()? as usize;
        if buf.remaining() < user_data_len {
            return Err(ProtocolError::BufferUnderflow);
        }
        let mut user_data = buf.split_to(user_data_len);
        if !user_data.is_empty() {
            let (nbt_data, can_place, can_break, blocking_ticks, has_blocking_ticks) =
                ItemData::read_v975_item_user_data(&mut user_data)?;
            result.item.nbt_data = nbt_data;
            result.item.can_place = can_place;
            result.item.can_break = can_break;
            result.item.blocking_ticks = blocking_ticks;
            result.item.has_blocking_ticks = has_blocking_ticks;
        }
        Ok(result)
    }
}

/// Slot data for item stack requests
///
/// Ported from: ItemStackRequestSlotData.java
#[derive(Debug, Clone, Default)]
pub struct ItemStackRequestSlotData {
    /// Container type (deprecated in v712)
    pub container: ContainerSlotType,
    /// Slot index within the container
    pub slot: u8,
    /// Stack network ID that client expects
    pub stack_network_id: i32,
    /// Full container name (v712+)
    pub container_name: Option<FullContainerName>,
}

impl ItemStackRequestSlotData {
    pub fn new(container: ContainerSlotType, slot: u8, stack_network_id: i32) -> Self {
        Self {
            container,
            slot,
            stack_network_id,
            container_name: None,
        }
    }

    pub fn with_container_name(container_name: FullContainerName, slot: u8, stack_network_id: i32) -> Self {
        Self {
            container: container_name.container,
            slot,
            stack_network_id,
            container_name: Some(container_name),
        }
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) {
        if version >= 712 {
            if let Some(ref name) = self.container_name {
                name.serialize(buf);
            } else {
                FullContainerName::new(self.container).serialize(buf);
            }
        } else {
            buf.put_u8(self.container.legacy_id(version));
        }
        buf.put_u8(self.slot);
        write_stack_network_id(buf, self.stack_network_id, version);
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let (container, container_name) = if version >= 712 {
            let name = FullContainerName::deserialize(buf)?;
            (name.container, Some(name))
        } else {
            let slot_type = ContainerSlotType::from_legacy_id(buf.get_u8(), version)
                .unwrap_or(ContainerSlotType::Unknown);
            (slot_type, None)
        };

        let slot = read_u8(buf)?;
        let stack_network_id = read_stack_network_id(buf, version)?;

        Ok(Self {
            container,
            slot,
            stack_network_id,
            container_name,
        })
    }
}

/// Item stack request actions
///
/// Each variant represents a different action type with its data.
#[derive(Debug, Clone)]
pub enum ItemStackRequestAction {
    /// Take items from one slot to another
    Take {
        count: u8,
        source: ItemStackRequestSlotData,
        destination: ItemStackRequestSlotData,
    },
    /// Place items from one slot to another
    Place {
        count: u8,
        source: ItemStackRequestSlotData,
        destination: ItemStackRequestSlotData,
    },
    /// Swap two item stacks
    Swap {
        source: ItemStackRequestSlotData,
        destination: ItemStackRequestSlotData,
    },
    /// Drop items out of inventory
    Drop {
        count: u8,
        source: ItemStackRequestSlotData,
        randomly: bool,
    },
    /// Destroy items
    Destroy {
        count: u8,
        source: ItemStackRequestSlotData,
    },
    /// Consume items
    Consume {
        count: u8,
        source: ItemStackRequestSlotData,
    },
    /// Create item (creative mode)
    Create {
        slot: u8,
    },
    /// Lab table combine (Education Edition)
    LabTableCombine,
    /// Beacon payment
    BeaconPayment {
        primary_effect: i32,
        secondary_effect: i32,
    },
    /// Mine block action
    MineBlock {
        hotbar_slot: i32,
        predicted_durability: i32,
        stack_network_id: i32,
    },
    /// Craft recipe
    CraftRecipe {
        recipe_network_id: u32,
        /// v712+
        number_of_requested_crafts: u8,
    },
    /// Auto craft recipe (shift-click)
    CraftRecipeAuto {
        recipe_network_id: u32,
        /// v448+
        times_crafted: u8,
        /// v557+
        ingredients: Vec<ItemDescriptorWithCount>,
        /// v712+
        number_of_requested_crafts: u8,
    },
    /// Craft creative item
    CraftCreative {
        creative_item_network_id: u32,
        /// v712+
        number_of_requested_crafts: u8,
    },
    /// Craft recipe optional (v422+)
    CraftRecipeOptional {
        recipe_network_id: u32,
        filtered_string_index: i32,
    },
    /// Craft repair and disenchant (grindstone)
    CraftRepairAndDisenchant {
        recipe_network_id: u32,
        /// v712+
        number_of_requested_crafts: u8,
        repair_cost: i32,
    },
    /// Craft loom pattern
    CraftLoom {
        pattern_id: String,
        /// v712+
        times_crafted: u8,
    },
    /// Non-implemented craft (deprecated)
    CraftNonImplementedDeprecated,
    /// Press a music disc (v2225+)
    CraftDiscPress {
        track_sound_event_id: String,
        num_crafts: u8,
    },
    /// Craft results deprecated
    CraftResultsDeprecated {
        result_items: Vec<CraftResultItem>,
        times_crafted: u8,
    },
    /// Place in item container (deprecated v712)
    PlaceInItemContainer {
        count: u8,
        source: ItemStackRequestSlotData,
        destination: ItemStackRequestSlotData,
    },
    /// Take from item container (deprecated v712)
    TakeFromItemContainer {
        count: u8,
        source: ItemStackRequestSlotData,
        destination: ItemStackRequestSlotData,
    },
}

impl ItemStackRequestAction {
    pub fn action_type(&self) -> ItemStackRequestActionType {
        match self {
            Self::Take { .. } => ItemStackRequestActionType::Take,
            Self::Place { .. } => ItemStackRequestActionType::Place,
            Self::Swap { .. } => ItemStackRequestActionType::Swap,
            Self::Drop { .. } => ItemStackRequestActionType::Drop,
            Self::Destroy { .. } => ItemStackRequestActionType::Destroy,
            Self::Consume { .. } => ItemStackRequestActionType::Consume,
            Self::Create { .. } => ItemStackRequestActionType::Create,
            Self::LabTableCombine => ItemStackRequestActionType::LabTableCombine,
            Self::BeaconPayment { .. } => ItemStackRequestActionType::BeaconPayment,
            Self::MineBlock { .. } => ItemStackRequestActionType::MineBlock,
            Self::CraftRecipe { .. } => ItemStackRequestActionType::CraftRecipe,
            Self::CraftRecipeAuto { .. } => ItemStackRequestActionType::CraftRecipeAuto,
            Self::CraftCreative { .. } => ItemStackRequestActionType::CraftCreative,
            Self::CraftRecipeOptional { .. } => ItemStackRequestActionType::CraftRecipeOptional,
            Self::CraftRepairAndDisenchant { .. } => ItemStackRequestActionType::CraftRepairAndDisenchant,
            Self::CraftLoom { .. } => ItemStackRequestActionType::CraftLoom,
            Self::CraftDiscPress { .. } => ItemStackRequestActionType::CraftDiscPress,
            Self::CraftNonImplementedDeprecated => ItemStackRequestActionType::CraftNonImplementedDeprecated,
            Self::CraftResultsDeprecated { .. } => ItemStackRequestActionType::CraftResultsDeprecated,
            Self::PlaceInItemContainer { .. } => ItemStackRequestActionType::PlaceInItemContainer,
            Self::TakeFromItemContainer { .. } => ItemStackRequestActionType::TakeFromItemContainer,
        }
    }

    /// Ported from: `writeRequestActionData` of BedrockCodecHelper_v407 to v2168
    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 2168 {
            buf.put_u8(self.action_type().ordinal());
        }
        match self {
            Self::Take { count, source, destination } |
            Self::Place { count, source, destination } |
            Self::PlaceInItemContainer { count, source, destination } |
            Self::TakeFromItemContainer { count, source, destination } => {
                buf.put_u8(*count);
                source.serialize(buf, version);
                destination.serialize(buf, version);
            }
            Self::Swap { source, destination } => {
                source.serialize(buf, version);
                destination.serialize(buf, version);
            }
            Self::Drop { count, source, randomly } => {
                buf.put_u8(*count);
                source.serialize(buf, version);
                buf.write_bool(*randomly);
            }
            Self::Destroy { count, source } |
            Self::Consume { count, source } => {
                buf.put_u8(*count);
                source.serialize(buf, version);
            }
            Self::Create { slot } => {
                buf.put_u8(*slot);
            }
            Self::LabTableCombine => {
                // No data
            }
            Self::BeaconPayment { primary_effect, secondary_effect } => {
                buf.write_var_int(*primary_effect);
                buf.write_var_int(*secondary_effect);
            }
            Self::MineBlock { hotbar_slot, predicted_durability, stack_network_id } => {
                buf.write_var_int(*hotbar_slot);
                buf.write_var_int(*predicted_durability);
                write_stack_network_id(buf, *stack_network_id, version);
            }
            Self::CraftRecipe { recipe_network_id, number_of_requested_crafts } => {
                buf.write_unsigned_var_int(*recipe_network_id);
                if version >= 712 {
                    buf.put_u8(*number_of_requested_crafts);
                }
            }
            Self::CraftRecipeAuto { recipe_network_id, times_crafted, ingredients, number_of_requested_crafts } => {
                buf.write_unsigned_var_int(*recipe_network_id);
                if version >= 712 {
                    buf.put_u8(*number_of_requested_crafts);
                }
                if version >= 2168 {
                    buf.write_unsigned_var_int(ingredients.len() as u32);
                    for ingredient in ingredients {
                        write_request_ingredient_v2168(buf, ingredient)?;
                    }
                    return Ok(());
                }
                if version >= 448 {
                    buf.put_u8(*times_crafted);
                }
                if version >= 557 {
                    buf.put_u8(ingredients.len() as u8);
                    for ingredient in ingredients {
                        write_ingredient(buf, ingredient, version)?;
                    }
                }
            }
            Self::CraftCreative { creative_item_network_id, number_of_requested_crafts } => {
                buf.write_unsigned_var_int(*creative_item_network_id);
                if version >= 712 {
                    buf.put_u8(*number_of_requested_crafts);
                }
            }
            Self::CraftRecipeOptional { recipe_network_id, filtered_string_index } => {
                buf.write_unsigned_var_int(*recipe_network_id);
                buf.put_i32_le(*filtered_string_index);
            }
            Self::CraftRepairAndDisenchant { recipe_network_id, number_of_requested_crafts, repair_cost } => {
                if version >= 2168 {
                    buf.put_u32_le(*recipe_network_id);
                } else {
                    buf.write_unsigned_var_int(*recipe_network_id);
                }
                if version >= 712 {
                    buf.put_u8(*number_of_requested_crafts);
                }
                buf.write_var_int(*repair_cost);
            }
            Self::CraftLoom { pattern_id, times_crafted } => {
                buf.write_string(pattern_id);
                if version >= 712 {
                    buf.put_u8(*times_crafted);
                }
            }
            Self::CraftNonImplementedDeprecated => {
                // No data
            }
            Self::CraftDiscPress { track_sound_event_id, num_crafts } => {
                buf.write_string(track_sound_event_id);
                buf.put_u8(*num_crafts);
            }
            Self::CraftResultsDeprecated { result_items, times_crafted } => {
                buf.write_unsigned_var_int(result_items.len() as u32);
                for item in result_items {
                    item.serialize(buf, version)?;
                }
                buf.put_u8(*times_crafted);
            }
        }
        Ok(())
    }

    /// Ported from: `readRequestActionData` of BedrockCodecHelper_v407 to v2168
    fn deserialize(buf: &mut Bytes, action_type: ItemStackRequestActionType, version: i32) -> Result<Self, ProtocolError> {
        if version >= 2168 {
            read_u8(buf)?; // the type again, as its ordinal
        }
        Ok(match action_type {
            ItemStackRequestActionType::Take => {
                Self::Take {
                    count: buf.get_u8(),
                    source: ItemStackRequestSlotData::deserialize(buf, version)?,
                    destination: ItemStackRequestSlotData::deserialize(buf, version)?,
                }
            }
            ItemStackRequestActionType::Place => {
                Self::Place {
                    count: buf.get_u8(),
                    source: ItemStackRequestSlotData::deserialize(buf, version)?,
                    destination: ItemStackRequestSlotData::deserialize(buf, version)?,
                }
            }
            ItemStackRequestActionType::Swap => {
                Self::Swap {
                    source: ItemStackRequestSlotData::deserialize(buf, version)?,
                    destination: ItemStackRequestSlotData::deserialize(buf, version)?,
                }
            }
            ItemStackRequestActionType::Drop => {
                Self::Drop {
                    count: buf.get_u8(),
                    source: ItemStackRequestSlotData::deserialize(buf, version)?,
                    randomly: buf.read_bool()?,
                }
            }
            ItemStackRequestActionType::Destroy => {
                Self::Destroy {
                    count: buf.get_u8(),
                    source: ItemStackRequestSlotData::deserialize(buf, version)?,
                }
            }
            ItemStackRequestActionType::Consume => {
                Self::Consume {
                    count: buf.get_u8(),
                    source: ItemStackRequestSlotData::deserialize(buf, version)?,
                }
            }
            ItemStackRequestActionType::Create => {
                Self::Create {
                    slot: buf.get_u8(),
                }
            }
            ItemStackRequestActionType::LabTableCombine => {
                Self::LabTableCombine
            }
            ItemStackRequestActionType::BeaconPayment => {
                Self::BeaconPayment {
                    primary_effect: buf.read_var_int()?,
                    secondary_effect: buf.read_var_int()?,
                }
            }
            ItemStackRequestActionType::MineBlock => {
                Self::MineBlock {
                    hotbar_slot: buf.read_var_int()?,
                    predicted_durability: buf.read_var_int()?,
                    stack_network_id: read_stack_network_id(buf, version)?,
                }
            }
            ItemStackRequestActionType::CraftRecipe => {
                let recipe_network_id = buf.read_unsigned_var_int()?;
                let number_of_requested_crafts = if version >= 712 {
                    buf.get_u8()
                } else {
                    0
                };
                Self::CraftRecipe {
                    recipe_network_id,
                    number_of_requested_crafts,
                }
            }
            ItemStackRequestActionType::CraftRecipeAuto => {
                let recipe_network_id = buf.read_unsigned_var_int()?;
                let number_of_requested_crafts = if version >= 712 {
                    buf.get_u8()
                } else {
                    0
                };
                let times_crafted = if version >= 2168 {
                    number_of_requested_crafts
                } else if version >= 448 {
                    buf.get_u8()
                } else {
                    0
                };
                let mut ingredients = Vec::new();
                if version >= 2168 {
                    for _ in 0..buf.read_unsigned_var_int()? {
                        ingredients.push(read_request_ingredient_v2168(buf)?);
                    }
                } else if version >= 557 {
                    for _ in 0..read_u8(buf)? {
                        ingredients.push(read_ingredient(buf, version)?);
                    }
                }
                Self::CraftRecipeAuto {
                    recipe_network_id,
                    times_crafted,
                    ingredients,
                    number_of_requested_crafts,
                }
            }
            ItemStackRequestActionType::CraftCreative => {
                let creative_item_network_id = buf.read_unsigned_var_int()?;
                let number_of_requested_crafts = if version >= 712 {
                    buf.get_u8()
                } else {
                    0
                };
                Self::CraftCreative {
                    creative_item_network_id,
                    number_of_requested_crafts,
                }
            }
            ItemStackRequestActionType::CraftRecipeOptional => {
                Self::CraftRecipeOptional {
                    recipe_network_id: buf.read_unsigned_var_int()?,
                    filtered_string_index: buf.get_i32_le(),
                }
            }
            ItemStackRequestActionType::CraftRepairAndDisenchant => {
                let recipe_network_id = if version >= 2168 {
                    read_i32_le(buf)? as u32
                } else {
                    buf.read_unsigned_var_int()?
                };
                let number_of_requested_crafts = if version >= 712 {
                    buf.get_u8()
                } else {
                    0
                };
                let repair_cost = buf.read_var_int()?;
                Self::CraftRepairAndDisenchant {
                    recipe_network_id,
                    number_of_requested_crafts,
                    repair_cost,
                }
            }
            ItemStackRequestActionType::CraftLoom => {
                let pattern_id = buf.read_string()?;
                let times_crafted = if version >= 712 {
                    buf.get_u8()
                } else {
                    0
                };
                Self::CraftLoom {
                    pattern_id,
                    times_crafted,
                }
            }
            ItemStackRequestActionType::CraftNonImplementedDeprecated => {
                Self::CraftNonImplementedDeprecated
            }
            ItemStackRequestActionType::CraftDiscPress => {
                Self::CraftDiscPress {
                    track_sound_event_id: buf.read_string()?,
                    num_crafts: read_u8(buf)?,
                }
            }
            ItemStackRequestActionType::CraftResultsDeprecated => {
                let mut result_items = Vec::new();
                for _ in 0..buf.read_unsigned_var_int()? {
                    result_items.push(CraftResultItem::deserialize(buf, version)?);
                }
                let times_crafted = buf.get_u8();
                Self::CraftResultsDeprecated {
                    result_items,
                    times_crafted,
                }
            }
            ItemStackRequestActionType::PlaceInItemContainer => {
                Self::PlaceInItemContainer {
                    count: buf.get_u8(),
                    source: ItemStackRequestSlotData::deserialize(buf, version)?,
                    destination: ItemStackRequestSlotData::deserialize(buf, version)?,
                }
            }
            ItemStackRequestActionType::TakeFromItemContainer => {
                Self::TakeFromItemContainer {
                    count: buf.get_u8(),
                    source: ItemStackRequestSlotData::deserialize(buf, version)?,
                    destination: ItemStackRequestSlotData::deserialize(buf, version)?,
                }
            }
        })
    }
}

/// `EncodingSettings.SERVER.maxInventoryActionsOrRequests()`
const MAX_ACTIONS: usize = 100;

/// A single item stack request
///
/// Ported from: ItemStackRequest.java
#[derive(Debug, Clone, Default)]
pub struct ItemStackRequest {
    /// Unique request ID
    pub request_id: i32,
    /// Actions to perform
    pub actions: Vec<ItemStackRequestAction>,
    /// Filter strings for text filtering (v422+)
    pub filter_strings: Vec<String>,
    /// Text processing event origin (v552+)
    pub text_processing_event_origin: Option<TextProcessingEventOrigin>,
}

impl ItemStackRequest {
    pub fn new(request_id: i32, actions: Vec<ItemStackRequestAction>) -> Self {
        Self {
            request_id,
            actions,
            filter_strings: Vec::new(),
            text_processing_event_origin: None,
        }
    }

    pub fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_var_int(self.request_id);

        // Actions
        buf.write_unsigned_var_int(self.actions.len() as u32);
        for action in &self.actions {
            let action_type = action.action_type();
            buf.put_u8(action_type.id(version).ok_or_else(|| {
                ProtocolError::SerializeError(format!("{action_type:?} doesn't exist in v{version}"))
            })?);
            action.serialize(buf, version)?;
        }

        // Filter strings (v422+)
        if version >= 422 {
            buf.write_unsigned_var_int(self.filter_strings.len() as u32);
            for s in &self.filter_strings {
                buf.write_string(s);
            }
        }

        // Text processing event origin (v552+)
        if version >= 552 {
            match self.text_processing_event_origin {
                Some(origin) => buf.put_i32_le(origin.ordinal()),
                None => buf.put_i32_le(-1),
            }
        }

        Ok(())
    }

    pub fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let request_id = buf.read_var_int()?;

        // Actions
        let action_count = buf.read_unsigned_var_int()? as usize;
        if action_count > MAX_ACTIONS {
            return Err(ProtocolError::DeserializeError(format!(
                "tried to read {action_count} item stack request actions but maximum is {MAX_ACTIONS}"
            )));
        }
        let mut actions = Vec::with_capacity(action_count);
        for _ in 0..action_count {
            // A byte before v2168, but no version has an id that needs a second VarInt byte.
            let action_type_id = buf.read_unsigned_var_int()?;
            let action_type = ItemStackRequestActionType::from_id(action_type_id, version)
                .ok_or(ProtocolError::InvalidEnumValue(action_type_id as i32))?;
            actions.push(ItemStackRequestAction::deserialize(buf, action_type, version)?);
        }

        // Filter strings (v422+)
        let filter_strings = if version >= 422 {
            let count = buf.read_unsigned_var_int()? as usize;
            let mut strings = Vec::with_capacity(count);
            for _ in 0..count {
                strings.push(buf.read_string()?);
            }
            strings
        } else {
            Vec::new()
        };

        // Text processing event origin (v552+)
        let text_processing_event_origin = if version >= 552 {
            let val = read_i32_le(buf)?;
            if val == -1 {
                None
            } else {
                TextProcessingEventOrigin::from_ordinal(val)
            }
        } else {
            None
        };

        Ok(Self {
            request_id,
            actions,
            filter_strings,
            text_processing_event_origin,
        })
    }
}

/// Packet ID: 147
///
/// Sent by the client to request inventory item transactions.
///
/// ## Version History
/// - v407: Initial version
/// - v422: Added filterStrings, CRAFT_RECIPE_OPTIONAL action
/// - v448: Added timesCrafted to CRAFT_RECIPE_AUTO
/// - v552: Added textProcessingEventOrigin
/// - v557: Added ingredients to CRAFT_RECIPE_AUTO
/// - v712: FullContainerName in slot info, numberOfRequestedCrafts for recipe actions
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ItemStackRequestPacket.java
#[derive(Debug, Clone, Default)]
pub struct ItemStackRequestPacket {
    /// List of item stack requests
    pub requests: Vec<ItemStackRequest>,
}

impl ItemStackRequestPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 147;

    /// Create a new empty ItemStackRequestPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with requests
    pub fn with_requests(requests: Vec<ItemStackRequest>) -> Self {
        Self { requests }
    }
}

impl BedrockPacket for ItemStackRequestPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for ItemStackRequestPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_int(self.requests.len() as u32);
        for request in &self.requests {
            request.serialize(buf, version)?;
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let count = buf.read_unsigned_var_int()? as usize;
        let mut requests = Vec::with_capacity(count);
        for _ in 0..count {
            requests.push(ItemStackRequest::deserialize(buf, version)?);
        }
        Ok(Self { requests })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_action_type_roundtrip() {
        for (version, count) in [(407, 14), (422, 15), (428, 16), (471, 18), (486, 20), (712, 20), (2168, 18), (2225, 19)] {
            for id in 0..count {
                let action_type = ItemStackRequestActionType::from_id(id as u32, version).unwrap();
                assert_eq!(action_type.id(version), Some(id));
            }
            assert_eq!(ItemStackRequestActionType::from_id(count as u32, version), None, "v{version}");
        }
    }

    #[test]
    fn test_action_type_ids_per_version() {
        use ItemStackRequestActionType::*;
        // Bedrock_v486 shifts everything from 7 on by two, Bedrock_v2168 builds the map anew.
        for (action, v898, v2168, v2225) in [
            (LabTableCombine, 9, 7, 7),
            (MineBlock, 11, 9, 9),
            (CraftRecipe, 12, 10, 10),
            (CraftCreative, 14, 12, 12),
            (CraftNonImplementedDeprecated, 18, 16, 17),
            (CraftResultsDeprecated, 19, 17, 18),
        ] {
            assert_eq!(action.id(898), Some(v898));
            assert_eq!(action.id(2168), Some(v2168));
            assert_eq!(action.id(2225), Some(v2225));
        }
        assert_eq!(CraftDiscPress.id(2225), Some(16));
        assert_eq!(CraftDiscPress.id(2193), None);
    }

    #[test]
    fn test_v2168_mine_block_exact_bytes() {
        // request -1 with one MINE_BLOCK: id 9, ordinal 11, slot 2, durability 0, net id 300 as int
        let bytes = [1u8, 1, 1, 9, 11, 4, 0, 44, 1, 0, 0, 0, 255, 255, 255, 255];
        let mut read_buf = Bytes::copy_from_slice(&bytes);
        let packet = ItemStackRequestPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());
        assert!(matches!(
            packet.requests[0].actions[0],
            ItemStackRequestAction::MineBlock { hotbar_slot: 2, predicted_durability: 0, stack_network_id: 300 }
        ));
        let mut written = BytesMut::new();
        packet.serialize(&mut written, 2168).unwrap();
        assert_eq!(&written[..], &bytes);
    }

    #[test]
    fn test_v2168_creative_craft_and_auto_craft() {
        let stone = CraftResultItem {
            item: ItemData { count: 64, block_runtime_id: 2532, ..Default::default() },
            identifier: Some("minecraft:stone".into()),
        };
        let request = ItemStackRequest::new(-5, vec![
            ItemStackRequestAction::CraftCreative { creative_item_network_id: 8, number_of_requested_crafts: 1 },
            ItemStackRequestAction::CraftResultsDeprecated { result_items: vec![stone, CraftResultItem::default()], times_crafted: 1 },
            ItemStackRequestAction::CraftRecipeAuto {
                recipe_network_id: 700,
                times_crafted: 2,
                ingredients: vec![
                    ItemDescriptorWithCount::default_item_with_identifier(0, 32767, "minecraft:stick", 2),
                    ItemDescriptorWithCount::item_tag("minecraft:planks", 1),
                    ItemDescriptorWithCount::empty(),
                ],
                number_of_requested_crafts: 2,
            },
            ItemStackRequestAction::Take {
                count: 64,
                source: ItemStackRequestSlotData::new(ContainerSlotType::CreatedOutput, 50, -5),
                destination: ItemStackRequestSlotData::new(ContainerSlotType::Hotbar, 0, 0),
            },
        ]);
        let mut buf = BytesMut::new();
        request.serialize(&mut buf, 2168).unwrap();
        let bytes = buf.freeze();
        let mut read_buf = bytes.clone();
        let decoded = ItemStackRequest::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());
        assert_eq!(decoded.actions.len(), 4);
        let ItemStackRequestAction::CraftResultsDeprecated { result_items, .. } = &decoded.actions[1] else { panic!() };
        assert_eq!(result_items[0].identifier.as_deref(), Some("minecraft:stone"));
        assert_eq!(result_items[0].item.block_runtime_id, 2532);
        assert_eq!(result_items[1].identifier, None);
        let ItemStackRequestAction::CraftRecipeAuto { ingredients, .. } = &decoded.actions[2] else { panic!() };
        assert_eq!(ingredients.len(), 3);
        assert_eq!(ingredients[1], ItemDescriptorWithCount::item_tag("minecraft:planks", 1));
        let mut again = BytesMut::new();
        decoded.serialize(&mut again, 2168).unwrap();
        assert_eq!(again.freeze(), bytes);
    }

    #[test]
    fn test_text_processing_origin_roundtrip() {
        for ordinal in 0..=18i32 {
            if let Some(origin) = TextProcessingEventOrigin::from_ordinal(ordinal) {
                assert_eq!(origin.ordinal(), ordinal);
            }
        }
    }

    #[test]
    fn test_roundtrip_v407_simple() {
        let packet = ItemStackRequestPacket::with_requests(vec![
            ItemStackRequest::new(1, vec![
                ItemStackRequestAction::Take {
                    count: 32,
                    source: ItemStackRequestSlotData::new(ContainerSlotType::Inventory, 5, 100),
                    destination: ItemStackRequestSlotData::new(ContainerSlotType::Hotbar, 0, 0),
                },
            ]),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackRequestPacket::deserialize(&mut read_buf, 407).unwrap();

        assert_eq!(decoded.requests.len(), 1);
        assert_eq!(decoded.requests[0].request_id, 1);
        assert_eq!(decoded.requests[0].actions.len(), 1);
        match &decoded.requests[0].actions[0] {
            ItemStackRequestAction::Take { count, source, destination } => {
                assert_eq!(*count, 32);
                assert_eq!(source.container, ContainerSlotType::Inventory);
                assert_eq!(source.slot, 5);
                assert_eq!(destination.container, ContainerSlotType::Hotbar);
            }
            _ => panic!("Wrong action type"),
        }
    }

    #[test]
    fn test_roundtrip_v407_swap() {
        let packet = ItemStackRequestPacket::with_requests(vec![
            ItemStackRequest::new(2, vec![
                ItemStackRequestAction::Swap {
                    source: ItemStackRequestSlotData::new(ContainerSlotType::Cursor, 0, 50),
                    destination: ItemStackRequestSlotData::new(ContainerSlotType::Inventory, 10, 51),
                },
            ]),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackRequestPacket::deserialize(&mut read_buf, 407).unwrap();

        assert_eq!(decoded.requests[0].actions.len(), 1);
        match &decoded.requests[0].actions[0] {
            ItemStackRequestAction::Swap { source, destination } => {
                assert_eq!(source.container, ContainerSlotType::Cursor);
                assert_eq!(destination.container, ContainerSlotType::Inventory);
            }
            _ => panic!("Wrong action type"),
        }
    }

    #[test]
    fn test_roundtrip_v422_with_filter_strings() {
        let mut request = ItemStackRequest::new(3, vec![
            ItemStackRequestAction::CraftRecipeOptional {
                recipe_network_id: 123,
                filtered_string_index: 0,
            },
        ]);
        request.filter_strings = vec!["Test Item".to_string()];

        let packet = ItemStackRequestPacket::with_requests(vec![request]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 422).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackRequestPacket::deserialize(&mut read_buf, 422).unwrap();

        assert_eq!(decoded.requests[0].filter_strings.len(), 1);
        assert_eq!(decoded.requests[0].filter_strings[0], "Test Item");
    }

    #[test]
    fn test_roundtrip_v552_with_text_origin() {
        let mut request = ItemStackRequest::new(4, vec![]);
        request.text_processing_event_origin = Some(TextProcessingEventOrigin::AnvilText);

        let packet = ItemStackRequestPacket::with_requests(vec![request]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 552).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackRequestPacket::deserialize(&mut read_buf, 552).unwrap();

        assert_eq!(
            decoded.requests[0].text_processing_event_origin,
            Some(TextProcessingEventOrigin::AnvilText)
        );
    }

    #[test]
    fn test_roundtrip_v712_craft_recipe() {
        let packet = ItemStackRequestPacket::with_requests(vec![
            ItemStackRequest::new(5, vec![
                ItemStackRequestAction::CraftRecipe {
                    recipe_network_id: 456,
                    number_of_requested_crafts: 3,
                },
            ]),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 712).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackRequestPacket::deserialize(&mut read_buf, 712).unwrap();

        match &decoded.requests[0].actions[0] {
            ItemStackRequestAction::CraftRecipe { recipe_network_id, number_of_requested_crafts } => {
                assert_eq!(*recipe_network_id, 456);
                assert_eq!(*number_of_requested_crafts, 3);
            }
            _ => panic!("Wrong action type"),
        }
    }

    #[test]
    fn test_roundtrip_v712_with_container_name() {
        let packet = ItemStackRequestPacket::with_requests(vec![
            ItemStackRequest::new(6, vec![
                ItemStackRequestAction::Place {
                    count: 1,
                    source: ItemStackRequestSlotData::with_container_name(
                        FullContainerName::with_dynamic_id(ContainerSlotType::Inventory, 42),
                        5,
                        100,
                    ),
                    destination: ItemStackRequestSlotData::with_container_name(
                        FullContainerName::new(ContainerSlotType::Hotbar),
                        0,
                        0,
                    ),
                },
            ]),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 712).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackRequestPacket::deserialize(&mut read_buf, 712).unwrap();

        match &decoded.requests[0].actions[0] {
            ItemStackRequestAction::Place { source, destination, .. } => {
                assert!(source.container_name.is_some());
                let name = source.container_name.as_ref().unwrap();
                assert_eq!(name.dynamic_id, Some(42));
                assert!(destination.container_name.is_some());
            }
            _ => panic!("Wrong action type"),
        }
    }

    #[test]
    fn test_roundtrip_beacon_payment() {
        let packet = ItemStackRequestPacket::with_requests(vec![
            ItemStackRequest::new(7, vec![
                ItemStackRequestAction::BeaconPayment {
                    primary_effect: 1,
                    secondary_effect: 2,
                },
            ]),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackRequestPacket::deserialize(&mut read_buf, 407).unwrap();

        match &decoded.requests[0].actions[0] {
            ItemStackRequestAction::BeaconPayment { primary_effect, secondary_effect } => {
                assert_eq!(*primary_effect, 1);
                assert_eq!(*secondary_effect, 2);
            }
            _ => panic!("Wrong action type"),
        }
    }

    #[test]
    fn test_roundtrip_drop() {
        let packet = ItemStackRequestPacket::with_requests(vec![
            ItemStackRequest::new(8, vec![
                ItemStackRequestAction::Drop {
                    count: 16,
                    source: ItemStackRequestSlotData::new(ContainerSlotType::Inventory, 0, 100),
                    randomly: true,
                },
            ]),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackRequestPacket::deserialize(&mut read_buf, 407).unwrap();

        match &decoded.requests[0].actions[0] {
            ItemStackRequestAction::Drop { count, randomly, .. } => {
                assert_eq!(*count, 16);
                assert!(*randomly);
            }
            _ => panic!("Wrong action type"),
        }
    }

    #[test]
    fn test_empty_packet() {
        let packet = ItemStackRequestPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackRequestPacket::deserialize(&mut read_buf, 407).unwrap();

        assert!(decoded.requests.is_empty());
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(ItemStackRequestPacket::PACKET_ID, 147);
        assert_eq!(ItemStackRequestPacket::packet_id(), 147);
    }
}
