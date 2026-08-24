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
use crate::packet::item_descriptor::{
    read_ingredient, write_ingredient, ItemDescriptor, ItemDescriptorWithCount,
};
use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// The version at which recipe ingredients switched from a plain `ItemData` to the
/// [`ItemDescriptorWithCount`] format. Ported from `BedrockCodecHelper_v554.readIngredient`
/// (`CraftingDataSerializer_v407` already calls `helper.readIngredient`/`writeIngredient` for
/// shaped/shapeless inputs - only the *wire format* of `readIngredient` itself changes at v554).
///
/// geyserite-core's `MIN_BEDROCK_PROTOCOL` is 662, so every version this crate actually serves
/// is `>= INGREDIENT_DESCRIPTOR_VERSION`; the legacy branch is kept for protocol completeness /
/// the `v291` codec identity, matching this crate's port-parity rule.
const INGREDIENT_DESCRIPTOR_VERSION: i32 = 554;

/// The version at which `CraftingDataSerializer` stopped writing `craftingData` as a single
/// combined array with a leading per-recipe `CraftingDataType` VarInt tag, and switched to
/// writing 8 separate, untagged, type-specific arrays (shaped, shapeless, multi, shulker-box
/// shapeless, shapeless chemistry, shaped chemistry, smithing transform, smithing trim) in a
/// fixed order - each recipe's type is then implied by which array it came from. No
/// `CraftingDataSerializer_v*` file between v291 and v748 overrides `serialize`/`deserialize`
/// with this shape (`v388`/`v465` only add the trailing potion/container-mix and
/// material-reducer arrays after the still-combined `craftingData` array); it first appears at
/// `CraftingDataSerializer_v2168`, which `crates/bedrock-protocol-rs/src/codec/v2168/mod.rs`
/// already establishes as the direct parent of this crate's v2168 support. `FURNACE`/
/// `FURNACE_DATA` recipes have no array in the v2168 layout at all - matches upstream, furnace
/// recipes are no longer sent over `CraftingDataPacket` at this version.
const CRAFTING_DATA_SPLIT_ARRAYS_VERSION: i32 = 2168;

/// The version at which `RecipeUnlockingRequirement` was added to `SHAPED` and `SHAPELESS`
/// recipes. Ported from `CraftingDataSerializer_v685`.
const RECIPE_UNLOCKING_REQUIREMENT_VERSION: i32 = 685;

/// The version at which `SHULKER_BOX` recipes also gained `RecipeUnlockingRequirement`
/// (previously the field only applied to exact `SHAPELESS`/`SHAPED`).
/// Ported from `CraftingDataSerializer_v748`.
const SHULKER_BOX_UNLOCKING_REQUIREMENT_VERSION: i32 = 748;

/// Unlocking context for a [`RecipeUnlockingRequirement`].
///
/// Ported from: `org/cloudburstmc/protocol/bedrock/data/inventory/crafting/RecipeUnlockingRequirement.java`
/// (nested enum `UnlockingContext`)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum UnlockingContext {
    #[default]
    None = 0,
    AlwaysUnlocked = 1,
    PlayerInWater = 2,
    PlayerHasManyItems = 3,
}

impl UnlockingContext {
    pub fn from_id(id: u8) -> Result<Self, ProtocolError> {
        match id {
            0 => Ok(Self::None),
            1 => Ok(Self::AlwaysUnlocked),
            2 => Ok(Self::PlayerInWater),
            3 => Ok(Self::PlayerHasManyItems),
            _ => Err(ProtocolError::InvalidEnumValue(id as i32)),
        }
    }

    pub fn id(&self) -> u8 {
        *self as u8
    }
}

/// Extra unlock conditions for shaped/shapeless recipes (`v685`+).
///
/// Ported from: `org/cloudburstmc/protocol/bedrock/data/inventory/crafting/RecipeUnlockingRequirement.java`
/// Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data/inventory/crafting/RecipeUnlockingRequirement.java
#[derive(Debug, Clone, Default)]
pub struct RecipeUnlockingRequirement {
    pub context: UnlockingContext,
    /// Only meaningful (and only ever non-empty) when `context == UnlockingContext::None` -
    /// matches Java's `readRequirement`/`writeRequirement`, which only reads/writes this list
    /// when the context is `NONE`.
    pub ingredients: Vec<ItemDescriptorWithCount>,
}

impl RecipeUnlockingRequirement {
    /// `RecipeUnlockingRequirement.INVALID` - used by recipe types/versions where this field
    /// doesn't apply at all (not serialized).
    pub fn invalid() -> Self {
        Self::default()
    }

    /// `version >= 2168`'s wire format (`CraftingDataSerializer_v2168.readRequirement`) changes
    /// the context from a fixed byte to a VarInt, and adds an explicit bool-prefixed optional
    /// for the ingredients list instead of re-deriving presence from `context == NONE` alone.
    fn read(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let (context, has_ingredients) = if version >= 2168 {
            let context = UnlockingContext::from_id(buf.read_var_int()? as u8)?;
            let has_ingredients = buf.read_bool()?;
            (context, has_ingredients)
        } else {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let context = UnlockingContext::from_id(buf.get_u8())?;
            (context, context == UnlockingContext::None)
        };
        let ingredients = if has_ingredients {
            let count = buf.read_unsigned_var_int()? as usize;
            let mut ingredients = Vec::with_capacity(count);
            for _ in 0..count {
                ingredients.push(read_ingredient(buf, version)?);
            }
            ingredients
        } else {
            Vec::new()
        };
        Ok(Self { context, ingredients })
    }

    fn write(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 2168 {
            buf.write_var_int(self.context.id() as i32);
            let has_ingredients = self.context == UnlockingContext::None;
            buf.write_bool(has_ingredients);
            if has_ingredients {
                buf.write_unsigned_var_int(self.ingredients.len() as u32);
                for ingredient in &self.ingredients {
                    write_ingredient(buf, ingredient, version)?;
                }
            }
            return Ok(());
        }

        buf.put_u8(self.context.id());
        if self.context == UnlockingContext::None {
            buf.write_unsigned_var_int(self.ingredients.len() as u32);
            for ingredient in &self.ingredients {
                write_ingredient(buf, ingredient, version)?;
            }
        }
        Ok(())
    }
}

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
    /// Input ingredients (shaped/shapeless: one per grid slot; smithing: `[template, base,
    /// addition]` in that order, see `write_smithing_recipe`). `v407`+ uses the ingredient
    /// descriptor format (see [`ItemDescriptorWithCount`]); versions before that used a plain
    /// `ItemData`, which this crate does not support (see `INGREDIENT_DESCRIPTOR_VERSION`).
    pub inputs: Vec<ItemDescriptorWithCount>,
    /// Output items (results)
    pub outputs: Vec<ItemData>,
    /// Input ID for furnace recipes
    pub input_id: i32,
    /// Input data/damage for furnace recipes
    pub input_data: i32,
    /// Whether to assume symmetry for shaped recipes (v671+)
    pub assume_symmetry: bool,
    /// Extra unlock conditions (v685+ for SHAPED/SHAPELESS, v748+ also for SHULKER_BOX).
    /// Ignored (not serialized) for other recipe types/versions.
    pub requirement: RecipeUnlockingRequirement,
}

impl RecipeData {
    /// Create a shapeless recipe
    pub fn shapeless(
        inputs: Vec<ItemDescriptorWithCount>,
        outputs: Vec<ItemData>,
        uuid: Uuid,
    ) -> Self {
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
        inputs: Vec<ItemDescriptorWithCount>,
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
        // Write crafting data. Below CRAFTING_DATA_SPLIT_ARRAYS_VERSION: one combined array,
        // each recipe prefixed with its own CraftingDataType VarInt tag (CraftingDataSerializer_v291
        // through _v748 unchanged in this regard). At/above it: 8 separate untagged arrays, one
        // per recipe category, in CraftingDataSerializer_v2168.serialize's exact order - see
        // CRAFTING_DATA_SPLIT_ARRAYS_VERSION's doc comment.
        if version >= CRAFTING_DATA_SPLIT_ARRAYS_VERSION {
            self.write_crafting_data_v2168(buf, version)?;
        } else {
            buf.write_unsigned_var_int(self.crafting_data.len() as u32);
            for recipe in &self.crafting_data {
                self.write_recipe(buf, recipe, version)?;
            }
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
        // Read crafting data - see the matching comment in `serialize`.
        let crafting_data = if version >= CRAFTING_DATA_SPLIT_ARRAYS_VERSION {
            Self::read_crafting_data_v2168(buf, version)?
        } else {
            let crafting_count = buf.read_unsigned_var_int()? as usize;
            let mut crafting_data = Vec::with_capacity(crafting_count);
            for _ in 0..crafting_count {
                crafting_data.push(Self::read_recipe(buf, version)?);
            }
            crafting_data
        };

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
                self.write_shapeless_recipe(buf, recipe, version)?;
            }
            CraftingDataType::Shaped | CraftingDataType::ShapedChemistry => {
                self.write_shaped_recipe(buf, recipe, version)?;
            }
            CraftingDataType::Furnace | CraftingDataType::FurnaceData => {
                self.write_furnace_recipe(buf, recipe, version);
            }
            CraftingDataType::Multi => {
                self.write_multi_recipe(buf, recipe, version);
            }
            CraftingDataType::SmithingTransform | CraftingDataType::SmithingTrim => {
                // Smithing recipes have their own format - simplified here
                self.write_smithing_recipe(buf, recipe, version)?;
            }
        }

        Ok(())
    }

    /// Write `craftingData` in the `v2168`+ layout: 8 separate, untagged, per-category arrays
    /// (each just an unsigned-VarInt count followed by that many recipes, matching
    /// `BedrockCodecHelper.writeArray`'s default), in `CraftingDataSerializer_v2168.serialize`'s
    /// exact order. `FURNACE`/`FURNACE_DATA` entries have no array at this version and are
    /// dropped, matching upstream (see `CRAFTING_DATA_SPLIT_ARRAYS_VERSION`).
    ///
    /// Ported from: `CraftingDataSerializer_v2168.serialize`.
    fn write_crafting_data_v2168(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        let of = |ty: CraftingDataType| self.crafting_data.iter().filter(move |r| r.recipe_type == ty);

        macro_rules! write_group {
            ($ty:expr, $writer:ident) => {{
                let items: Vec<&RecipeData> = of($ty).collect();
                buf.write_unsigned_var_int(items.len() as u32);
                for recipe in items {
                    self.$writer(buf, recipe, version)?;
                }
            }};
        }

        write_group!(CraftingDataType::Shaped, write_shaped_recipe);
        write_group!(CraftingDataType::Shapeless, write_shapeless_recipe);
        {
            let items: Vec<&RecipeData> = of(CraftingDataType::Multi).collect();
            buf.write_unsigned_var_int(items.len() as u32);
            for recipe in items {
                self.write_multi_recipe(buf, recipe, version);
            }
        }
        write_group!(CraftingDataType::ShulkerBox, write_shapeless_recipe);
        write_group!(CraftingDataType::ShapelessChemistry, write_shapeless_recipe);
        write_group!(CraftingDataType::ShapedChemistry, write_shaped_recipe);
        write_group!(CraftingDataType::SmithingTransform, write_smithing_recipe);
        write_group!(CraftingDataType::SmithingTrim, write_smithing_recipe);

        Ok(())
    }

    /// Read `craftingData` in the `v2168`+ layout. See [`Self::write_crafting_data_v2168`].
    ///
    /// Ported from: `CraftingDataSerializer_v2168.deserialize`.
    fn read_crafting_data_v2168(buf: &mut Bytes, version: i32) -> Result<Vec<RecipeData>, ProtocolError> {
        let mut out = Vec::new();

        macro_rules! read_group {
            ($ty:expr, $reader:ident) => {{
                let count = buf.read_unsigned_var_int()? as usize;
                for _ in 0..count {
                    out.push(Self::$reader(buf, $ty, version)?);
                }
            }};
        }

        read_group!(CraftingDataType::Shaped, read_shaped_recipe);
        read_group!(CraftingDataType::Shapeless, read_shapeless_recipe);
        {
            let count = buf.read_unsigned_var_int()? as usize;
            for _ in 0..count {
                out.push(Self::read_multi_recipe(buf, CraftingDataType::Multi, version)?);
            }
        }
        read_group!(CraftingDataType::ShulkerBox, read_shapeless_recipe);
        read_group!(CraftingDataType::ShapelessChemistry, read_shapeless_recipe);
        read_group!(CraftingDataType::ShapedChemistry, read_shaped_recipe);
        read_group!(CraftingDataType::SmithingTransform, read_smithing_recipe);
        read_group!(CraftingDataType::SmithingTrim, read_smithing_recipe);

        Ok(out)
    }

    fn write_shapeless_recipe(&self, buf: &mut BytesMut, recipe: &RecipeData, version: i32) -> Result<(), ProtocolError> {
        // Recipe ID (v361+)
        if version >= 361 {
            buf.write_string(&recipe.recipe_id);
        }

        // Inputs
        buf.write_unsigned_var_int(recipe.inputs.len() as u32);
        for input in &recipe.inputs {
            self.write_recipe_item(buf, input, version)?;
        }

        // Outputs - written via `writeItemInstance` (helper::writeItemInstance in Java), the
        // same version-aware "ItemInstance" format used elsewhere for inventory contents, NOT
        // the version-invariant "Item" format furnace recipes use. Using the wrong (fixed v291)
        // format here previously corrupted every recipe's byte offset from the first output
        // onward at v2168, since ItemInstance's wire layout changed there (see
        // ItemData::serialize_item_instance).
        buf.write_unsigned_var_int(recipe.outputs.len() as u32);
        for output in &recipe.outputs {
            output.serialize_item_instance(buf, version);
        }

        // UUID
        write_uuid(buf, &recipe.uuid);

        // Tag (v354+)
        if version >= 354 {
            buf.write_string(&recipe.tag);
        }

        // Priority (v361+) - kept for all versions above, matches
        // CraftingDataSerializer_v685/v748: priority is never removed.
        if version >= 361 {
            buf.write_var_int(recipe.priority);
        }

        // RecipeUnlockingRequirement: added at v685 for exact SHAPELESS, extended to also
        // cover SHULKER_BOX at v748 (CraftingDataSerializer_v685/v748.writeShapelessRecipe).
        // v2168 additionally writes an explicit presence bool before the requirement itself
        // (CraftingDataSerializer_v2168.writeShapelessRecipe) - redundant with the type/version
        // check here, but the reader expects it on the wire regardless.
        let has_requirement = Self::shapeless_has_requirement(recipe.recipe_type, version);
        if version >= 2168 {
            buf.write_bool(has_requirement);
        }
        if has_requirement {
            recipe.requirement.write(buf, version)?;
        }

        // Net ID (v361+)
        if version >= 361 {
            buf.write_unsigned_var_int(recipe.net_id);
        }
        Ok(())
    }

    fn write_shaped_recipe(&self, buf: &mut BytesMut, recipe: &RecipeData, version: i32) -> Result<(), ProtocolError> {
        // Recipe ID (v361+)
        if version >= 361 {
            buf.write_string(&recipe.recipe_id);
        }

        // Dimensions
        buf.write_var_int(recipe.width);
        buf.write_var_int(recipe.height);

        // Inputs: width * height items. Pre-v2168 has no length prefix at all (the count is
        // implied by width*height); v2168 adds an explicit VarInt count prefix
        // (`helper.readArray`/`writeArray` in CraftingDataSerializer_v2168), which must still
        // equal width*height (the reader throws otherwise).
        let expected_count = (recipe.width * recipe.height) as usize;
        if version >= 2168 {
            buf.write_unsigned_var_int(expected_count as u32);
        }
        for i in 0..expected_count {
            let input = recipe.inputs.get(i).cloned().unwrap_or_default();
            self.write_recipe_item(buf, &input, version)?;
        }

        // Outputs - see the matching comment in write_shapeless_recipe: this is the
        // version-aware "ItemInstance" format (writeItemInstance), not the fixed "Item" format.
        buf.write_unsigned_var_int(recipe.outputs.len() as u32);
        for output in &recipe.outputs {
            output.serialize_item_instance(buf, version);
        }

        // UUID
        write_uuid(buf, &recipe.uuid);

        // Tag (v354+)
        if version >= 354 {
            buf.write_string(&recipe.tag);
        }

        // Priority (v361+) - kept for all versions above. CraftingDataSerializer never removes
        // this field for SHAPED recipes (only CraftingDataSerializer_v748 changes SHAPELESS).
        if version >= 361 {
            buf.write_var_int(recipe.priority);
        }

        // Assume symmetry (v671+)
        if version >= 671 {
            buf.write_bool(recipe.assume_symmetry);
        }

        // RecipeUnlockingRequirement: added at v685 for exact SHAPED (CraftingDataSerializer_v685
        // never extends this to SHAPED_CHEMISTRY, unlike SHAPELESS -> SHULKER_BOX at v748).
        // v2168 additionally writes an explicit presence bool before the requirement itself.
        let has_requirement = Self::shaped_has_requirement(recipe.recipe_type, version);
        if version >= 2168 {
            buf.write_bool(has_requirement);
        }
        if has_requirement {
            recipe.requirement.write(buf, version)?;
        }

        // Net ID (v361+)
        if version >= 361 {
            buf.write_unsigned_var_int(recipe.net_id);
        }
        Ok(())
    }

    /// Whether a SHAPELESS-family recipe carries a `RecipeUnlockingRequirement` at this version.
    ///
    /// Ported from `CraftingDataSerializer_v685`/`_v748`'s `type == SHAPELESS` /
    /// `type == SHAPELESS || type == SHULKER_BOX` checks. `SHAPELESS_CHEMISTRY` never gets one.
    fn shapeless_has_requirement(recipe_type: CraftingDataType, version: i32) -> bool {
        match recipe_type {
            CraftingDataType::Shapeless => version >= RECIPE_UNLOCKING_REQUIREMENT_VERSION,
            CraftingDataType::ShulkerBox => version >= SHULKER_BOX_UNLOCKING_REQUIREMENT_VERSION,
            _ => false,
        }
    }

    /// Whether a SHAPED-family recipe carries a `RecipeUnlockingRequirement` at this version.
    ///
    /// Ported from `CraftingDataSerializer_v685`'s `type == SHAPED` check. `SHAPED_CHEMISTRY`
    /// never gets one.
    fn shaped_has_requirement(recipe_type: CraftingDataType, version: i32) -> bool {
        matches!(recipe_type, CraftingDataType::Shaped) && version >= RECIPE_UNLOCKING_REQUIREMENT_VERSION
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

    /// Write a smithing recipe (SMITHING_TRANSFORM or SMITHING_TRIM).
    ///
    /// `recipe.inputs` must contain exactly `[template, base, addition]` in that order, matching
    /// `SmithingTransformRecipeData`/`SmithingTrimRecipeData`'s field order (ported from
    /// `CraftingDataSerializer_v582.{read,write}SmithingTransformRecipe`/
    /// `{read,write}SmithingTrimRecipe`). SMITHING_TRIM has no result item (its output is just
    /// the transformed base item, not sent over the wire) - only SMITHING_TRANSFORM writes one.
    fn write_smithing_recipe(&self, buf: &mut BytesMut, recipe: &RecipeData, version: i32) -> Result<(), ProtocolError> {
        buf.write_string(&recipe.recipe_id);

        // Template, base, addition ingredients (air/empty if not specified)
        for i in 0..3 {
            let item = recipe
                .inputs
                .get(i)
                .cloned()
                .unwrap_or_else(ItemDescriptorWithCount::empty);
            self.write_recipe_item(buf, &item, version)?;
        }

        // Result item - SMITHING_TRANSFORM only, SMITHING_TRIM has no result field. Written via
        // `writeItemInstance` (CraftingDataSerializer_v582.writeSmithingTransformRecipe) - the
        // same version-aware format as shaped/shapeless outputs, not the fixed "Item" format.
        if recipe.recipe_type == CraftingDataType::SmithingTransform {
            let result = recipe.outputs.first().cloned().unwrap_or_else(ItemData::air);
            result.serialize_item_instance(buf, version);
        }

        // Tag and net ID
        buf.write_string(&recipe.tag);
        buf.write_unsigned_var_int(recipe.net_id);
        Ok(())
    }

    /// Write a recipe ingredient. Uses the `v554`+ item descriptor format for all versions this
    /// crate actually serves; falls back to the legacy plain-`ItemData` format (as a
    /// `DefaultDescriptor`-equivalent, no NBT/can-place/can-break) for the `v291` codec identity,
    /// since `CraftingDataPacket` predates `ItemDescriptorWithCount` entirely at that version.
    fn write_recipe_item(&self, buf: &mut BytesMut, item: &ItemDescriptorWithCount, version: i32) -> Result<(), ProtocolError> {
        if version >= INGREDIENT_DESCRIPTOR_VERSION {
            write_ingredient(buf, item, version)?;
        } else {
            legacy_item_data(item).serialize_v291(buf);
        }
        Ok(())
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

        // Outputs - "ItemInstance" format (readItemInstance), version-aware. See the matching
        // comment in write_shapeless_recipe.
        let output_count = buf.read_unsigned_var_int()? as usize;
        let mut outputs = Vec::with_capacity(output_count);
        for _ in 0..output_count {
            outputs.push(ItemData::deserialize_item_instance(buf, version)?);
        }

        // UUID
        let uuid = read_uuid(buf)?;

        // Tag (v354+)
        let tag = if version >= 354 {
            buf.read_string()?
        } else {
            String::new()
        };

        // Priority (v361+) - never removed for SHAPELESS (see write_shapeless_recipe).
        let priority = if version >= 361 {
            buf.read_var_int()?
        } else {
            0
        };

        // RecipeUnlockingRequirement (v685+ for SHAPELESS, v748+ also for SHULKER_BOX). v2168
        // reads an explicit presence bool before the requirement itself.
        let has_requirement = if version >= 2168 {
            buf.read_bool()?
        } else {
            Self::shapeless_has_requirement(recipe_type, version)
        };
        let requirement = if has_requirement {
            RecipeUnlockingRequirement::read(buf, version)?
        } else {
            RecipeUnlockingRequirement::invalid()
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
            requirement,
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

        // Inputs (width * height items). v2168 adds an explicit VarInt count prefix that must
        // equal width*height.
        let input_count = if version >= 2168 {
            let prefixed_count = buf.read_unsigned_var_int()? as usize;
            let expected = (width * height) as usize;
            if prefixed_count != expected {
                return Err(ProtocolError::DeserializeError(format!(
                    "CraftingDataPacket shaped recipe input count {prefixed_count} != width*height {expected}"
                )));
            }
            prefixed_count
        } else {
            (width * height) as usize
        };
        let mut inputs = Vec::with_capacity(input_count);
        for _ in 0..input_count {
            inputs.push(Self::read_recipe_item(buf, version)?);
        }

        // Outputs - "ItemInstance" format (readItemInstance), version-aware. See the matching
        // comment in write_shapeless_recipe.
        let output_count = buf.read_unsigned_var_int()? as usize;
        let mut outputs = Vec::with_capacity(output_count);
        for _ in 0..output_count {
            outputs.push(ItemData::deserialize_item_instance(buf, version)?);
        }

        // UUID
        let uuid = read_uuid(buf)?;

        // Tag (v354+)
        let tag = if version >= 354 {
            buf.read_string()?
        } else {
            String::new()
        };

        // Priority (v361+) - never removed for SHAPED (see write_shaped_recipe).
        let priority = if version >= 361 {
            buf.read_var_int()?
        } else {
            0
        };

        // Assume symmetry (v671+)
        let assume_symmetry = if version >= 671 {
            buf.read_bool()?
        } else {
            false
        };

        // RecipeUnlockingRequirement (v685+ for exact SHAPED only). v2168 reads an explicit
        // presence bool before the requirement itself.
        let has_requirement = if version >= 2168 {
            buf.read_bool()?
        } else {
            Self::shaped_has_requirement(recipe_type, version)
        };
        let requirement = if has_requirement {
            RecipeUnlockingRequirement::read(buf, version)?
        } else {
            RecipeUnlockingRequirement::invalid()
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
            width,
            height,
            inputs,
            outputs,
            assume_symmetry,
            requirement,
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

    /// Read a smithing recipe (SMITHING_TRANSFORM or SMITHING_TRIM).
    ///
    /// Produces `inputs == [template, base, addition]`, matching `write_smithing_recipe`.
    /// SMITHING_TRIM has no result item on the wire (see `write_smithing_recipe`).
    fn read_smithing_recipe(
        buf: &mut Bytes,
        recipe_type: CraftingDataType,
        version: i32,
    ) -> Result<RecipeData, ProtocolError> {
        let recipe_id = buf.read_string()?;

        // Template, base, addition ingredients
        let mut inputs = Vec::with_capacity(3);
        for _ in 0..3 {
            inputs.push(Self::read_recipe_item(buf, version)?);
        }

        // Result - SMITHING_TRANSFORM only, "ItemInstance" format (see write_smithing_recipe).
        let outputs = if recipe_type == CraftingDataType::SmithingTransform {
            vec![ItemData::deserialize_item_instance(buf, version)?]
        } else {
            Vec::new()
        };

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
            outputs,
            ..Default::default()
        })
    }

    /// Read a recipe ingredient. Mirrors `write_recipe_item`'s version gating.
    fn read_recipe_item(buf: &mut Bytes, version: i32) -> Result<ItemDescriptorWithCount, ProtocolError> {
        if version >= INGREDIENT_DESCRIPTOR_VERSION {
            read_ingredient(buf, version)
        } else {
            let item = ItemData::deserialize_v291(buf)?;
            Ok(from_legacy_item_data(&item))
        }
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

/// Degrade an [`ItemDescriptorWithCount`] to the legacy plain-`ItemData` ingredient format used
/// before `v554` (`DefaultDescriptor`-equivalent only; non-`Default` descriptors have no legacy
/// representation and degrade to air, since no client that old could ever produce them).
fn legacy_item_data(item: &ItemDescriptorWithCount) -> ItemData {
    match &item.descriptor {
        ItemDescriptor::Default { item_id, aux_value, .. } if *item_id != 0 => {
            ItemData::new(*item_id, item.count.clamp(0, u16::MAX as i32) as u16, *aux_value)
        }
        _ => ItemData::air(),
    }
}

/// Inverse of [`legacy_item_data`], used when reading a `<v554` `CraftingDataPacket`.
fn from_legacy_item_data(item: &ItemData) -> ItemDescriptorWithCount {
    if item.runtime_id == 0 || item.count == 0 {
        ItemDescriptorWithCount::empty()
    } else {
        ItemDescriptorWithCount::default_item(item.runtime_id, item.damage, item.count as i32)
    }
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
    fn test_v2168_uses_split_untagged_arrays_not_combined_tagged_array() {
        // Regression test for the bug that made every real v2168 client (and the
        // gophertunnel probe) fail to decode CraftingDataPacket: v2168 writes 8 separate,
        // untagged per-category arrays (CraftingDataSerializer_v2168.serialize), not one
        // combined array with a leading CraftingDataType VarInt tag per recipe (the v291..v748
        // format). One recipe of each of the first three wire categories (shaped, shapeless,
        // multi) is enough to distinguish the two layouts unambiguously.
        let mut packet = CraftingDataPacket::new();
        packet.crafting_data.push(RecipeData::shaped(
            1,
            1,
            vec![ItemDescriptorWithCount::default_item_with_identifier(1, 0, "minecraft:stone", 1)],
            vec![ItemData::new(2, 1, 0)],
            Uuid::nil(),
        ));
        packet.crafting_data.push(RecipeData::shapeless(
            vec![ItemDescriptorWithCount::default_item_with_identifier(3, 0, "minecraft:dirt", 1)],
            vec![ItemData::new(4, 1, 0)],
            Uuid::nil(),
        ));
        packet.crafting_data.push(RecipeData::multi(Uuid::nil()));

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();
        let bytes = buf.freeze();

        // The combined-tagged-array layout would start with a VarInt array count of 3
        // (encoded 0x03) followed immediately by a CraftingDataType tag byte. The split
        // layout instead starts with the shaped-array count (1 shaped recipe -> 0x01),
        // which must NOT be followed by anything resembling a second top-level count of 3 -
        // concretely, byte 0 must be 1 (one shaped recipe), not 3 (three combined recipes).
        assert_eq!(
            bytes[0], 1,
            "expected the v2168 shaped-recipe array's own count (1), not a combined \
             3-recipe array count - CraftingDataPacket is still using the pre-2168 layout"
        );

        let mut read_buf = bytes;
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty(), "trailing bytes left after decode");
        assert_eq!(decoded.crafting_data.len(), 3);
        assert_eq!(decoded.crafting_data[0].recipe_type, CraftingDataType::Shaped);
        assert_eq!(decoded.crafting_data[1].recipe_type, CraftingDataType::Shapeless);
        assert_eq!(decoded.crafting_data[2].recipe_type, CraftingDataType::Multi);
        assert!(decoded.clean_recipes == packet.clean_recipes);
    }

    #[test]
    fn test_v2168_recipe_order_independent_of_input_order() {
        // Recipes fed in in reverse category order (multi, shapeless, shaped) must still
        // round-trip correctly, since v2168 groups by category on the wire regardless of
        // the order recipes were pushed in.
        let mut packet = CraftingDataPacket::new();
        packet.crafting_data.push(RecipeData::multi(Uuid::nil()));
        packet.crafting_data.push(RecipeData::shapeless(
            vec![ItemDescriptorWithCount::default_item_with_identifier(3, 0, "minecraft:dirt", 1)],
            vec![ItemData::new(4, 1, 0)],
            Uuid::nil(),
        ));
        packet.crafting_data.push(RecipeData::shaped(
            1,
            1,
            vec![ItemDescriptorWithCount::default_item_with_identifier(1, 0, "minecraft:stone", 1)],
            vec![ItemData::new(2, 1, 0)],
            Uuid::nil(),
        ));

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();
        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());
        assert_eq!(decoded.crafting_data.len(), 3);
        // Wire order is always shaped, shapeless, multi regardless of push order.
        assert_eq!(decoded.crafting_data[0].recipe_type, CraftingDataType::Shaped);
        assert_eq!(decoded.crafting_data[1].recipe_type, CraftingDataType::Shapeless);
        assert_eq!(decoded.crafting_data[2].recipe_type, CraftingDataType::Multi);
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

    // === Ingredient descriptor version boundary (< v554 legacy ItemData vs >= v554
    // ItemDescriptorWithCount) - see `INGREDIENT_DESCRIPTOR_VERSION`. ===

    #[test]
    fn test_roundtrip_v400_legacy_ingredient_format() {
        // Between v354 (tag) and v554 (ingredient descriptors): ingredients still use the
        // legacy plain-ItemData format.
        let ingredient = ItemDescriptorWithCount::default_item(5, 0, 1);
        let mut recipe = RecipeData::shapeless(
            vec![ingredient],
            vec![ItemData::new(10, 1, 0)],
            Uuid::from_u64_pair(1, 2),
        );
        recipe.recipe_id = "test:legacy".to_string();
        recipe.tag = "crafting_table".to_string();
        recipe.priority = 0;
        recipe.net_id = 7;

        let mut packet = CraftingDataPacket::new();
        packet.crafting_data.push(recipe);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 400).unwrap();
        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 400).unwrap();

        assert_eq!(decoded.crafting_data.len(), 1);
        let recipe = &decoded.crafting_data[0];
        assert_eq!(recipe.inputs.len(), 1);
        assert_eq!(
            recipe.inputs[0].descriptor,
            ItemDescriptor::Default {
                item_id: 5,
                aux_value: 0,
                identifier: None,
            }
        );
        assert_eq!(recipe.net_id, 7);
    }

    #[test]
    fn test_roundtrip_v554_shapeless_ingredient_descriptor() {
        let ingredient = ItemDescriptorWithCount::default_item(42, 3, 1);
        let mut recipe = RecipeData::shapeless(
            vec![ingredient.clone()],
            vec![ItemData::new(99, 1, 0)],
            Uuid::from_u64_pair(10, 20),
        );
        recipe.recipe_id = "test:shapeless".to_string();
        recipe.tag = "crafting_table".to_string();
        recipe.net_id = 5;

        let mut packet = CraftingDataPacket::new();
        packet.crafting_data.push(recipe);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 554).unwrap();
        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 554).unwrap();

        let recipe = &decoded.crafting_data[0];
        assert_eq!(recipe.inputs.len(), 1);
        assert_eq!(recipe.inputs[0], ingredient);
        // No RecipeUnlockingRequirement below v685.
        assert_eq!(recipe.requirement.context, UnlockingContext::None);
        assert!(recipe.requirement.ingredients.is_empty());
        assert_eq!(recipe.net_id, 5);
    }

    #[test]
    fn test_roundtrip_v685_shapeless_with_requirement_ingredients() {
        let mut recipe = RecipeData::shapeless(
            vec![ItemDescriptorWithCount::default_item(1, 0, 1)],
            vec![ItemData::new(2, 1, 0)],
            Uuid::from_u64_pair(1, 1),
        );
        recipe.recipe_id = "test:shapeless_req".to_string();
        recipe.requirement = RecipeUnlockingRequirement {
            context: UnlockingContext::None,
            ingredients: vec![ItemDescriptorWithCount::default_item(3, 0, 1)],
        };
        recipe.net_id = 9;

        let mut packet = CraftingDataPacket::new();
        packet.crafting_data.push(recipe);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 685).unwrap();
        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 685).unwrap();

        let recipe = &decoded.crafting_data[0];
        assert_eq!(recipe.requirement.context, UnlockingContext::None);
        assert_eq!(recipe.requirement.ingredients.len(), 1);
        assert_eq!(
            recipe.requirement.ingredients[0].descriptor,
            ItemDescriptor::Default {
                item_id: 3,
                aux_value: 0,
                identifier: None,
            }
        );
        assert_eq!(recipe.net_id, 9);
    }

    #[test]
    fn test_roundtrip_v685_shapeless_always_unlocked_no_ingredient_list() {
        // When context != NONE, the ingredient list is not written/read at all.
        let mut recipe = RecipeData::shapeless(
            vec![ItemDescriptorWithCount::default_item(1, 0, 1)],
            vec![ItemData::new(2, 1, 0)],
            Uuid::from_u64_pair(1, 1),
        );
        recipe.requirement = RecipeUnlockingRequirement {
            context: UnlockingContext::AlwaysUnlocked,
            ingredients: Vec::new(),
        };
        recipe.net_id = 1;

        let mut packet = CraftingDataPacket::new();
        packet.crafting_data.push(recipe);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 685).unwrap();
        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 685).unwrap();

        let recipe = &decoded.crafting_data[0];
        assert_eq!(recipe.requirement.context, UnlockingContext::AlwaysUnlocked);
        assert!(recipe.requirement.ingredients.is_empty());
    }

    #[test]
    fn test_roundtrip_v685_shapeless_chemistry_never_has_requirement() {
        // SHAPELESS_CHEMISTRY never gets a RecipeUnlockingRequirement, even at v685+.
        let mut recipe = RecipeData::shapeless(
            vec![ItemDescriptorWithCount::default_item(1, 0, 1)],
            vec![ItemData::new(2, 1, 0)],
            Uuid::from_u64_pair(1, 1),
        );
        recipe.recipe_type = CraftingDataType::ShapelessChemistry;
        recipe.net_id = 1;

        let mut packet = CraftingDataPacket::new();
        packet.crafting_data.push(recipe);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 685).unwrap();
        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 685).unwrap();

        assert_eq!(decoded.crafting_data[0].net_id, 1);
        assert_eq!(
            decoded.crafting_data[0].requirement.context,
            UnlockingContext::None
        );
    }

    #[test]
    fn test_roundtrip_v748_shulker_box_requirement() {
        // SHULKER_BOX only gains RecipeUnlockingRequirement at v748, not v685.
        let mut recipe = RecipeData::shapeless(
            vec![ItemDescriptorWithCount::default_item(1, 0, 1)],
            vec![ItemData::new(2, 1, 0)],
            Uuid::from_u64_pair(1, 1),
        );
        recipe.recipe_type = CraftingDataType::ShulkerBox;
        recipe.requirement = RecipeUnlockingRequirement {
            context: UnlockingContext::PlayerInWater,
            ingredients: Vec::new(),
        };
        recipe.net_id = 4;

        let mut packet = CraftingDataPacket::new();
        packet.crafting_data.push(recipe.clone());

        // At v685, SHULKER_BOX doesn't have the requirement field yet.
        let mut buf685 = BytesMut::new();
        packet.serialize(&mut buf685, 685).unwrap();
        let mut read685 = buf685.freeze();
        let decoded685 = CraftingDataPacket::deserialize(&mut read685, 685).unwrap();
        assert_eq!(decoded685.crafting_data[0].net_id, 4);
        assert_eq!(
            decoded685.crafting_data[0].requirement.context,
            UnlockingContext::None
        );

        // At v748, SHULKER_BOX carries the requirement.
        let mut buf748 = BytesMut::new();
        packet.serialize(&mut buf748, 748).unwrap();
        let mut read748 = buf748.freeze();
        let decoded748 = CraftingDataPacket::deserialize(&mut read748, 748).unwrap();
        assert_eq!(
            decoded748.crafting_data[0].requirement.context,
            UnlockingContext::PlayerInWater
        );
        assert_eq!(decoded748.crafting_data[0].net_id, 4);
    }

    #[test]
    fn test_roundtrip_v2168_shapeless_requirement_varint_context_and_presence_bool() {
        // v2168 encodes the requirement context as a VarInt (not a fixed byte) and adds an
        // explicit has-requirement presence bool before the requirement itself.
        let mut recipe = RecipeData::shapeless(
            vec![ItemDescriptorWithCount::default_item_with_identifier(1, 0, "minecraft:stone", 1)],
            vec![ItemData::new(2, 1, 0)],
            Uuid::from_u64_pair(1, 1),
        );
        recipe.requirement = RecipeUnlockingRequirement {
            context: UnlockingContext::PlayerHasManyItems,
            ingredients: Vec::new(),
        };
        recipe.net_id = 3;

        let mut packet = CraftingDataPacket::new();
        packet.crafting_data.push(recipe);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();
        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        let recipe = &decoded.crafting_data[0];
        assert_eq!(recipe.requirement.context, UnlockingContext::PlayerHasManyItems);
        assert!(recipe.requirement.ingredients.is_empty());
        assert_eq!(recipe.net_id, 3);
    }

    #[test]
    fn test_roundtrip_v2168_shapeless_requirement_none_has_ingredients() {
        let mut recipe = RecipeData::shapeless(
            vec![ItemDescriptorWithCount::default_item_with_identifier(1, 0, "minecraft:stone", 1)],
            vec![ItemData::new(2, 1, 0)],
            Uuid::from_u64_pair(1, 1),
        );
        recipe.requirement = RecipeUnlockingRequirement {
            context: UnlockingContext::None,
            ingredients: vec![ItemDescriptorWithCount::default_item_with_identifier(5, 0, "minecraft:dirt", 1)],
        };
        recipe.net_id = 6;

        let mut packet = CraftingDataPacket::new();
        packet.crafting_data.push(recipe);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();
        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        let recipe = &decoded.crafting_data[0];
        assert_eq!(recipe.requirement.context, UnlockingContext::None);
        assert_eq!(recipe.requirement.ingredients.len(), 1);
        assert_eq!(
            recipe.requirement.ingredients[0].descriptor,
            ItemDescriptor::Default {
                item_id: 0,
                aux_value: 0,
                identifier: Some("minecraft:dirt".to_string()),
            }
        );
    }

    #[test]
    fn test_v2168_shaped_input_count_mismatch_errors() {
        // A corrupted/mismatched input-count prefix must be rejected, matching Java's
        // IllegalStateException check in CraftingDataSerializer_v2168.readShapedRecipe.
        let mut buf = BytesMut::new();
        buf.write_string("test:mismatch");
        buf.write_var_int(2); // width
        buf.write_var_int(2); // height
        buf.write_unsigned_var_int(3); // wrong: should be width*height == 4

        let mut read_buf = buf.freeze();
        let result = CraftingDataPacket::read_shaped_recipe(&mut read_buf, CraftingDataType::Shaped, 2168);
        assert!(matches!(result, Err(ProtocolError::DeserializeError(_))));
    }

    #[test]
    fn test_roundtrip_v685_shaped_priority_and_requirement() {
        let mut recipe = RecipeData::shaped(
            2,
            2,
            vec![
                ItemDescriptorWithCount::default_item_with_identifier(1, 0, "minecraft:stone", 1),
                ItemDescriptorWithCount::empty(),
                ItemDescriptorWithCount::empty(),
                ItemDescriptorWithCount::default_item_with_identifier(2, 0, "minecraft:dirt", 1),
            ],
            vec![ItemData::new(3, 1, 0)],
            Uuid::from_u64_pair(5, 5),
        );
        recipe.recipe_id = "test:shaped".to_string();
        recipe.priority = 7;
        recipe.assume_symmetry = true;
        recipe.requirement = RecipeUnlockingRequirement {
            context: UnlockingContext::None,
            ingredients: vec![ItemDescriptorWithCount::default_item_with_identifier(9, 0, "minecraft:cobblestone", 1)],
        };
        recipe.net_id = 11;

        let mut packet = CraftingDataPacket::new();
        packet.crafting_data.push(recipe);

        // Regression test for the "priority removed at v748" bug: verify priority survives a
        // round trip at v924 (the server's DEFAULT_BEDROCK_PROTOCOL), well above 748. Also
        // covers v2168's explicit has-requirement bool, VarInt requirement context, and
        // count-prefixed shaped inputs.
        for version in [685, 924, 2168] {
            let mut buf = BytesMut::new();
            packet.serialize(&mut buf, version).unwrap();
            let mut read_buf = buf.freeze();
            let decoded = CraftingDataPacket::deserialize(&mut read_buf, version).unwrap();
            assert!(read_buf.is_empty(), "no trailing bytes at version {version}");

            let recipe = &decoded.crafting_data[0];
            assert_eq!(recipe.priority, 7, "priority must survive at version {version}");
            assert!(recipe.assume_symmetry);
            assert_eq!(recipe.requirement.context, UnlockingContext::None);
            assert_eq!(recipe.requirement.ingredients.len(), 1);
            assert_eq!(recipe.inputs.len(), 4);
            // v2168 encodes DEFAULT descriptors by string identifier, not runtime ID (and this
            // crate has no item registry to resolve the identifier back to a runtime ID on
            // decode - see read_ingredient_v2168's doc), so item_id/identifier diverge from the
            // pre-2168 wire format at that version specifically.
            if version >= 2168 {
                assert_eq!(
                    recipe.inputs[0].descriptor,
                    ItemDescriptor::Default {
                        item_id: 0,
                        aux_value: 0,
                        identifier: Some("minecraft:stone".to_string()),
                    }
                );
            } else {
                assert_eq!(
                    recipe.inputs[0].descriptor,
                    ItemDescriptor::Default {
                        item_id: 1,
                        aux_value: 0,
                        identifier: None,
                    }
                );
            }
            assert!(recipe.inputs[1].is_empty());
            assert_eq!(recipe.net_id, 11);
        }
    }

    #[test]
    fn test_roundtrip_v685_shaped_chemistry_never_has_requirement() {
        let mut recipe = RecipeData::shaped(
            1,
            1,
            vec![ItemDescriptorWithCount::default_item(1, 0, 1)],
            vec![ItemData::new(2, 1, 0)],
            Uuid::from_u64_pair(1, 1),
        );
        recipe.recipe_type = CraftingDataType::ShapedChemistry;
        recipe.priority = 3;
        recipe.net_id = 1;

        let mut packet = CraftingDataPacket::new();
        packet.crafting_data.push(recipe);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 924).unwrap();
        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 924).unwrap();

        assert_eq!(decoded.crafting_data[0].priority, 3);
        assert_eq!(
            decoded.crafting_data[0].requirement.context,
            UnlockingContext::None
        );
    }

    // === Smithing recipes (v582+ ingredient-descriptor format, template/base/addition order) ===

    #[test]
    fn test_roundtrip_v582_smithing_transform() {
        let mut recipe = RecipeData {
            recipe_type: CraftingDataType::SmithingTransform,
            recipe_id: "test:smithing".to_string(),
            tag: "smithing_table".to_string(),
            net_id: 3,
            inputs: vec![
                ItemDescriptorWithCount::default_item(100, 0, 1), // template
                ItemDescriptorWithCount::default_item(101, 0, 1), // base
                ItemDescriptorWithCount::default_item(102, 0, 1), // addition
            ],
            outputs: vec![ItemData::new(103, 1, 0)],
            ..Default::default()
        };
        recipe.priority = 0;

        let mut packet = CraftingDataPacket::new();
        packet.crafting_data.push(recipe);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 582).unwrap();
        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 582).unwrap();

        let recipe = &decoded.crafting_data[0];
        assert_eq!(recipe.inputs.len(), 3);
        assert_eq!(
            recipe.inputs[0].descriptor,
            ItemDescriptor::Default {
                item_id: 100,
                aux_value: 0,
                identifier: None,
            }
        );
        assert_eq!(
            recipe.inputs[2].descriptor,
            ItemDescriptor::Default {
                item_id: 102,
                aux_value: 0,
                identifier: None,
            }
        );
        assert_eq!(recipe.outputs.len(), 1);
        assert_eq!(recipe.outputs[0].runtime_id, 103);
        assert_eq!(recipe.net_id, 3);
    }

    #[test]
    fn test_roundtrip_v582_smithing_trim_no_result() {
        let recipe = RecipeData {
            recipe_type: CraftingDataType::SmithingTrim,
            recipe_id: "test:trim".to_string(),
            tag: "smithing_table".to_string(),
            net_id: 8,
            inputs: vec![
                ItemDescriptorWithCount::item_tag("minecraft:trim_templates", 1),
                ItemDescriptorWithCount::item_tag("minecraft:trimmable_armors", 1),
                ItemDescriptorWithCount::item_tag("minecraft:trim_materials", 1),
            ],
            // SMITHING_TRIM never has an output on the wire, even if one is set here.
            outputs: vec![ItemData::new(999, 1, 0)],
            ..Default::default()
        };

        let mut packet = CraftingDataPacket::new();
        packet.crafting_data.push(recipe);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 582).unwrap();
        let mut read_buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut read_buf, 582).unwrap();

        let recipe = &decoded.crafting_data[0];
        assert_eq!(recipe.inputs.len(), 3);
        assert_eq!(
            recipe.inputs[0].descriptor,
            ItemDescriptor::ItemTag {
                item_tag: "minecraft:trim_templates".to_string()
            }
        );
        // No output was serialized for SMITHING_TRIM, so nothing is decoded either.
        assert!(recipe.outputs.is_empty());
        assert_eq!(recipe.net_id, 8);
    }
}
