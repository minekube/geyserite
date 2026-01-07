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
    LabTableCombine = 7,
    BeaconPayment = 8,
    MineBlock = 9,
    CraftRecipe = 10,
    CraftRecipeAuto = 11,
    CraftCreative = 12,
    CraftRecipeOptional = 13,
    CraftRepairAndDisenchant = 14,
    CraftLoom = 15,
    CraftNonImplementedDeprecated = 16,
    CraftResultsDeprecated = 17,
    /// @deprecated since v712
    PlaceInItemContainer = 18,
    /// @deprecated since v712
    TakeFromItemContainer = 19,
}

impl ItemStackRequestActionType {
    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::Take),
            1 => Some(Self::Place),
            2 => Some(Self::Swap),
            3 => Some(Self::Drop),
            4 => Some(Self::Destroy),
            5 => Some(Self::Consume),
            6 => Some(Self::Create),
            7 => Some(Self::LabTableCombine),
            8 => Some(Self::BeaconPayment),
            9 => Some(Self::MineBlock),
            10 => Some(Self::CraftRecipe),
            11 => Some(Self::CraftRecipeAuto),
            12 => Some(Self::CraftCreative),
            13 => Some(Self::CraftRecipeOptional),
            14 => Some(Self::CraftRepairAndDisenchant),
            15 => Some(Self::CraftLoom),
            16 => Some(Self::CraftNonImplementedDeprecated),
            17 => Some(Self::CraftResultsDeprecated),
            18 => Some(Self::PlaceInItemContainer),
            19 => Some(Self::TakeFromItemContainer),
            _ => None,
        }
    }

    pub fn id(&self) -> u8 {
        *self as u8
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
            buf.put_u8(self.container as u8);
        }
        buf.put_u8(self.slot);
        buf.write_var_int(self.stack_network_id);
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let (container, container_name) = if version >= 712 {
            let name = FullContainerName::deserialize(buf)?;
            (name.container, Some(name))
        } else {
            let slot_type = ContainerSlotType::from_id(buf.get_u8())
                .unwrap_or(ContainerSlotType::Unknown);
            (slot_type, None)
        };

        let slot = buf.get_u8();
        let stack_network_id = buf.read_var_int()?;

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
        ingredients: Vec<ItemData>,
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
    /// Craft results deprecated
    CraftResultsDeprecated {
        result_items: Vec<ItemData>,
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
            Self::CraftNonImplementedDeprecated => ItemStackRequestActionType::CraftNonImplementedDeprecated,
            Self::CraftResultsDeprecated { .. } => ItemStackRequestActionType::CraftResultsDeprecated,
            Self::PlaceInItemContainer { .. } => ItemStackRequestActionType::PlaceInItemContainer,
            Self::TakeFromItemContainer { .. } => ItemStackRequestActionType::TakeFromItemContainer,
        }
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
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
                buf.write_var_int(*stack_network_id);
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
                if version >= 448 {
                    buf.put_u8(*times_crafted);
                }
                if version >= 557 {
                    buf.put_u8(ingredients.len() as u8);
                    buf.write_unsigned_var_int(ingredients.len() as u32);
                    for item in ingredients {
                        // Simplified ingredient format - using v291 item format
                        item.serialize_v291(buf);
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
                buf.write_unsigned_var_int(*recipe_network_id);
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
            Self::CraftResultsDeprecated { result_items, times_crafted } => {
                buf.write_unsigned_var_int(result_items.len() as u32);
                for item in result_items {
                    item.serialize_v291(buf);
                }
                buf.put_u8(*times_crafted);
            }
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, action_type: ItemStackRequestActionType, version: i32) -> Result<Self, ProtocolError> {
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
                    stack_network_id: buf.read_var_int()?,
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
                let times_crafted = if version >= 448 {
                    buf.get_u8()
                } else {
                    0
                };
                let ingredients = if version >= 557 {
                    let _count_byte = buf.get_u8();
                    let count = buf.read_unsigned_var_int()? as usize;
                    let mut items = Vec::with_capacity(count);
                    for _ in 0..count {
                        // Simplified ingredient format - using v291 item format
                        items.push(ItemData::deserialize_v291(buf)?);
                    }
                    items
                } else {
                    Vec::new()
                };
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
                let recipe_network_id = buf.read_unsigned_var_int()?;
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
            ItemStackRequestActionType::CraftResultsDeprecated => {
                let count = buf.read_unsigned_var_int()? as usize;
                let mut result_items = Vec::with_capacity(count);
                for _ in 0..count {
                    result_items.push(ItemData::deserialize_v291(buf)?);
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
            buf.put_u8(action.action_type().id());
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
        let mut actions = Vec::with_capacity(action_count.min(32));
        for _ in 0..action_count.min(32) {
            let action_type_id = buf.get_u8();
            let action_type = ItemStackRequestActionType::from_id(action_type_id)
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
            let val = buf.get_i32_le();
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
        for id in 0..=19u8 {
            if let Some(action_type) = ItemStackRequestActionType::from_id(id) {
                assert_eq!(action_type.id(), id);
            }
        }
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
