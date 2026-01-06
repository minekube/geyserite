//! Data components for Java Edition items
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/DataComponentTypes.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/item/component/DataComponentTypes.java
//!
//! Data components represent the various properties that can be attached to items.
//! This includes custom names, damage, enchantments, book contents, and many other
//! item-specific data.

use std::collections::HashMap;

/// Type ID for data components
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum DataComponentType {
    CustomData = 0,
    MaxStackSize = 1,
    MaxDamage = 2,
    Damage = 3,
    Unbreakable = 4,
    UseEffects = 5,
    CustomName = 6,
    MinimumAttackCharge = 7,
    DamageType = 8,
    ItemName = 9,
    ItemModel = 10,
    Lore = 11,
    Rarity = 12,
    Enchantments = 13,
    CanPlaceOn = 14,
    CanBreak = 15,
    AttributeModifiers = 16,
    CustomModelData = 17,
    TooltipDisplay = 18,
    RepairCost = 19,
    CreativeSlotLock = 20,
    EnchantmentGlintOverride = 21,
    IntangibleProjectile = 22,
    Food = 23,
    Consumable = 24,
    UseRemainder = 25,
    UseCooldown = 26,
    DamageResistant = 27,
    Tool = 28,
    Weapon = 29,
    AttackRange = 30,
    Enchantable = 31,
    Equippable = 32,
    Repairable = 33,
    Glider = 34,
    TooltipStyle = 35,
    DeathProtection = 36,
    BlocksAttacks = 37,
    PiercingWeapon = 38,
    KineticWeapon = 39,
    SwingAnimation = 40,
    StoredEnchantments = 41,
    DyedColor = 42,
    MapColor = 43,
    MapId = 44,
    MapDecorations = 45,
    MapPostProcessing = 46,
    ChargedProjectiles = 47,
    BundleContents = 48,
    PotionContents = 49,
    PotionDurationScale = 50,
    SuspiciousStewEffects = 51,
    WritableBookContent = 52,
    WrittenBookContent = 53,
    Trim = 54,
    DebugStickState = 55,
    EntityData = 56,
    BucketEntityData = 57,
    BlockEntityData = 58,
    Instrument = 59,
    ProvidesTrimMaterial = 60,
    OminousBottleAmplifier = 61,
    JukeboxPlayable = 62,
    ProvidesBannerPatterns = 63,
    Recipes = 64,
    LodestoneTracker = 65,
    FireworkExplosion = 66,
    Fireworks = 67,
    Profile = 68,
    NoteBlockSound = 69,
    BannerPatterns = 70,
    BaseColor = 71,
    PotDecorations = 72,
    Container = 73,
    BlockState = 74,
    Bees = 75,
    Lock = 76,
    ContainerLoot = 77,
    BreakSound = 78,
    VaultConfig = 79,
}

/// A collection of data components attached to an item
#[derive(Debug, Clone, Default)]
pub struct DataComponents {
    components: HashMap<DataComponentType, DataComponentValue>,
}

/// Value that can be stored in a data component
#[derive(Debug, Clone)]
pub enum DataComponentValue {
    /// Custom NBT data
    CustomData(Vec<u8>),
    /// Integer value
    Int(i32),
    /// Float value
    Float(f32),
    /// Boolean value
    Bool(bool),
    /// String value
    String(String),
    /// Text component (JSON)
    TextComponent(String),
    /// List of strings
    StringList(Vec<String>),
    /// Enchantments list
    Enchantments(ItemEnchantments),
    /// Writable book content (book and quill)
    WritableBookContent(WritableBookContent),
    /// Written book content (written book)
    WrittenBookContent(WrittenBookContent),
    /// Resolvable profile (player head)
    Profile(ResolvableProfile),
    /// Unit type (marker component with no data)
    Unit,
    /// Raw bytes for unknown components
    Raw(Vec<u8>),
}

/// Enchantments on an item
#[derive(Debug, Clone, Default)]
pub struct ItemEnchantments {
    pub enchantments: Vec<Enchantment>,
    pub show_in_tooltip: bool,
}

/// A single enchantment
#[derive(Debug, Clone)]
pub struct Enchantment {
    pub id: i32,
    pub level: i32,
}

/// Filterable text (can have raw and filtered versions)
#[derive(Debug, Clone)]
pub struct Filterable<T> {
    pub raw: T,
    pub filtered: Option<T>,
}

impl<T> Filterable<T> {
    pub fn new(raw: T) -> Self {
        Self { raw, filtered: None }
    }

    pub fn with_filtered(raw: T, filtered: T) -> Self {
        Self { raw, filtered: Some(filtered) }
    }
}

/// Writable book content (book and quill)
#[derive(Debug, Clone, Default)]
pub struct WritableBookContent {
    pub pages: Vec<Filterable<String>>,
}

/// Written book content (published book)
#[derive(Debug, Clone)]
pub struct WrittenBookContent {
    pub title: Filterable<String>,
    pub author: String,
    pub generation: i32,
    pub pages: Vec<Filterable<String>>,
    pub resolved: bool,
}

impl Default for WrittenBookContent {
    fn default() -> Self {
        Self {
            title: Filterable::new(String::new()),
            author: String::new(),
            generation: 0,
            pages: Vec::new(),
            resolved: false,
        }
    }
}

/// Resolvable player profile (for player heads)
#[derive(Debug, Clone, Default)]
pub struct ResolvableProfile {
    pub name: Option<String>,
    pub uuid: Option<uuid::Uuid>,
    pub properties: Vec<ProfileProperty>,
}

/// A property in a player profile (like textures)
#[derive(Debug, Clone)]
pub struct ProfileProperty {
    pub name: String,
    pub value: String,
    pub signature: Option<String>,
}

impl DataComponents {
    /// Create an empty components collection
    pub fn new() -> Self {
        Self::default()
    }

    /// Get a component value
    pub fn get(&self, component_type: DataComponentType) -> Option<&DataComponentValue> {
        self.components.get(&component_type)
    }

    /// Set a component value
    pub fn put(&mut self, component_type: DataComponentType, value: DataComponentValue) {
        self.components.insert(component_type, value);
    }

    /// Remove a component
    pub fn remove(&mut self, component_type: DataComponentType) -> Option<DataComponentValue> {
        self.components.remove(&component_type)
    }

    /// Check if a component exists
    pub fn contains(&self, component_type: DataComponentType) -> bool {
        self.components.contains_key(&component_type)
    }

    /// Get as integer if the component is an Int type
    pub fn get_int(&self, component_type: DataComponentType) -> Option<i32> {
        match self.get(component_type)? {
            DataComponentValue::Int(v) => Some(*v),
            _ => None,
        }
    }

    /// Get as string if the component is a String type
    pub fn get_string(&self, component_type: DataComponentType) -> Option<&str> {
        match self.get(component_type)? {
            DataComponentValue::String(v) => Some(v),
            _ => None,
        }
    }

    /// Get as text component if present
    pub fn get_text_component(&self, component_type: DataComponentType) -> Option<&str> {
        match self.get(component_type)? {
            DataComponentValue::TextComponent(v) => Some(v),
            _ => None,
        }
    }

    /// Get writable book content
    pub fn get_writable_book(&self) -> Option<&WritableBookContent> {
        match self.get(DataComponentType::WritableBookContent)? {
            DataComponentValue::WritableBookContent(c) => Some(c),
            _ => None,
        }
    }

    /// Get written book content
    pub fn get_written_book(&self) -> Option<&WrittenBookContent> {
        match self.get(DataComponentType::WrittenBookContent)? {
            DataComponentValue::WrittenBookContent(c) => Some(c),
            _ => None,
        }
    }

    /// Get enchantments
    pub fn get_enchantments(&self) -> Option<&ItemEnchantments> {
        match self.get(DataComponentType::Enchantments)? {
            DataComponentValue::Enchantments(e) => Some(e),
            _ => None,
        }
    }

    /// Get profile for player heads
    pub fn get_profile(&self) -> Option<&ResolvableProfile> {
        match self.get(DataComponentType::Profile)? {
            DataComponentValue::Profile(p) => Some(p),
            _ => None,
        }
    }

    /// Set custom name
    pub fn set_custom_name(&mut self, name: String) {
        self.put(DataComponentType::CustomName, DataComponentValue::TextComponent(name));
    }

    /// Set damage
    pub fn set_damage(&mut self, damage: i32) {
        self.put(DataComponentType::Damage, DataComponentValue::Int(damage));
    }

    /// Set enchantments
    pub fn set_enchantments(&mut self, enchantments: ItemEnchantments) {
        self.put(DataComponentType::Enchantments, DataComponentValue::Enchantments(enchantments));
    }

    /// Set writable book content
    pub fn set_writable_book(&mut self, content: WritableBookContent) {
        self.put(DataComponentType::WritableBookContent, DataComponentValue::WritableBookContent(content));
    }

    /// Set written book content
    pub fn set_written_book(&mut self, content: WrittenBookContent) {
        self.put(DataComponentType::WrittenBookContent, DataComponentValue::WrittenBookContent(content));
    }

    /// Set player profile
    pub fn set_profile(&mut self, profile: ResolvableProfile) {
        self.put(DataComponentType::Profile, DataComponentValue::Profile(profile));
    }

    /// Get number of components
    pub fn len(&self) -> usize {
        self.components.len()
    }

    /// Check if empty
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_data_components_basic() {
        let mut components = DataComponents::new();

        components.set_damage(10);
        assert_eq!(components.get_int(DataComponentType::Damage), Some(10));

        components.set_custom_name("Test Item".to_string());
        assert!(components.contains(DataComponentType::CustomName));
    }

    #[test]
    fn test_writable_book() {
        let mut components = DataComponents::new();

        let book = WritableBookContent {
            pages: vec![
                Filterable::new("Page 1 content".to_string()),
                Filterable::new("Page 2 content".to_string()),
            ],
        };

        components.set_writable_book(book);

        let retrieved = components.get_writable_book().unwrap();
        assert_eq!(retrieved.pages.len(), 2);
        assert_eq!(retrieved.pages[0].raw, "Page 1 content");
    }

    #[test]
    fn test_enchantments() {
        let mut components = DataComponents::new();

        let enchants = ItemEnchantments {
            enchantments: vec![
                Enchantment { id: 0, level: 5 },  // Protection V
                Enchantment { id: 7, level: 3 },  // Efficiency III
            ],
            show_in_tooltip: true,
        };

        components.set_enchantments(enchants);

        let retrieved = components.get_enchantments().unwrap();
        assert_eq!(retrieved.enchantments.len(), 2);
        assert_eq!(retrieved.enchantments[0].level, 5);
    }
}
