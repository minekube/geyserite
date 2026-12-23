//! Inventory slot types and container slot mappings
//!
//! Ported from: org/geysermc/geyser/inventory/SlotType.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/

/// Type of slot in an inventory
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SlotType {
    /// Normal inventory slot
    Normal,
    /// Crafting output slot
    Output,
    /// Crafting grid slot
    CraftingGrid,
    /// Furnace output slot (requires shift-click or full extraction)
    FurnaceOutput,
}

impl Default for SlotType {
    fn default() -> Self {
        Self::Normal
    }
}

/// Bedrock container slot types
/// These map to the ContainerSlotType enum in Bedrock protocol
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContainerSlotType {
    // Player inventory slots
    Hotbar,
    HotbarAndInventory,
    Inventory,
    Armor,
    Offhand,

    // Crafting slots
    CraftingInput,
    CraftingOutput,
    CreatedOutput,

    // Cursor
    Cursor,

    // Container slots
    Container,
    LevelEntity,

    // Specific container slots
    AnvilInput,
    AnvilMaterial,
    AnvilResult,

    SmithingTableTemplate,
    SmithingTableInput,
    SmithingTableMaterial,
    SmithingTableResult,

    EnchantingInput,
    EnchantingMaterial,

    BeaconPayment,

    LoomInput,
    LoomDye,
    LoomMaterial,
    LoomResult,

    CartographyInput,
    CartographyAdditional,
    CartographyResult,

    StonecutterInput,
    StonecutterResult,

    GrindstoneInput,
    GrindstoneAdditional,
    GrindstoneResult,

    BrewingInput,
    BrewingResult,
    BrewingFuel,

    FurnaceFuel,
    FurnaceIngredient,
    FurnaceResult,

    HorseEquip,

    TradeIngredient1,
    TradeIngredient2,
    TradeResult,

    Trade2Ingredient1,
    Trade2Ingredient2,
    Trade2Result,

    Barrel,

    ShulkerBox,

    CrafterLevelEntity,
}

impl ContainerSlotType {
    /// Convert from bedrockrs protocol container slot type
    pub fn from_bedrock_slot_type(bedrock: u32) -> Option<Self> {
        // Mapping based on Bedrock protocol
        match bedrock {
            0 => Some(Self::Inventory),
            1 => Some(Self::Container),
            2 => Some(Self::Armor),
            3 => Some(Self::Hotbar),
            4 => Some(Self::HotbarAndInventory),
            12 => Some(Self::CraftingInput),
            13 => Some(Self::CraftingOutput),
            14 => Some(Self::AnvilInput),
            15 => Some(Self::AnvilMaterial),
            21 => Some(Self::Cursor),
            28 => Some(Self::CreatedOutput),
            33 => Some(Self::EnchantingInput),
            34 => Some(Self::EnchantingMaterial),
            _ => None, // Other slots handled separately
        }
    }

    /// Convert to bedrockrs protocol container slot type value
    pub fn to_bedrock_slot_type(&self) -> u32 {
        match self {
            Self::Inventory => 0,
            Self::Container => 1,
            Self::Armor => 2,
            Self::Hotbar => 3,
            Self::HotbarAndInventory => 4,
            Self::CraftingInput => 12,
            Self::CraftingOutput => 13,
            Self::AnvilInput => 14,
            Self::AnvilMaterial => 15,
            Self::Cursor => 21,
            Self::CreatedOutput => 28,
            Self::EnchantingInput => 33,
            Self::EnchantingMaterial => 34,
            Self::Offhand => 45,
            Self::ShulkerBox => 30,
            // Other slots - use container as default
            _ => 1,
        }
    }
}

/// A Bedrock container slot, combining container type and slot index
///
/// Ported from: org/geysermc/geyser/inventory/BedrockContainerSlot.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/BedrockContainerSlot.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BedrockContainerSlot {
    /// The container type
    pub container: ContainerSlotType,
    /// The slot index within that container
    pub slot: i32,
}

impl BedrockContainerSlot {
    /// Create a new Bedrock container slot
    pub fn new(container: ContainerSlotType, slot: i32) -> Self {
        Self { container, slot }
    }
}

/// Converts Java slot indices to Bedrock container slots for the player inventory
pub fn java_slot_to_bedrock_player(java_slot: i32) -> BedrockContainerSlot {
    // Java player inventory layout:
    // 0: Crafting output
    // 1-4: Crafting grid (2x2)
    // 5-8: Armor (helmet, chestplate, leggings, boots)
    // 9-35: Main inventory (9-17 top row, 18-26 middle, 27-35 bottom)
    // 36-44: Hotbar
    // 45: Offhand

    match java_slot {
        0 => BedrockContainerSlot::new(ContainerSlotType::CraftingOutput, 0),
        1..=4 => BedrockContainerSlot::new(ContainerSlotType::CraftingInput, java_slot - 1),
        5..=8 => BedrockContainerSlot::new(ContainerSlotType::Armor, java_slot - 5),
        9..=35 => BedrockContainerSlot::new(ContainerSlotType::Inventory, java_slot - 9),
        36..=44 => BedrockContainerSlot::new(ContainerSlotType::Hotbar, java_slot - 36),
        45 => BedrockContainerSlot::new(ContainerSlotType::Offhand, 0),
        _ => BedrockContainerSlot::new(ContainerSlotType::Container, java_slot),
    }
}

/// Converts Bedrock container slots to Java slot indices for the player inventory
pub fn bedrock_slot_to_java_player(container: ContainerSlotType, slot: i32) -> i32 {
    match container {
        ContainerSlotType::CraftingOutput => 0,
        ContainerSlotType::CraftingInput => slot + 1,
        ContainerSlotType::Armor => slot + 5,
        ContainerSlotType::Inventory => slot + 9,
        ContainerSlotType::Hotbar => slot + 36,
        ContainerSlotType::HotbarAndInventory => {
            if slot < 9 {
                slot + 36 // Hotbar
            } else {
                slot // Main inventory
            }
        }
        ContainerSlotType::Offhand => 45,
        ContainerSlotType::Cursor => -1, // Cursor is special
        _ => slot, // Container slots are typically direct
    }
}

/// Bedrock container enum name to internal representation
/// Matches ContainerEnumName in Bedrock protocol
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i8)]
pub enum BedrockContainerName {
    AnvilInput = 0,
    AnvilMaterial = 1,
    AnvilResultPreview = 2,
    SmithingTableInput = 3,
    SmithingTableMaterial = 4,
    SmithingTableResultPreview = 5,
    Armor = 6,
    LevelEntity = 7,
    BeaconPayment = 8,
    BrewingStandInput = 9,
    BrewingStandResult = 10,
    BrewingStandFuel = 11,
    CombinedHotbarAndInventory = 12,
    CraftingInput = 13,
    CraftingOutputPreview = 14,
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
    TradeResultPreview = 33,
    Offhand = 34,
    CompoundCreatorInput = 35,
    CompoundCreatorOutputPreview = 36,
    ElementConstructorOutputPreview = 37,
    MaterialReducerInput = 38,
    MaterialReducerOutput = 39,
    LabTableInput = 40,
    LoomInput = 41,
    LoomDye = 42,
    LoomMaterial = 43,
    LoomResultPreview = 44,
    BlastFurnaceIngredient = 45,
    SmokerIngredient = 46,
    Trade2Ingredient1 = 47,
    Trade2Ingredient2 = 48,
    Trade2ResultPreview = 49,
    GrindstoneInput = 50,
    GrindstoneAdditional = 51,
    GrindstoneResultPreview = 52,
    StonecutterInput = 53,
    StonecutterResultPreview = 54,
    CartographyInput = 55,
    CartographyAdditional = 56,
    CartographyResultPreview = 57,
    Barrel = 58,
    Cursor = 59,
    CreatedOutput = 60,
    SmithingTableTemplate = 61,
    CrafterLevelEntity = 62,
    Dynamic = 63,
}

impl BedrockContainerName {
    /// Parse from i8 value
    pub fn from_i8(val: i8) -> Option<Self> {
        match val {
            0 => Some(Self::AnvilInput),
            1 => Some(Self::AnvilMaterial),
            2 => Some(Self::AnvilResultPreview),
            3 => Some(Self::SmithingTableInput),
            4 => Some(Self::SmithingTableMaterial),
            5 => Some(Self::SmithingTableResultPreview),
            6 => Some(Self::Armor),
            7 => Some(Self::LevelEntity),
            8 => Some(Self::BeaconPayment),
            9 => Some(Self::BrewingStandInput),
            10 => Some(Self::BrewingStandResult),
            11 => Some(Self::BrewingStandFuel),
            12 => Some(Self::CombinedHotbarAndInventory),
            13 => Some(Self::CraftingInput),
            14 => Some(Self::CraftingOutputPreview),
            22 => Some(Self::EnchantingInput),
            23 => Some(Self::EnchantingMaterial),
            24 => Some(Self::FurnaceFuel),
            25 => Some(Self::FurnaceIngredient),
            26 => Some(Self::FurnaceResult),
            27 => Some(Self::HorseEquip),
            28 => Some(Self::Hotbar),
            29 => Some(Self::Inventory),
            30 => Some(Self::ShulkerBox),
            31 => Some(Self::TradeIngredient1),
            32 => Some(Self::TradeIngredient2),
            33 => Some(Self::TradeResultPreview),
            34 => Some(Self::Offhand),
            41 => Some(Self::LoomInput),
            42 => Some(Self::LoomDye),
            43 => Some(Self::LoomMaterial),
            44 => Some(Self::LoomResultPreview),
            45 => Some(Self::BlastFurnaceIngredient),
            46 => Some(Self::SmokerIngredient),
            47 => Some(Self::Trade2Ingredient1),
            48 => Some(Self::Trade2Ingredient2),
            49 => Some(Self::Trade2ResultPreview),
            50 => Some(Self::GrindstoneInput),
            51 => Some(Self::GrindstoneAdditional),
            52 => Some(Self::GrindstoneResultPreview),
            53 => Some(Self::StonecutterInput),
            54 => Some(Self::StonecutterResultPreview),
            55 => Some(Self::CartographyInput),
            56 => Some(Self::CartographyAdditional),
            57 => Some(Self::CartographyResultPreview),
            58 => Some(Self::Barrel),
            59 => Some(Self::Cursor),
            60 => Some(Self::CreatedOutput),
            61 => Some(Self::SmithingTableTemplate),
            62 => Some(Self::CrafterLevelEntity),
            63 => Some(Self::Dynamic),
            _ => None,
        }
    }

    /// Parse from debug string (from bedrockrs protocol Debug output)
    pub fn from_debug_str(s: &str) -> Option<Self> {
        // Handle format like "AnvilInputContainer" -> AnvilInput
        let s = s.trim().trim_matches('"');
        match s {
            s if s.contains("AnvilInput") => Some(Self::AnvilInput),
            s if s.contains("AnvilMaterial") => Some(Self::AnvilMaterial),
            s if s.contains("AnvilResult") => Some(Self::AnvilResultPreview),
            s if s.contains("SmithingTableInput") => Some(Self::SmithingTableInput),
            s if s.contains("SmithingTableMaterial") => Some(Self::SmithingTableMaterial),
            s if s.contains("SmithingTableResult") => Some(Self::SmithingTableResultPreview),
            s if s.contains("SmithingTableTemplate") => Some(Self::SmithingTableTemplate),
            s if s.contains("Armor") => Some(Self::Armor),
            s if s.contains("LevelEntity") && s.contains("Crafter") => Some(Self::CrafterLevelEntity),
            s if s.contains("LevelEntity") => Some(Self::LevelEntity),
            s if s.contains("BeaconPayment") => Some(Self::BeaconPayment),
            s if s.contains("BrewingStandInput") => Some(Self::BrewingStandInput),
            s if s.contains("BrewingStandResult") => Some(Self::BrewingStandResult),
            s if s.contains("BrewingStandFuel") => Some(Self::BrewingStandFuel),
            s if s.contains("CombinedHotbarAndInventory") => Some(Self::CombinedHotbarAndInventory),
            s if s.contains("CraftingInput") => Some(Self::CraftingInput),
            s if s.contains("CraftingOutput") => Some(Self::CraftingOutputPreview),
            s if s.contains("EnchantingInput") => Some(Self::EnchantingInput),
            s if s.contains("EnchantingMaterial") => Some(Self::EnchantingMaterial),
            s if s.contains("FurnaceFuel") => Some(Self::FurnaceFuel),
            s if s.contains("FurnaceIngredient") || s.contains("BlastFurnaceIngredient") => Some(Self::FurnaceIngredient),
            s if s.contains("FurnaceResult") => Some(Self::FurnaceResult),
            s if s.contains("SmokerIngredient") => Some(Self::SmokerIngredient),
            s if s.contains("HorseEquip") => Some(Self::HorseEquip),
            s if s.contains("Hotbar") && !s.contains("Combined") => Some(Self::Hotbar),
            s if s.contains("Inventory") && !s.contains("Combined") => Some(Self::Inventory),
            s if s.contains("ShulkerBox") => Some(Self::ShulkerBox),
            s if s.contains("Trade2Ingredient1") => Some(Self::Trade2Ingredient1),
            s if s.contains("Trade2Ingredient2") => Some(Self::Trade2Ingredient2),
            s if s.contains("Trade2Result") => Some(Self::Trade2ResultPreview),
            s if s.contains("TradeIngredient1") => Some(Self::TradeIngredient1),
            s if s.contains("TradeIngredient2") => Some(Self::TradeIngredient2),
            s if s.contains("TradeResult") => Some(Self::TradeResultPreview),
            s if s.contains("Offhand") => Some(Self::Offhand),
            s if s.contains("LoomInput") => Some(Self::LoomInput),
            s if s.contains("LoomDye") => Some(Self::LoomDye),
            s if s.contains("LoomMaterial") => Some(Self::LoomMaterial),
            s if s.contains("LoomResult") => Some(Self::LoomResultPreview),
            s if s.contains("GrindstoneInput") => Some(Self::GrindstoneInput),
            s if s.contains("GrindstoneAdditional") => Some(Self::GrindstoneAdditional),
            s if s.contains("GrindstoneResult") => Some(Self::GrindstoneResultPreview),
            s if s.contains("StonecutterInput") => Some(Self::StonecutterInput),
            s if s.contains("StonecutterResult") => Some(Self::StonecutterResultPreview),
            s if s.contains("CartographyInput") => Some(Self::CartographyInput),
            s if s.contains("CartographyAdditional") => Some(Self::CartographyAdditional),
            s if s.contains("CartographyResult") => Some(Self::CartographyResultPreview),
            s if s.contains("Barrel") => Some(Self::Barrel),
            s if s.contains("Cursor") => Some(Self::Cursor),
            s if s.contains("CreatedOutput") => Some(Self::CreatedOutput),
            s if s.contains("Dynamic") => Some(Self::Dynamic),
            _ => None,
        }
    }
}

/// Result of converting Bedrock slot to Java slot
#[derive(Debug, Clone, Copy)]
pub struct JavaSlotResult {
    /// Java slot number (-999 for cursor, -1 for invalid)
    pub slot: i32,
    /// Slot type for ClickPlan simulation
    pub slot_type: SlotType,
}

impl JavaSlotResult {
    pub fn new(slot: i32, slot_type: SlotType) -> Self {
        Self { slot, slot_type }
    }

    pub fn normal(slot: i32) -> Self {
        Self::new(slot, SlotType::Normal)
    }

    pub fn output(slot: i32) -> Self {
        Self::new(slot, SlotType::Output)
    }

    pub fn crafting_grid(slot: i32) -> Self {
        Self::new(slot, SlotType::CraftingGrid)
    }

    pub fn cursor() -> Self {
        Self::new(-999, SlotType::Normal)
    }

    pub fn invalid() -> Self {
        Self::new(-1, SlotType::Normal)
    }
}

/// Convert Bedrock container + slot to Java slot for player inventory
///
/// Java player inventory layout:
/// - 0: Crafting output
/// - 1-4: Crafting grid (2x2)
/// - 5-8: Armor (helmet, chestplate, leggings, boots)
/// - 9-35: Main inventory
/// - 36-44: Hotbar
/// - 45: Offhand
pub fn bedrock_to_java_player_slot(container: BedrockContainerName, slot: i32) -> JavaSlotResult {
    match container {
        // Cursor is special
        BedrockContainerName::Cursor => JavaSlotResult::cursor(),

        // Armor: Bedrock slot 0-3 -> Java 5-8
        BedrockContainerName::Armor => {
            if slot >= 0 && slot <= 3 {
                JavaSlotResult::normal(slot + 5)
            } else {
                JavaSlotResult::invalid()
            }
        }

        // Hotbar (0-8) and main inventory (9-35) are numbered together, whichever of the
        // three names the client uses
        BedrockContainerName::CombinedHotbarAndInventory
        | BedrockContainerName::Hotbar
        | BedrockContainerName::Inventory => {
            if slot >= 0 && slot <= 8 {
                // Hotbar
                JavaSlotResult::normal(slot + 36)
            } else if slot >= 9 && slot <= 35 {
                // Main inventory
                JavaSlotResult::normal(slot)
            } else {
                JavaSlotResult::invalid()
            }
        }

        // Offhand
        BedrockContainerName::Offhand => JavaSlotResult::normal(45),

        // Player crafting output
        BedrockContainerName::CraftingOutputPreview | BedrockContainerName::CreatedOutput => {
            JavaSlotResult::output(0)
        }

        // Player crafting input (2x2 grid)
        BedrockContainerName::CraftingInput => {
            if (28..=31).contains(&slot) {
                JavaSlotResult::crafting_grid(slot - 27)
            } else {
                JavaSlotResult::invalid()
            }
        }

        // Level entity is the opened container
        BedrockContainerName::LevelEntity
        | BedrockContainerName::Barrel
        | BedrockContainerName::ShulkerBox
        | BedrockContainerName::Dynamic => {
            // Container slots are directly mapped
            JavaSlotResult::normal(slot)
        }

        // Container-specific slot mappings (will need container context for full translation)
        _ => JavaSlotResult::normal(slot),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_player_slot_conversion() {
        // Test crafting output
        let slot = java_slot_to_bedrock_player(0);
        assert_eq!(slot.container, ContainerSlotType::CraftingOutput);
        assert_eq!(slot.slot, 0);

        // Test armor
        let slot = java_slot_to_bedrock_player(5);
        assert_eq!(slot.container, ContainerSlotType::Armor);
        assert_eq!(slot.slot, 0);

        // Test hotbar
        let slot = java_slot_to_bedrock_player(36);
        assert_eq!(slot.container, ContainerSlotType::Hotbar);
        assert_eq!(slot.slot, 0);

        // Test offhand
        let slot = java_slot_to_bedrock_player(45);
        assert_eq!(slot.container, ContainerSlotType::Offhand);
        assert_eq!(slot.slot, 0);
    }

    #[test]
    fn test_roundtrip_conversion() {
        // Test that Java -> Bedrock -> Java roundtrips correctly
        for java_slot in 0..46 {
            let bedrock = java_slot_to_bedrock_player(java_slot);
            let back = bedrock_slot_to_java_player(bedrock.container, bedrock.slot);
            assert_eq!(java_slot, back, "Roundtrip failed for slot {}", java_slot);
        }
    }

    #[test]
    fn test_bedrock_container_name_from_debug_str() {
        // Test parsing from debug string format
        assert_eq!(
            BedrockContainerName::from_debug_str("HotbarContainer"),
            Some(BedrockContainerName::Hotbar)
        );
        assert_eq!(
            BedrockContainerName::from_debug_str("InventoryContainer"),
            Some(BedrockContainerName::Inventory)
        );
        assert_eq!(
            BedrockContainerName::from_debug_str("CursorContainer"),
            Some(BedrockContainerName::Cursor)
        );
        assert_eq!(
            BedrockContainerName::from_debug_str("CombinedHotbarAndInventoryContainer"),
            Some(BedrockContainerName::CombinedHotbarAndInventory)
        );
    }

    #[test]
    fn test_bedrock_to_java_player_hotbar() {
        // Bedrock hotbar slot 0 should map to Java slot 36
        let result = bedrock_to_java_player_slot(BedrockContainerName::Hotbar, 0);
        assert_eq!(result.slot, 36);
        assert_eq!(result.slot_type, SlotType::Normal);

        // Bedrock hotbar slot 8 should map to Java slot 44
        let result = bedrock_to_java_player_slot(BedrockContainerName::Hotbar, 8);
        assert_eq!(result.slot, 44);
    }

    #[test]
    fn test_bedrock_to_java_player_inventory() {
        // Slots 9 to 35 are the same on both sides, 0 to 8 are the hotbar
        for (bedrock, java) in [(9, 9), (35, 35), (0, 36), (8, 44)] {
            let result = bedrock_to_java_player_slot(BedrockContainerName::Inventory, bedrock);
            assert_eq!(result.slot, java);
        }
    }

    #[test]
    fn test_bedrock_to_java_player_armor() {
        // Bedrock armor slot 0 (helmet) should map to Java slot 5
        let result = bedrock_to_java_player_slot(BedrockContainerName::Armor, 0);
        assert_eq!(result.slot, 5);

        // Bedrock armor slot 3 (boots) should map to Java slot 8
        let result = bedrock_to_java_player_slot(BedrockContainerName::Armor, 3);
        assert_eq!(result.slot, 8);
    }

    #[test]
    fn test_bedrock_to_java_cursor() {
        let result = bedrock_to_java_player_slot(BedrockContainerName::Cursor, 0);
        assert_eq!(result.slot, -999);
    }

}
