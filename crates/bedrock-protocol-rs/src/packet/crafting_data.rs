//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CraftingDataPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CraftingDataPacket.java

use crate::wire::prelude::*;
use bytes::{BufMut, Bytes, BytesMut};
use uuid::Uuid;

use super::item_descriptor::ItemDescriptorWithCount;
use crate::types::{ItemData, ProtocolError, ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{read_entries, read_len, limits, write_list, Codec, ItemInstance, List, VarInt, U8};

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
        if has_ingredients { self.ingredients.write(buf, version) } else { Ok(()) }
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

    pub fn shaped(width: i32, height: i32, inputs: Vec<ItemDescriptorWithCount>, outputs: Vec<ItemData>, uuid: Uuid) -> Self {
        Self { recipe_type: CraftingDataType::Shaped, width, height, inputs, outputs, uuid, ..Self::default() }
    }

    pub fn furnace(input_id: i32, output: ItemData) -> Self {
        Self { recipe_type: CraftingDataType::Furnace, input_id, outputs: vec![output], ..Self::default() }
    }

    pub fn multi(uuid: Uuid) -> Self {
        Self { recipe_type: CraftingDataType::Multi, uuid, ..Self::default() }
    }

    fn input(&self, index: usize) -> ProtocolResult<&ItemDescriptorWithCount> {
        self.inputs.get(index).ok_or_else(|| ProtocolError::SerializeError(format!("Recipe {} has no input {index}", self.recipe_id)))
    }

    fn output(&self) -> ProtocolResult<&ItemData> {
        self.outputs.first().ok_or_else(|| ProtocolError::SerializeError(format!("Recipe {} has no output", self.recipe_id)))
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
                    let count = count.ok_or_else(|| ProtocolError::DeserializeError(format!("Recipe of {}x{}", recipe.width, recipe.height)))?;
                    if version >= 2168 && buf.read_unsigned_var_int()? as usize != count {
                        return Err(ProtocolError::DeserializeError(format!("Recipe {} needs {count} inputs", recipe.recipe_id)));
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
    #[wire(super::crafting_data::Recipes)]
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
