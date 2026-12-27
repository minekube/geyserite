//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CraftingDataPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CraftingDataPacket.java

use crate::wire::prelude::*;
use bytes::{Bytes, BytesMut};
use uuid::Uuid;

use super::item_descriptor::ItemDescriptorWithCount;
use crate::types::{ItemData, ProtocolError, ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{limits, read_entries, read_len, write_list, Codec, ItemInstance, List, VarInt, U8};

wire_enum! {
    pub enum UnlockingContext {
        None = 0,
        AlwaysUnlocked = 1,
        PlayerInWater = 2,
        PlayerHasManyItems = 3,
    }
}

/// When a recipe appears in the recipe book. The ingredients only count without a context.
#[derive(Debug, Clone, Default)]
pub struct RecipeUnlockingRequirement {
    pub context: UnlockingContext,
    pub ingredients: Vec<ItemDescriptorWithCount>,
}

impl RecipeUnlockingRequirement {
    /// `RecipeUnlockingRequirement.INVALID`
    pub fn invalid() -> Self {
        Self::default()
    }
}

/// `writeRequirement`
impl Wire for RecipeUnlockingRequirement {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        let has_ingredients = self.context == UnlockingContext::None;
        if version >= 2168 {
            VarInt::write(&self.context, buf, version)?;
            buf.write_bool(has_ingredients);
        } else {
            U8::write(&self.context, buf, version)?;
        }
        if has_ingredients {
            self.ingredients.write(buf, version)
        } else {
            Ok(())
        }
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let (context, has_ingredients) = if version >= 2168 {
            (VarInt::read(buf, version)?, buf.read_bool()?)
        } else {
            let context = U8::read(buf, version)?;
            (context, context == UnlockingContext::None)
        };
        let ingredients = if has_ingredients { Wire::read(buf, version)? } else { Vec::new() };
        Ok(Self { context, ingredients })
    }
}

wire_enum! {
    pub enum CraftingDataType {
        Shapeless = 0,
        Shaped = 1,
        /// Not sent since 2168, like [`CraftingDataType::FurnaceData`]
        Furnace = 2,
        FurnaceData = 3,
        Multi = 4,
        ShulkerBox = 5,
        ShapelessChemistry = 6,
        ShapedChemistry = 7,
        SmithingTransform = 8,
        SmithingTrim = 9,
    }
}

impl CraftingDataType {
    /// The lists of 2168, in their order
    const LISTS: [Self; 8] = [
        Self::Shaped,
        Self::Shapeless,
        Self::Multi,
        Self::ShulkerBox,
        Self::ShapelessChemistry,
        Self::ShapedChemistry,
        Self::SmithingTransform,
        Self::SmithingTrim,
    ];

    fn has_requirement(self) -> bool {
        matches!(self, Self::Shapeless | Self::ShulkerBox | Self::Shaped)
    }
}

/// A recipe. Which fields count depends on its type.
#[derive(Debug, Clone, Default)]
pub struct RecipeData {
    pub recipe_type: CraftingDataType,
    pub recipe_id: String,
    pub tag: String,
    pub uuid: Uuid,
    pub priority: i32,
    pub net_id: u32,
    pub width: i32,
    pub height: i32,
    /// Row by row for the shaped ones; template, base and addition for smithing
    pub inputs: Vec<ItemDescriptorWithCount>,
    pub outputs: Vec<ItemData>,
    /// Furnace
    pub input_id: i32,
    /// Furnace
    pub input_data: i32,
    /// Shaped: also matches the mirrored pattern
    pub assume_symmetry: bool,
    pub requirement: RecipeUnlockingRequirement,
}

impl RecipeData {
    pub fn shapeless(inputs: Vec<ItemDescriptorWithCount>, outputs: Vec<ItemData>, uuid: Uuid) -> Self {
        Self { recipe_type: CraftingDataType::Shapeless, inputs, outputs, uuid, ..Self::default() }
    }

    pub fn shaped(
        width: i32,
        height: i32,
        inputs: Vec<ItemDescriptorWithCount>,
        outputs: Vec<ItemData>,
        uuid: Uuid,
    ) -> Self {
        Self { recipe_type: CraftingDataType::Shaped, width, height, inputs, outputs, uuid, ..Self::default() }
    }

    pub fn furnace(input_id: i32, output: ItemData) -> Self {
        Self { recipe_type: CraftingDataType::Furnace, input_id, outputs: vec![output], ..Self::default() }
    }

    pub fn multi(uuid: Uuid) -> Self {
        Self { recipe_type: CraftingDataType::Multi, uuid, ..Self::default() }
    }

    fn input(&self, index: usize) -> ProtocolResult<&ItemDescriptorWithCount> {
        self.inputs
            .get(index)
            .ok_or_else(|| ProtocolError::SerializeError(format!("Recipe {} has no input {index}", self.recipe_id)))
    }

    fn output(&self) -> ProtocolResult<&ItemData> {
        self.outputs
            .first()
            .ok_or_else(|| ProtocolError::SerializeError(format!("Recipe {} has no output", self.recipe_id)))
    }

    /// Everything but the type
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        use CraftingDataType::*;
        match self.recipe_type {
            Shapeless | ShulkerBox | ShapelessChemistry | Shaped | ShapedChemistry => {
                buf.write_string(&self.recipe_id);
                if matches!(self.recipe_type, Shaped | ShapedChemistry) {
                    buf.write_var_int(self.width);
                    buf.write_var_int(self.height);
                    let count = (self.width * self.height) as usize;
                    if version >= 2168 {
                        buf.write_unsigned_var_int(count as u32);
                    }
                    (0..count).try_for_each(|index| self.input(index)?.write(buf, version))?;
                } else {
                    self.inputs.write(buf, version)?;
                }
                List::<ItemInstance>::write(&self.outputs, buf, version)?;
                self.uuid.write(buf, version)?;
                buf.write_string(&self.tag);
                buf.write_var_int(self.priority);
                if matches!(self.recipe_type, Shaped | ShapedChemistry) {
                    buf.write_bool(self.assume_symmetry);
                }
                if version >= 2168 {
                    buf.write_bool(self.recipe_type.has_requirement());
                }
                if self.recipe_type.has_requirement() {
                    self.requirement.write(buf, version)?;
                }
            }
            Furnace | FurnaceData => {
                buf.write_var_int(self.input_id);
                if self.recipe_type == FurnaceData {
                    buf.write_var_int(self.input_data);
                }
                ItemInstance::write(self.output()?, buf, version)?;
                buf.write_string(&self.tag);
                return Ok(());
            }
            Multi => self.uuid.write(buf, version)?,
            SmithingTransform | SmithingTrim => {
                buf.write_string(&self.recipe_id);
                (0..3).try_for_each(|index| self.input(index)?.write(buf, version))?;
                if self.recipe_type == SmithingTransform {
                    ItemInstance::write(self.output()?, buf, version)?;
                }
                buf.write_string(&self.tag);
            }
        }
        buf.write_unsigned_var_int(self.net_id);
        Ok(())
    }

    fn read(recipe_type: CraftingDataType, buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        use CraftingDataType::*;
        let mut recipe = Self { recipe_type, ..Self::default() };
        match recipe_type {
            Shapeless | ShulkerBox | ShapelessChemistry | Shaped | ShapedChemistry => {
                recipe.recipe_id = buf.read_string()?;
                if matches!(recipe_type, Shaped | ShapedChemistry) {
                    recipe.width = buf.read_var_int()?;
                    recipe.height = buf.read_var_int()?;
                    let count = recipe.width.checked_mul(recipe.height).and_then(|count| usize::try_from(count).ok());
                    let count = count.ok_or_else(|| {
                        ProtocolError::DeserializeError(format!("Recipe of {}x{}", recipe.width, recipe.height))
                    })?;
                    if version >= 2168 && buf.read_unsigned_var_int()? as usize != count {
                        return Err(ProtocolError::DeserializeError(format!(
                            "Recipe {} needs {count} inputs",
                            recipe.recipe_id
                        )));
                    }
                    recipe.inputs = read_entries(buf, count, |buf| Wire::read(buf, version))?;
                } else {
                    recipe.inputs = Wire::read(buf, version)?;
                }
                recipe.outputs = List::<ItemInstance>::read(buf, version)?;
                recipe.uuid = Wire::read(buf, version)?;
                recipe.tag = buf.read_string()?;
                recipe.priority = buf.read_var_int()?;
                if matches!(recipe_type, Shaped | ShapedChemistry) {
                    recipe.assume_symmetry = buf.read_bool()?;
                }
                if if version >= 2168 { buf.read_bool()? } else { recipe_type.has_requirement() } {
                    recipe.requirement = Wire::read(buf, version)?;
                }
            }
            Furnace | FurnaceData => {
                recipe.input_id = buf.read_var_int()?;
                recipe.input_data = if recipe_type == FurnaceData { buf.read_var_int()? } else { -1 };
                recipe.outputs = vec![ItemInstance::read(buf, version)?];
                recipe.tag = buf.read_string()?;
                return Ok(recipe);
            }
            Multi => recipe.uuid = Wire::read(buf, version)?,
            SmithingTransform | SmithingTrim => {
                recipe.recipe_id = buf.read_string()?;
                recipe.inputs = read_entries(buf, 3, |buf| Wire::read(buf, version))?;
                if recipe_type == SmithingTransform {
                    recipe.outputs = vec![ItemInstance::read(buf, version)?];
                }
                recipe.tag = buf.read_string()?;
            }
        }
        recipe.net_id = buf.read_unsigned_var_int()?;
        Ok(recipe)
    }
}

/// One list where every recipe has its type in front. Since 2168 a list per type.
struct Recipes;
impl Codec<Vec<RecipeData>> for Recipes {
    fn write(recipes: &Vec<RecipeData>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version < 2168 {
            return write_list(buf, recipes, |buf, recipe| {
                VarInt::write(&recipe.recipe_type, buf, version)?;
                recipe.write(buf, version)
            });
        }
        for recipe_type in CraftingDataType::LISTS {
            let of_type = || recipes.iter().filter(|recipe| recipe.recipe_type == recipe_type);
            buf.write_unsigned_var_int(of_type().count() as u32);
            of_type().try_for_each(|recipe| recipe.write(buf, version))?;
        }
        Ok(())
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Vec<RecipeData>> {
        if version < 2168 {
            let len = read_len(buf, limits::CLIENTBOUND_LIST)?;
            return read_entries(buf, len, |buf| {
                let recipe_type = VarInt::read(buf, version)?;
                RecipeData::read(recipe_type, buf, version)
            });
        }
        let mut recipes = Vec::new();
        for recipe_type in CraftingDataType::LISTS {
            let len = read_len(buf, limits::CLIENTBOUND_LIST)?;
            recipes.extend(read_entries(buf, len, |buf| RecipeData::read(recipe_type, buf, version))?);
        }
        Ok(recipes)
    }
}

/// A brewing recipe
#[derive(Wire, Debug, Clone, Default)]
pub struct PotionMixData {
    pub input_id: i32,
    pub input_meta: i32,
    pub reagent_id: i32,
    pub reagent_meta: i32,
    pub output_id: i32,
    pub output_meta: i32,
}

/// A brewing recipe that changes the bottle
#[derive(Wire, Debug, Clone, Default)]
pub struct ContainerMixData {
    pub input_id: i32,
    pub reagent_id: i32,
    pub output_id: i32,
}

#[derive(Wire, Debug, Clone, Default)]
pub struct MaterialReducer {
    pub input_id: i32,
    /// Items and how many of them come out
    pub item_counts: Vec<ReducedItem>,
}

#[derive(Wire, Debug, Clone, Default)]
pub struct ReducedItem {
    pub item_id: i32,
    pub count: i32,
}

/// All recipes that the client may use
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 52, internal = true)]
pub struct CraftingDataPacket {
    #[wire(Recipes)]
    pub crafting_data: Vec<RecipeData>,
    #[wire(List<Own, { limits::CLIENTBOUND_LIST }>)]
    pub potion_mix_data: Vec<PotionMixData>,
    #[wire(List<Own, { limits::CLIENTBOUND_LIST }>)]
    pub container_mix_data: Vec<ContainerMixData>,
    #[wire(List<Own, { limits::CLIENTBOUND_LIST }>)]
    pub material_reducers: Vec<MaterialReducer>,
    /// Whether the client forgets the recipes from before
    pub clean_recipes: bool,
}

impl CraftingDataPacket {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_clean(clean_recipes: bool) -> Self {
        Self { clean_recipes, ..Self::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;

    fn packet() -> CraftingDataPacket {
        let stick = || ItemDescriptorWithCount::default_item_with_identifier(300, 0, "minecraft:stick", 1);
        let shapeless =
            RecipeData { net_id: 1, ..RecipeData::shapeless(vec![stick()], vec![ItemData::new(5, 1, 0)], Uuid::nil()) };
        let shaped = RecipeData {
            net_id: 2,
            ..RecipeData::shaped(2, 1, vec![stick(), stick()], vec![ItemData::new(6, 1, 0)], Uuid::nil())
        };
        let smithing = RecipeData {
            recipe_type: CraftingDataType::SmithingTrim,
            inputs: vec![stick(), stick(), stick()],
            net_id: 3,
            ..RecipeData::default()
        };
        CraftingDataPacket { crafting_data: vec![smithing, shapeless, shaped], ..CraftingDataPacket::with_clean(true) }
    }

    fn recipes(version: i32) -> Vec<(CraftingDataType, u32)> {
        let mut buf = BytesMut::new();
        packet().serialize(&mut buf, version).unwrap();
        let mut buf = buf.freeze();
        let decoded = CraftingDataPacket::deserialize(&mut buf, version).unwrap();
        assert!(buf.is_empty() && decoded.clean_recipes);
        decoded.crafting_data.iter().map(|recipe| (recipe.recipe_type, recipe.net_id)).collect()
    }

    #[test]
    fn recipes_are_sorted_into_a_list_per_type_since_2168() {
        use CraftingDataType::*;
        assert_eq!(recipes(1001), [(SmithingTrim, 3), (Shapeless, 1), (Shaped, 2)]);
        assert_eq!(recipes(2168), [(Shaped, 2), (Shapeless, 1), (SmithingTrim, 3)]);
    }

    #[test]
    fn a_shaped_recipe_needs_an_input_for_every_place() {
        let mut packet = packet();
        packet.crafting_data[2].inputs.pop();
        assert!(packet.serialize(&mut BytesMut::new(), 2168).is_err());
        // 65536 x 65536
        let mut huge = Bytes::from_static(&[1, 1, b'a', 0x80, 0x80, 8, 0x80, 0x80, 8, 0]);
        assert!(CraftingDataPacket::deserialize(&mut huge, 2168).is_err());
    }
}
