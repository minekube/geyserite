//! Crafting data packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CraftingDataPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CraftingDataPacket.java
//!
//! Serializers (version evolution):
//! - v291: craftingData + cleanRecipes
//! - v354: Added craftingTag to recipes
//! - v361: Added recipeId to recipes
//! - v388: Added potionMixData + containerMixData
//! - v407: Changed item serialization to use netId
//! - v465: Added materialReducers
//! - v567: Added SMITHING_TRANSFORM recipe type
//! - v582: Added SMITHING_TRIM recipe type
//! - v671: Added assumeSymmetry to shaped recipes
//! - v685: Changed item descriptors
//! - v748: Changed shaped recipe format (no priority field)
//!
//! Packet ID: 52 (since v291)
//!
//! Tier 2 packet: Complex recipe data with many version-dependent changes.
//!
//! Sent by the server to define crafting recipes, potion mixes, and container mixes.
//! This is one of the most complex packets in the protocol.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use uuid::Uuid;

use crate::packet::inventory_content::ItemData;
use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Crafting data/recipe type
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/crafting/CraftingDataType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum CraftingDataType {
    /// Shapeless crafting recipe
    #[default]
    Shapeless = 0,
    /// Shaped crafting recipe
    Shaped = 1,
    /// Furnace recipe (no data variant)
    Furnace = 2,
    /// Furnace recipe with data variant
    FurnaceData = 3,
    /// Multi-output recipe (like fireworks)
    Multi = 4,
    /// Shulker box recipe (shapeless with user data)
    ShulkerBox = 5,
    /// Shapeless chemistry recipe
    ShapelessChemistry = 6,
    /// Shaped chemistry recipe
    ShapedChemistry = 7,
    /// Smithing transform recipe (v567+)
    SmithingTransform = 8,
    /// Smithing trim recipe (v582+)
    SmithingTrim = 9,
}

impl CraftingDataType {
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Shapeless),
            1 => Some(Self::Shaped),
            2 => Some(Self::Furnace),
            3 => Some(Self::FurnaceData),
            4 => Some(Self::Multi),
            5 => Some(Self::ShulkerBox),
            6 => Some(Self::ShapelessChemistry),
            7 => Some(Self::ShapedChemistry),
            8 => Some(Self::SmithingTransform),
            9 => Some(Self::SmithingTrim),
            _ => None,
        }
    }

    pub fn id(&self) -> i32 {
        *self as i32
    }
}

/// Recipe data - union of all recipe types
///
/// Simplified representation that can hold any recipe type.
/// A full implementation would use an enum with dedicated structs for each type.
#[derive(Debug, Clone, Default)]
pub struct RecipeData {
    /// Recipe type
    pub recipe_type: CraftingDataType,
    /// Recipe identifier (v361+)
    pub recipe_id: String,
    /// Recipe tag/category (v354+)
    pub tag: String,
    /// Recipe UUID
    pub uuid: Uuid,
    /// Priority (lower = crafted first)
    pub priority: i32,
    /// Network ID for recipe (v361+)
    pub net_id: u32,
    /// Width for shaped recipes
    pub width: i32,
    /// Height for shaped recipes
    pub height: i32,
    /// Input items (ingredients)
    pub inputs: Vec<ItemData>,
    /// Output items (results)
    pub outputs: Vec<ItemData>,
    /// Input ID for furnace recipes
    pub input_id: i32,
    /// Input data/damage for furnace recipes
    pub input_data: i32,
    /// Whether to assume symmetry for shaped recipes (v671+)
    pub assume_symmetry: bool,
}

impl RecipeData {
    /// Create a shapeless recipe
    pub fn shapeless(inputs: Vec<ItemData>, outputs: Vec<ItemData>, uuid: Uuid) -> Self {
        Self {
            recipe_type: CraftingDataType::Shapeless,
            uuid,
            inputs,
            outputs,
            ..Default::default()
        }
    }

    /// Create a shaped recipe
    pub fn shaped(
        width: i32,
        height: i32,
        inputs: Vec<ItemData>,
        outputs: Vec<ItemData>,
        uuid: Uuid,
    ) -> Self {
        Self {
            recipe_type: CraftingDataType::Shaped,
            width,
            height,
            uuid,
            inputs,
            outputs,
            ..Default::default()
        }
    }

    /// Create a furnace recipe
    pub fn furnace(input_id: i32, output: ItemData) -> Self {
        Self {
            recipe_type: CraftingDataType::Furnace,
            input_id,
            outputs: vec![output],
            ..Default::default()
        }
    }

    /// Create a multi recipe
    pub fn multi(uuid: Uuid) -> Self {
        Self {
            recipe_type: CraftingDataType::Multi,
            uuid,
            ..Default::default()
        }
    }
}

/// Potion mix data
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/crafting/PotionMixData.java
#[derive(Debug, Clone, Default)]
pub struct PotionMixData {
    /// Input potion ID
    pub input_id: i32,
    /// Input potion data/meta (v407+)
    pub input_meta: i32,
    /// Reagent item ID
    pub reagent_id: i32,
    /// Reagent item data/meta (v407+)
    pub reagent_meta: i32,
    /// Output potion ID
    pub output_id: i32,
    /// Output potion data/meta (v407+)
    pub output_meta: i32,
}

impl PotionMixData {
    pub fn new(input_id: i32, reagent_id: i32, output_id: i32) -> Self {
        Self {
            input_id,
            reagent_id,
            output_id,
            ..Default::default()
        }
    }

    pub fn with_meta(
        input_id: i32,
        input_meta: i32,
        reagent_id: i32,
        reagent_meta: i32,
        output_id: i32,
        output_meta: i32,
    ) -> Self {
        Self {
            input_id,
            input_meta,
            reagent_id,
            reagent_meta,
            output_id,
            output_meta,
        }
    }
}

/// Container mix data
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/crafting/ContainerMixData.java
#[derive(Debug, Clone, Default)]
pub struct ContainerMixData {
    /// Input item ID
    pub input_id: i32,
    /// Reagent item ID
    pub reagent_id: i32,
    /// Output item ID
    pub output_id: i32,
}

impl ContainerMixData {
    pub fn new(input_id: i32, reagent_id: i32, output_id: i32) -> Self {
        Self {
            input_id,
            reagent_id,
            output_id,
        }
    }
}

/// Material reducer data (chemistry table)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/crafting/MaterialReducer.java
#[derive(Debug, Clone, Default)]
pub struct MaterialReducer {
    /// Input item ID
    pub input_id: i32,
    /// Output items with counts (item runtime ID -> count)
    pub item_counts: Vec<(i32, i32)>,
}

impl MaterialReducer {
    pub fn new(input_id: i32, item_counts: Vec<(i32, i32)>) -> Self {
        Self {
            input_id,
            item_counts,
        }
    }
}

/// Packet ID: 52
///
/// Defines crafting recipes, potion mixes, and container mixes.
///
/// ## Version History
/// - v291: Basic recipes + cleanRecipes flag
/// - v354: Added recipe tags
/// - v361: Added recipe IDs and network IDs
/// - v388: Added potion mixes and container mixes
/// - v465: Added material reducers
/// - v567+: Added smithing recipes
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/CraftingDataPacket.java
#[derive(Debug, Clone, Default)]
pub struct CraftingDataPacket {
    /// Crafting recipes
    pub crafting_data: Vec<RecipeData>,
    /// Potion brewing mixes (v388+)
    pub potion_mix_data: Vec<PotionMixData>,
    /// Container brewing mixes (v388+)
    pub container_mix_data: Vec<ContainerMixData>,
    /// Material reducers for chemistry (v465+)
    pub material_reducers: Vec<MaterialReducer>,
    /// Whether to clear existing recipes
    pub clean_recipes: bool,
}

impl CraftingDataPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 52;

    /// Create a new empty CraftingDataPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with clean recipes flag
    pub fn with_clean(clean_recipes: bool) -> Self {
        Self {
            clean_recipes,
            ..Default::default()
        }
    }
}

impl BedrockPacket for CraftingDataPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::CraftingData
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for CraftingDataPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Write crafting data array
        buf.write_unsigned_var_int(self.crafting_data.len() as u32);
        for recipe in &self.crafting_data {
            self.write_recipe(buf, recipe, version)?;
        }

        // Potion mixes (v388+)
        if version >= 388 {
            buf.write_unsigned_var_int(self.potion_mix_data.len() as u32);
            for mix in &self.potion_mix_data {
                self.write_potion_mix(buf, mix, version);
            }

            // Container mixes
            buf.write_unsigned_var_int(self.container_mix_data.len() as u32);
            for mix in &self.container_mix_data {
                self.write_container_mix(buf, mix);
            }
        }

        // Material reducers (v465+)
        if version >= 465 {
            buf.write_unsigned_var_int(self.material_reducers.len() as u32);
            for reducer in &self.material_reducers {
                self.write_material_reducer(buf, reducer);
            }
        }

        // Clean recipes flag
        buf.write_bool(self.clean_recipes);

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Read crafting data array
        let crafting_count = buf.read_unsigned_var_int()? as usize;
        let mut crafting_data = Vec::with_capacity(crafting_count);
        for _ in 0..crafting_count {
            crafting_data.push(Self::read_recipe(buf, version)?);
        }

        // Potion mixes (v388+)
        let mut potion_mix_data = Vec::new();
        let mut container_mix_data = Vec::new();
        if version >= 388 {
            let potion_count = buf.read_unsigned_var_int()? as usize;
            potion_mix_data.reserve(potion_count);
            for _ in 0..potion_count {
                potion_mix_data.push(Self::read_potion_mix(buf, version)?);
            }

            let container_count = buf.read_unsigned_var_int()? as usize;
            container_mix_data.reserve(container_count);
            for _ in 0..container_count {
                container_mix_data.push(Self::read_container_mix(buf)?);
            }
        }

        // Material reducers (v465+)
        let mut material_reducers = Vec::new();
        if version >= 465 {
            let reducer_count = buf.read_unsigned_var_int()? as usize;
            material_reducers.reserve(reducer_count);
            for _ in 0..reducer_count {
                material_reducers.push(Self::read_material_reducer(buf)?);
            }
        }

        // Clean recipes flag
        let clean_recipes = buf.read_bool()?;

        Ok(Self {
            crafting_data,
            potion_mix_data,
            container_mix_data,
            material_reducers,
            clean_recipes,
        })
    }
}

impl CraftingDataPacket {
    fn write_recipe(
        &self,
        buf: &mut BytesMut,
        recipe: &RecipeData,
        version: i32,
    ) -> Result<(), ProtocolError> {
        buf.write_var_int(recipe.recipe_type.id());

        match recipe.recipe_type {
            CraftingDataType::Shapeless
            | CraftingDataType::ShulkerBox
            | CraftingDataType::ShapelessChemistry => {
                self.write_shapeless_recipe(buf, recipe, version);
            }
            CraftingDataType::Shaped | CraftingDataType::ShapedChemistry => {
                self.write_shaped_recipe(buf, recipe, version);
            }
            CraftingDataType::Furnace | CraftingDataType::FurnaceData => {
                self.write_furnace_recipe(buf, recipe, version);
            }
            CraftingDataType::Multi => {
                self.write_multi_recipe(buf, recipe, version);
            }
            CraftingDataType::SmithingTransform | CraftingDataType::SmithingTrim => {
                // Smithing recipes have their own format - simplified here
                self.write_smithing_recipe(buf, recipe, version);
            }
        }

        Ok(())
    }

    fn write_shapeless_recipe(&self, buf: &mut BytesMut, recipe: &RecipeData, version: i32) {
        // Recipe ID (v361+)
        if version >= 361 {
            buf.write_string(&recipe.recipe_id);
        }

        // Inputs
        buf.write_unsigned_var_int(recipe.inputs.len() as u32);
        for input in &recipe.inputs {
            self.write_recipe_item(buf, input, version);
        }

        // Outputs
        buf.write_unsigned_var_int(recipe.outputs.len() as u32);
        for output in &recipe.outputs {
            output.serialize_v291(buf);
        }

        // UUID
        write_uuid(buf, &recipe.uuid);

        // Tag (v354+)
        if version >= 354 {
            buf.write_string(&recipe.tag);
        }

        // Priority (v361+)
        if version >= 361 {
            buf.write_var_int(recipe.priority);
        }

        // Net ID (v361+)
        if version >= 361 {
            buf.write_unsigned_var_int(recipe.net_id);
        }
    }

    fn write_shaped_recipe(&self, buf: &mut BytesMut, recipe: &RecipeData, version: i32) {
        // Recipe ID (v361+)
        if version >= 361 {
            buf.write_string(&recipe.recipe_id);
        }

        // Dimensions
        buf.write_var_int(recipe.width);
        buf.write_var_int(recipe.height);

        // Inputs (width * height items, no length prefix)
        let expected_count = (recipe.width * recipe.height) as usize;
        for i in 0..expected_count {
            let input = recipe.inputs.get(i).cloned().unwrap_or_default();
            self.write_recipe_item(buf, &input, version);
        }

        // Outputs
        buf.write_unsigned_var_int(recipe.outputs.len() as u32);
        for output in &recipe.outputs {
            output.serialize_v291(buf);
        }

        // UUID
        write_uuid(buf, &recipe.uuid);

        // Tag (v354+)
        if version >= 354 {
            buf.write_string(&recipe.tag);
        }

        // Priority (v361+)
        if (361..748).contains(&version) {
            buf.write_var_int(recipe.priority);
        }

        // Net ID (v361+)
        if version >= 361 {
            buf.write_unsigned_var_int(recipe.net_id);
        }

        // Assume symmetry (v671+)
        if version >= 671 {
            buf.write_bool(recipe.assume_symmetry);
        }
    }

    fn write_furnace_recipe(&self, buf: &mut BytesMut, recipe: &RecipeData, version: i32) {
        buf.write_var_int(recipe.input_id);

        if recipe.recipe_type == CraftingDataType::FurnaceData {
            buf.write_var_int(recipe.input_data);
        }

        let output = recipe.outputs.first().cloned().unwrap_or_default();
        output.serialize_v291(buf);

        // Tag (v354+)
        if version >= 354 {
            buf.write_string(&recipe.tag);
        }
    }

    fn write_multi_recipe(&self, buf: &mut BytesMut, recipe: &RecipeData, version: i32) {
        write_uuid(buf, &recipe.uuid);

        // Net ID (v361+)
        if version >= 361 {
            buf.write_unsigned_var_int(recipe.net_id);
        }
    }

    fn write_smithing_recipe(&self, buf: &mut BytesMut, recipe: &RecipeData, version: i32) {
        // Smithing recipe format: recipe_id, base item, addition item, template item, result item, tag, net_id
        // Currently writes air items as the input items are stored in RecipeData.inputs
        if version >= 361 {
            buf.write_string(&recipe.recipe_id);
        }

        // Write base, addition, template items (air if not specified in inputs)
        for i in 0..3 {
            let item = recipe.inputs.get(i).cloned().unwrap_or_else(ItemData::air);
            self.write_recipe_item(buf, &item, version);
        }
        // Result item
        let result = recipe.outputs.first().cloned().unwrap_or_else(ItemData::air);
        result.serialize_v291(buf);

        // Tag and net ID
        buf.write_string(&recipe.tag);
        buf.write_unsigned_var_int(recipe.net_id);
    }

    /// Write a recipe item (ingredient) in item descriptor format.
    /// Version parameter reserved for future version-specific item descriptor formats.
    fn write_recipe_item(&self, buf: &mut BytesMut, item: &ItemData, _: i32) {
        item.serialize_v291(buf);
    }

    fn write_potion_mix(&self, buf: &mut BytesMut, mix: &PotionMixData, version: i32) {
        buf.write_var_int(mix.input_id);
        if version >= 407 {
            buf.write_var_int(mix.input_meta);
        }
        buf.write_var_int(mix.reagent_id);
        if version >= 407 {
            buf.write_var_int(mix.reagent_meta);
        }
        buf.write_var_int(mix.output_id);
        if version >= 407 {
            buf.write_var_int(mix.output_meta);
        }
    }

    fn write_container_mix(&self, buf: &mut BytesMut, mix: &ContainerMixData) {
        buf.write_var_int(mix.input_id);
        buf.write_var_int(mix.reagent_id);
        buf.write_var_int(mix.output_id);
    }

    fn write_material_reducer(&self, buf: &mut BytesMut, reducer: &MaterialReducer) {
        buf.write_var_int(reducer.input_id);
        buf.write_unsigned_var_int(reducer.item_counts.len() as u32);
        for (item_id, count) in &reducer.item_counts {
            buf.write_var_int(*item_id);
            buf.write_var_int(*count);
        }
    }

    fn read_recipe(buf: &mut Bytes, version: i32) -> Result<RecipeData, ProtocolError> {
        let type_id = buf.read_var_int()?;
        let recipe_type = CraftingDataType::from_id(type_id)
            .ok_or(ProtocolError::InvalidEnumValue(type_id))?;

        match recipe_type {
            CraftingDataType::Shapeless
            | CraftingDataType::ShulkerBox
            | CraftingDataType::ShapelessChemistry => {
                Self::read_shapeless_recipe(buf, recipe_type, version)
            }
            CraftingDataType::Shaped | CraftingDataType::ShapedChemistry => {
                Self::read_shaped_recipe(buf, recipe_type, version)
            }
            CraftingDataType::Furnace | CraftingDataType::FurnaceData => {
                Self::read_furnace_recipe(buf, recipe_type, version)
            }
            CraftingDataType::Multi => Self::read_multi_recipe(buf, recipe_type, version),
            CraftingDataType::SmithingTransform | CraftingDataType::SmithingTrim => {
                Self::read_smithing_recipe(buf, recipe_type, version)
            }
        }
    }

    fn read_shapeless_recipe(
        buf: &mut Bytes,
        recipe_type: CraftingDataType,
        version: i32,
    ) -> Result<RecipeData, ProtocolError> {
        // Recipe ID (v361+)
        let recipe_id = if version >= 361 {
            buf.read_string()?
        } else {
            String::new()
        };

        // Inputs
        let input_count = buf.read_unsigned_var_int()? as usize;
        let mut inputs = Vec::with_capacity(input_count);
        for _ in 0..input_count {
            inputs.push(Self::read_recipe_item(buf, version)?);
        }

        // Outputs
        let output_count = buf.read_unsigned_var_int()? as usize;
        let mut outputs = Vec::with_capacity(output_count);
        for _ in 0..output_count {
            outputs.push(ItemData::deserialize_v291(buf)?);
        }

        // UUID
        let uuid = read_uuid(buf)?;

        // Tag (v354+)
        let tag = if version >= 354 {
            buf.read_string()?
        } else {
            String::new()
        };

        // Priority (v361+)
        let priority = if version >= 361 {
            buf.read_var_int()?
        } else {
            0
        };

        // Net ID (v361+)
        let net_id = if version >= 361 {
            buf.read_unsigned_var_int()?
        } else {
            0
        };

        Ok(RecipeData {
            recipe_type,
            recipe_id,
            tag,
            uuid,
            priority,
            net_id,
            inputs,
            outputs,
            ..Default::default()
        })
    }

    fn read_shaped_recipe(
        buf: &mut Bytes,
        recipe_type: CraftingDataType,
        version: i32,
    ) -> Result<RecipeData, ProtocolError> {
        // Recipe ID (v361+)
        let recipe_id = if version >= 361 {
            buf.read_string()?
        } else {
            String::new()
        };

        // Dimensions
        let width = buf.read_var_int()?;
        let height = buf.read_var_int()?;

        // Inputs (width * height items)
        let input_count = (width * height) as usize;
        let mut inputs = Vec::with_capacity(input_count);
        for _ in 0..input_count {
            inputs.push(Self::read_recipe_item(buf, version)?);
        }

        // Outputs
        let output_count = buf.read_unsigned_var_int()? as usize;
        let mut outputs = Vec::with_capacity(output_count);
        for _ in 0..output_count {
            outputs.push(ItemData::deserialize_v291(buf)?);
        }

        // UUID
        let uuid = read_uuid(buf)?;

        // Tag (v354+)
        let tag = if version >= 354 {
            buf.read_string()?
        } else {
            String::new()
        };

        // Priority (v361+, removed in v748)
        let priority = if (361..748).contains(&version) {
            buf.read_var_int()?
        } else {
            0
        };

        // Net ID (v361+)
        let net_id = if version >= 361 {
            buf.read_unsigned_var_int()?
        } else {
            0
        };

        // Assume symmetry (v671+)
        let assume_symmetry = if version >= 671 {
            buf.read_bool()?
        } else {
            false
        };

        Ok(RecipeData {
            recipe_type,
            recipe_id,
            tag,
            uuid,
            priority,
            net_id,
            width,
            height,
            inputs,
            outputs,
            assume_symmetry,
            ..Default::default()
        })
    }

    fn read_furnace_recipe(
        buf: &mut Bytes,
        recipe_type: CraftingDataType,
        version: i32,
    ) -> Result<RecipeData, ProtocolError> {
        let input_id = buf.read_var_int()?;
        let input_data = if recipe_type == CraftingDataType::FurnaceData {
            buf.read_var_int()?
        } else {
            -1
        };

        let output = ItemData::deserialize_v291(buf)?;

        let tag = if version >= 354 {
            buf.read_string()?
        } else {
            String::new()
        };

        Ok(RecipeData {
            recipe_type,
            tag,
            input_id,
            input_data,
            outputs: vec![output],
            ..Default::default()
        })
    }

    fn read_multi_recipe(
        buf: &mut Bytes,
        recipe_type: CraftingDataType,
        version: i32,
    ) -> Result<RecipeData, ProtocolError> {
        let uuid = read_uuid(buf)?;
        let net_id = if version >= 361 {
            buf.read_unsigned_var_int()?
        } else {
            0
        };

        Ok(RecipeData {
            recipe_type,
            uuid,
            net_id,
            ..Default::default()
        })
    }

    fn read_smithing_recipe(
        buf: &mut Bytes,
        recipe_type: CraftingDataType,
        version: i32,
    ) -> Result<RecipeData, ProtocolError> {
        let recipe_id = if version >= 361 {
            buf.read_string()?
        } else {
            String::new()
        };

        // Read base, addition, template items (as recipe items)
        let mut inputs = Vec::with_capacity(3);
        for _ in 0..3 {
            inputs.push(Self::read_recipe_item(buf, version)?);
        }

        // Result
        let output = ItemData::deserialize_v291(buf)?;

        // Tag
        let tag = buf.read_string()?;

        // Net ID
        let net_id = buf.read_unsigned_var_int()?;

        Ok(RecipeData {
            recipe_type,
            recipe_id,
            tag,
            net_id,
            inputs,
            outputs: vec![output],
            ..Default::default()
        })
    }

    /// Read a recipe item (ingredient) from item descriptor format.
    /// Version parameter reserved for future version-specific item descriptor formats.
    fn read_recipe_item(buf: &mut Bytes, _: i32) -> Result<ItemData, ProtocolError> {
        ItemData::deserialize_v291(buf)
    }

    fn read_potion_mix(buf: &mut Bytes, version: i32) -> Result<PotionMixData, ProtocolError> {
        let input_id = buf.read_var_int()?;
        let input_meta = if version >= 407 {
            buf.read_var_int()?
        } else {
            0
        };
        let reagent_id = buf.read_var_int()?;
        let reagent_meta = if version >= 407 {
            buf.read_var_int()?
        } else {
            0
        };
        let output_id = buf.read_var_int()?;
        let output_meta = if version >= 407 {
            buf.read_var_int()?
        } else {
            0
        };

        Ok(PotionMixData {
            input_id,
            input_meta,
            reagent_id,
            reagent_meta,
            output_id,
            output_meta,
        })
    }

    fn read_container_mix(buf: &mut Bytes) -> Result<ContainerMixData, ProtocolError> {
        let input_id = buf.read_var_int()?;
        let reagent_id = buf.read_var_int()?;
        let output_id = buf.read_var_int()?;

        Ok(ContainerMixData {
            input_id,
            reagent_id,
            output_id,
        })
    }

    fn read_material_reducer(buf: &mut Bytes) -> Result<MaterialReducer, ProtocolError> {
        let input_id = buf.read_var_int()?;
        let count = buf.read_unsigned_var_int()? as usize;
        let mut item_counts = Vec::with_capacity(count);
        for _ in 0..count {
            let item_id = buf.read_var_int()?;
            let item_count = buf.read_var_int()?;
            item_counts.push((item_id, item_count));
        }

        Ok(MaterialReducer {
            input_id,
            item_counts,
        })
    }
}

/// Write UUID in Bedrock format (two little-endian i64s: most significant, least significant)
fn write_uuid(buf: &mut BytesMut, uuid: &Uuid) {
    let (most_sig, least_sig) = uuid.as_u64_pair();
    buf.put_i64_le(most_sig as i64);
    buf.put_i64_le(least_sig as i64);
}

/// Read UUID in Bedrock format
fn read_uuid(buf: &mut Bytes) -> Result<Uuid, ProtocolError> {
    if buf.remaining() < 16 {
        return Err(ProtocolError::BufferUnderflow);
    }
    let most_sig = buf.get_i64_le() as u64;
    let least_sig = buf.get_i64_le() as u64;
    Ok(Uuid::from_u64_pair(most_sig, least_sig))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crafting_data_type() {
        assert_eq!(CraftingDataType::Shapeless.id(), 0);
        assert_eq!(CraftingDataType::Shaped.id(), 1);
        assert_eq!(CraftingDataType::from_id(0), Some(CraftingDataType::Shapeless));
        assert_eq!(CraftingDataType::from_id(99), None);
    }

    #[test]
    fn test_roundtrip_v291_empty() {
        let packet = CraftingDataPacket::with_clean(true);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 291).unwrap();

        assert!(decoded.crafting_data.is_empty());
        assert!(decoded.clean_recipes);
    }

    #[test]
    fn test_roundtrip_v291_furnace() {
        let recipe = RecipeData::furnace(1, ItemData::new(2, 1, 0));
        let mut packet = CraftingDataPacket::new();
        packet.crafting_data.push(recipe);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.crafting_data.len(), 1);
        assert_eq!(
            decoded.crafting_data[0].recipe_type,
            CraftingDataType::Furnace
        );
        assert_eq!(decoded.crafting_data[0].input_id, 1);
    }

    #[test]
    fn test_roundtrip_v388_potion_mix() {
        let mut packet = CraftingDataPacket::new();
        packet.potion_mix_data.push(PotionMixData::new(1, 2, 3));
        packet.container_mix_data.push(ContainerMixData::new(4, 5, 6));

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 388).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 388).unwrap();

        assert_eq!(decoded.potion_mix_data.len(), 1);
        assert_eq!(decoded.potion_mix_data[0].input_id, 1);
        assert_eq!(decoded.container_mix_data.len(), 1);
        assert_eq!(decoded.container_mix_data[0].output_id, 6);
    }

    #[test]
    fn test_roundtrip_v407_potion_mix_with_meta() {
        let mut packet = CraftingDataPacket::new();
        packet
            .potion_mix_data
            .push(PotionMixData::with_meta(1, 10, 2, 20, 3, 30));

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 407).unwrap();

        assert_eq!(decoded.potion_mix_data.len(), 1);
        assert_eq!(decoded.potion_mix_data[0].input_meta, 10);
        assert_eq!(decoded.potion_mix_data[0].reagent_meta, 20);
        assert_eq!(decoded.potion_mix_data[0].output_meta, 30);
    }

    #[test]
    fn test_roundtrip_v465_material_reducer() {
        let mut packet = CraftingDataPacket::new();
        packet.material_reducers.push(MaterialReducer::new(
            100,
            vec![(1, 2), (3, 4)],
        ));

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 465).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 465).unwrap();

        assert_eq!(decoded.material_reducers.len(), 1);
        assert_eq!(decoded.material_reducers[0].input_id, 100);
        assert_eq!(decoded.material_reducers[0].item_counts.len(), 2);
    }

    #[test]
    fn test_roundtrip_multi_recipe() {
        let uuid = Uuid::from_u64_pair(0x123456789abcdef0, 0xfedcba9876543210);
        let mut recipe = RecipeData::multi(uuid);
        recipe.net_id = 42;

        let mut packet = CraftingDataPacket::new();
        packet.crafting_data.push(recipe);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 361).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 361).unwrap();

        assert_eq!(decoded.crafting_data.len(), 1);
        assert_eq!(decoded.crafting_data[0].recipe_type, CraftingDataType::Multi);
        assert_eq!(decoded.crafting_data[0].uuid, uuid);
        assert_eq!(decoded.crafting_data[0].net_id, 42);
    }
}
