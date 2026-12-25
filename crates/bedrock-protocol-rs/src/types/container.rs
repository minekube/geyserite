//! The slots of a container, and what it is called in requests
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/ContainerSlotType.java,
//!              org/cloudburstmc/protocol/bedrock/data/inventory/FullContainerName.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data/inventory/ContainerSlotType.java

use bytes::{Bytes, BytesMut};

use super::{ProtocolError, ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{wire_enum, Codec, Wire, WireInt, U8};

wire_enum! {
    pub enum ContainerSlotType {
        AnvilInput = 0,
        AnvilMaterial = 1,
        AnvilResult = 2,
        SmithingTableInput = 3,
        SmithingTableMaterial = 4,
        SmithingTableResult = 5,
        Armor = 6,
        LevelEntity = 7,
        BeaconPayment = 8,
        BrewingInput = 9,
        BrewingResult = 10,
        BrewingFuel = 11,
        HotbarAndInventory = 12,
        CraftingInput = 13,
        CraftingOutput = 14,
        RecipeConstruction = 15,
        RecipeNature = 16,
        RecipeItems = 17,
        RecipeSearch = 18,
        RecipeSearchBar = 19,
        RecipeEquipment = 20,
        RecipeBook = 21,
        EnchantingInput = 22,
        EnchantingMaterial = 23,
        FurnaceFuel = 24,
        FurnaceIngredient = 25,
        FurnaceResult = 26,
        HorseEquip = 27,
        Hotbar = 28,
        Inventory = 29,
        ShulkerBox = 30,
        TradeIngredient1 = 31,
        TradeIngredient2 = 32,
        TradeResult = 33,
        Offhand = 34,
        CompoundCreatorInput = 35,
        CompoundCreatorOutput = 36,
        ElementConstructorOutput = 37,
        MaterialReducerInput = 38,
        MaterialReducerOutput = 39,
        LabTableInput = 40,
        LoomInput = 41,
        LoomDye = 42,
        LoomMaterial = 43,
        LoomResult = 44,
        BlastFurnaceIngredient = 45,
        SmokerIngredient = 46,
        Trade2Ingredient1 = 47,
        Trade2Ingredient2 = 48,
        Trade2Result = 49,
        GrindstoneInput = 50,
        GrindstoneAdditional = 51,
        GrindstoneResult = 52,
        StonecutterInput = 53,
        StonecutterResult = 54,
        CartographyInput = 55,
        CartographyAdditional = 56,
        CartographyResult = 57,
        Barrel = 58,
        Cursor = 59,
        CreatedOutput = 60,
        SmithingTableTemplate = 61,
        Crafter = 62,
        DynamicContainer = 63,
        RecipeFood = 64,
        RecipeBlocks = 65,
        RecipeFurnaceItems = 66,
        DiscPressBlock = 67,
        DiscPressDye = 68,
        DiscPressDisc = 69,
        DiscPressResultPreview = 70,
        VirtualContainer = 71,
        /// Has no id on the wire
        Unknown = 255,
    }
}

impl ContainerSlotType {
    /// `CONTAINER_SLOT_TYPES` of the versions
    fn last(version: i32) -> Self {
        match version {
            2259.. => Self::VirtualContainer,
            2225.. => Self::DiscPressResultPreview,
            944.. => Self::RecipeFurnaceItems,
            _ => Self::DynamicContainer,
        }
    }
}

/// `writeContainerSlotType`
impl Wire for ContainerSlotType {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if *self > Self::last(version) {
            return Err(ProtocolError::SerializeError(format!("No id found for {self:?} in {version}")));
        }
        U8::write(self, buf, version)
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let slot: Self = U8::read(buf, version)?;
        if slot > Self::last(version) {
            return Err(ProtocolError::InvalidEnumValue(slot.to_wire() as i32));
        }
        Ok(slot)
    }
}

/// A container, and which one of the bundles if it is a [`ContainerSlotType::DynamicContainer`]
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FullContainerName {
    pub container: ContainerSlotType,
    pub dynamic_id: Option<u32>,
}

impl FullContainerName {
    pub fn new(container: ContainerSlotType) -> Self {
        Self { container, dynamic_id: None }
    }

    pub fn with_dynamic_id(container: ContainerSlotType, dynamic_id: u32) -> Self {
        Self { container, dynamic_id: Some(dynamic_id) }
    }
}

/// `writeFullContainerName`
impl Wire for FullContainerName {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        self.container.write(buf, version)?;
        self.dynamic_id.write(buf, version)
    }

    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        Ok(Self { container: Wire::read(buf, version)?, dynamic_id: Wire::read(buf, version)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_version_has_its_slots() {
        for (version, last) in [(924, 63), (944, 66), (2193, 66), (2225, 70), (2259, 71)] {
            let read = |id| ContainerSlotType::read(&mut Bytes::from(vec![id]), version);
            assert_eq!(read(last).unwrap().to_wire(), last as i64);
            assert!(read(last + 1).is_err());
            assert!(read(255).is_err());
        }
    }
}
