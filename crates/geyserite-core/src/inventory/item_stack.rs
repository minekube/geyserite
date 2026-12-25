//! Geyser item stack wrapper
//!
//! Ported from: org/geysermc/geyser/inventory/GeyserItemStack.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/GeyserItemStack.java

use geyserite_protocol_java::data::{
    ArmorTrim, DataComponentType, DataComponentValue, DataComponents, ItemStackTemplate,
    PotionContents, ResourceKey,
};
use geyserite_protocol_java::packets::ItemStackJava;

use crate::inventory::banner::DyeColor;
use crate::inventory::potion::Potion;
use crate::inventory::recipe::SlotDisplay;
use crate::registry::populator::data_component_registry_populator::default_components_for_item;
use crate::registry::ItemMapping;
use crate::session::cache::bundle_cache::BundleData;
use crate::session::cache::tag_cache::{registry as tag_registry, TagCache};
use crate::session::cache::ComponentCache;
use crate::translator::item::ItemMappings;
use crate::util::color_utils;

/// A wrapper around a Java ItemStack with additional metadata for Bedrock translation.
///
/// This type tracks:
/// - Java item ID
/// - Stack amount
/// - Network ID for Bedrock protocol
/// - Item components/NBT data
/// - Bundle data (if item is a bundle)
#[derive(Debug, Clone)]
pub struct GeyserItemStack {
    /// The Java item registry ID
    java_id: i32,
    /// Stack amount
    amount: i32,
    /// Network ID used by Bedrock for item stack tracking
    net_id: i32,
    /// Item components/NBT data
    ///
    /// Contains custom properties like enchantments, display name, damage, etc.
    components: Option<ItemComponents>,
    /// Exact Java `DataComponentsPatch`, including explicit component removals. `ItemComponents`
    /// remains the projection consumed by older item translators; this field preserves values
    /// and null entries that projection does not model.
    component_patch: Option<DataComponents>,
    /// Bundle data (if this item is a bundle)
    bundle_data: Option<BundleData>,
}

/// Item components containing custom item properties
///
/// Stores the data component values that modify item behavior and display.
/// Mirrors the Minecraft data component system introduced in 1.20.5+.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemComponents {
    /// Custom name component
    pub custom_name: Option<String>,
    /// Damage value
    pub damage: Option<i32>,
    /// Max stack size override
    pub max_stack_size: Option<i32>,
    /// Max damage (durability)
    pub max_damage: Option<i32>,
    /// Whether item is unbreakable
    pub unbreakable: Option<bool>,
    /// Enchantments
    pub enchantments: Option<Vec<Enchantment>>,
    /// Those an enchanted book gives away
    pub stored_enchantments: Option<Vec<Enchantment>>,
    /// Lore lines
    pub lore: Option<Vec<String>>,
    /// Other NBT data as raw bytes
    pub extra_nbt: Option<Vec<u8>>,
    /// Block state ID for block items (Java block state)
    pub block_state_id: Option<i32>,
    /// Blocks this item can break (adventure mode)
    pub can_break: Option<Vec<String>>,
    /// Blocks this item can be placed on (adventure mode)
    pub can_place_on: Option<Vec<String>>,
    /// Repair cost for anvil
    pub repair_cost: Option<i32>,
    /// Dyed color (for leather armor)
    pub dyed_color: Option<i32>,
    /// Hide flags (which tooltip parts to hide)
    pub hide_flags: Option<i32>,
    /// Equippable slot if this item is equippable
    pub equippable_slot: Option<crate::entity::EquipmentSlot>,
    /// Number of bees in the item (for beehives)
    /// Items with bees have full weight (1) in bundles
    pub bees_count: Option<i32>,
    /// Armor trim (smithing template result) applied to this item.
    ///
    /// Matches Java's `DataComponentTypes.TRIM` component. Only `ArmorItem` (and subclasses)
    /// actually read this during Bedrock translation - see
    /// [`crate::item::types::ArmorItem::apply_trim_to_bedrock_nbt`].
    pub trim: Option<ArmorTrim>,
    /// Potion contents (potion type + optional custom color) applied to this item.
    ///
    /// Matches Java's `DataComponentTypes.POTION_CONTENTS` component. Only `PotionItem`
    /// (`minecraft:potion`/`minecraft:splash_potion`/`minecraft:lingering_potion`) actually
    /// reads this during Bedrock translation - see
    /// [`crate::item::types::PotionItem::resolve_bedrock_damage`].
    pub potion_contents: Option<PotionContents>,
}

/// Enchantment data
#[derive(Debug, Clone, PartialEq)]
pub struct Enchantment {
    pub id: i32,
    pub level: i32,
}

impl ItemComponents {
    /// Check if this item contains bees (used for bundle weight calculation)
    pub fn has_bees(&self) -> bool {
        self.bees_count.map(|c| c > 0).unwrap_or(false)
    }

    /// Create ItemComponents from the protocol DataComponents
    pub fn from_data_components(data: &DataComponents) -> Self {
        let mut components = ItemComponents::default();

        // Custom name
        if let Some(name) = data.get_text_component(DataComponentType::CustomName) {
            components.custom_name = Some(name.to_string());
        }

        // Damage
        if let Some(damage) = data.get_int(DataComponentType::Damage) {
            components.damage = Some(damage);
        }

        // Max stack size
        if let Some(max) = data.get_int(DataComponentType::MaxStackSize) {
            components.max_stack_size = Some(max);
        }

        // Max damage (durability)
        if let Some(max) = data.get_int(DataComponentType::MaxDamage) {
            components.max_damage = Some(max);
        }

        // Unbreakable
        if data.contains(DataComponentType::Unbreakable) {
            components.unbreakable = Some(true);
        }

        // Enchantments
        let enchantments = |component| match data.get(component) {
            Some(DataComponentValue::Enchantments(found)) => Some(
                found
                    .enchantments
                    .iter()
                    .map(|e| Enchantment {
                        id: e.id,
                        level: e.level,
                    })
                    .collect(),
            ),
            _ => None,
        };
        components.enchantments = enchantments(DataComponentType::Enchantments);
        components.stored_enchantments = enchantments(DataComponentType::StoredEnchantments);

        // Lore
        if let Some(DataComponentValue::StringList(lore)) = data.get(DataComponentType::Lore) {
            components.lore = Some(lore.clone());
        }

        // Armor trim
        if let Some(trim) = data.get_trim() {
            components.trim = Some(trim.clone());
        }

        // Potion contents
        if let Some(potion_contents) = data.get_potion_contents() {
            components.potion_contents = Some(potion_contents.clone());
        }

        components
    }

    /// Convert to protocol DataComponents
    pub fn to_data_components(&self) -> DataComponents {
        use geyserite_protocol_java::data::{Enchantment as ProtoEnchantment, ItemEnchantments};

        let mut data = DataComponents::new();

        if let Some(ref name) = self.custom_name {
            data.set_custom_name(name.clone());
        }

        if let Some(damage) = self.damage {
            data.set_damage(damage);
        }

        if let Some(max_stack_size) = self.max_stack_size {
            data.put(
                DataComponentType::MaxStackSize,
                DataComponentValue::Int(max_stack_size),
            );
        }

        if let Some(max_damage) = self.max_damage {
            data.put(
                DataComponentType::MaxDamage,
                DataComponentValue::Int(max_damage),
            );
        }

        if self.unbreakable == Some(true) {
            data.put(DataComponentType::Unbreakable, DataComponentValue::Unit);
        }

        for (component, enchantments) in [
            (DataComponentType::Enchantments, &self.enchantments),
            (DataComponentType::StoredEnchantments, &self.stored_enchantments),
        ] {
            let Some(enchantments) = enchantments else { continue };
            data.put(
                component,
                DataComponentValue::Enchantments(ItemEnchantments {
                    enchantments: enchantments
                        .iter()
                        .map(|e| ProtoEnchantment {
                            id: e.id,
                            level: e.level,
                        })
                        .collect(),
                    show_in_tooltip: true,
                }),
            );
        }

        if let Some(ref potion_contents) = self.potion_contents {
            data.set_potion_contents(potion_contents.clone());
        }

        if let Some(ref lore) = self.lore {
            data.put(
                DataComponentType::Lore,
                DataComponentValue::StringList(lore.clone()),
            );
        }

        if let Some(ref trim) = self.trim {
            data.set_trim(trim.clone());
        }

        data
    }
}

impl GeyserItemStack {
    /// The empty item stack (air)
    pub const EMPTY: GeyserItemStack = GeyserItemStack {
        java_id: 0, // Air ID
        amount: 0,
        net_id: 0,
        components: None,
        component_patch: None,
        bundle_data: None,
    };

    /// Air item ID
    pub const AIR_ID: i32 = 0;

    /// Create a new item stack
    pub fn new(java_id: i32, amount: i32) -> Self {
        Self {
            java_id,
            amount,
            net_id: 1,
            components: None,
            component_patch: None,
            bundle_data: None,
        }
    }

    /// Create a new item stack with components
    pub fn with_components(java_id: i32, amount: i32, components: ItemComponents) -> Self {
        let component_patch = components.to_data_components();
        Self {
            java_id,
            amount,
            net_id: 1,
            components: Some(components),
            component_patch: Some(component_patch),
            bundle_data: None,
        }
    }

    /// Creates a stack from a protocol `DataComponentsPatch` without losing null removals or
    /// component values that the legacy `ItemComponents` projection does not expose.
    pub fn with_data_components(
        java_id: i32,
        amount: i32,
        component_patch: DataComponents,
    ) -> Self {
        let components = ItemComponents::from_data_components(&component_patch);
        Self {
            java_id,
            amount,
            net_id: 1,
            components: Some(components),
            component_patch: Some(component_patch),
            bundle_data: None,
        }
    }

    /// Create from a Java ItemStack
    ///
    /// Currently only uses java_id and amount. Full implementation would also
    /// copy DataComponents from the Java ItemStack (enchantments, display name, etc.)
    pub fn from_item_stack(java_id: i32, amount: i32) -> Self {
        if amount <= 0 {
            return Self::EMPTY;
        }
        Self::new(java_id, amount)
    }

    /// Get the Java item ID
    pub fn java_id(&self) -> i32 {
        if self.is_empty() {
            0
        } else {
            self.java_id
        }
    }

    /// Get the stack amount
    pub fn amount(&self) -> i32 {
        if self.is_empty() {
            0
        } else {
            self.amount
        }
    }

    /// Set the stack amount
    pub fn set_amount(&mut self, amount: i32) {
        self.amount = amount;
    }

    /// Add to the stack amount
    pub fn add(&mut self, count: i32) {
        self.amount += count;
    }

    /// Subtract from the stack amount
    pub fn sub(&mut self, count: i32) {
        self.amount -= count;
    }

    /// Get the network ID
    pub fn net_id(&self) -> i32 {
        if self.is_empty() {
            0
        } else {
            self.net_id
        }
    }

    /// Set the network ID
    pub fn set_net_id(&mut self, net_id: i32) {
        self.net_id = net_id;
    }

    /// Check if this is the same item type (ignoring amount)
    pub fn is_same_item(&self, other: &GeyserItemStack) -> bool {
        self.java_id == other.java_id
    }

    /// Check if this is a specific item ID
    pub fn is(&self, item_id: i32) -> bool {
        self.java_id == item_id
    }

    /// Check if the item stack is empty (air or amount <= 0)
    pub fn is_empty(&self) -> bool {
        self.amount <= 0 || self.java_id == Self::AIR_ID
    }

    /// Get the components
    pub fn components(&self) -> Option<&ItemComponents> {
        if self.is_empty() {
            None
        } else {
            self.components.as_ref()
        }
    }

    /// Get mutable components, creating if needed
    pub fn components_mut(&mut self) -> &mut ItemComponents {
        if self.components.is_none() {
            self.components = Some(ItemComponents::default());
        }
        self.components.as_mut().unwrap()
    }

    /// Exact per-stack Java data-component patch, before static/default components are gathered.
    /// ItemTranslator uses this for attribute lore to avoid duplicating default modifiers.
    pub fn component_patch(&self) -> Option<&DataComponents> {
        self.component_patch.as_ref()
    }

    /// Gathers static item defaults, this session's resolved defaults, and the stack patch in
    /// Java's `Item.gatherComponents(componentGetter, patch)` order.
    pub fn gather_components(
        &self,
        java_identifier: &str,
        component_cache: &ComponentCache,
    ) -> DataComponents {
        let mut gathered = default_components_for_item(java_identifier)
            .cloned()
            .unwrap_or_default();
        if let Some(resolved) = component_cache.get_resolved_components(java_identifier) {
            resolved.apply_patch_to(&mut gathered);
        }
        if let Some(patch) = &self.component_patch {
            patch.apply_patch_to(&mut gathered);
        }
        if let Some(components) = &self.components {
            components
                .to_data_components()
                .apply_patch_to(&mut gathered);
        }
        gathered
    }

    /// Java `GeyserItemStack.getComponent`: a stack patch (including an explicit removal) wins
    /// over session-resolved and static item defaults.
    pub fn get_component(
        &self,
        java_identifier: &str,
        component_cache: &ComponentCache,
        component_type: DataComponentType,
    ) -> Option<DataComponentValue> {
        self.gather_components(java_identifier, component_cache)
            .get(component_type)
            .cloned()
    }

    /// Java `GeyserItemStack.hasComponent` over the gathered component map.
    pub fn has_gathered_component(
        &self,
        java_identifier: &str,
        component_cache: &ComponentCache,
        component_type: DataComponentType,
    ) -> bool {
        self.gather_components(java_identifier, component_cache)
            .contains(component_type)
    }

    /// Check if the item has any non-base components
    pub fn has_non_base_components(&self) -> bool {
        self.components.is_some()
    }

    /// Convert this stack into a recipe ingredient descriptor, for matching against/declaring
    /// live-inventory-derived recipes.
    ///
    /// Ported from: `GeyserItemStack.asIngredient()` (upstream commit
    /// b641d78923d2a02a9daf3598226668659f043127, "Fix dynamic recipe input ingredient matching
    /// (#6165)"). Java forces the resulting `ItemStack`'s amount to 1 (`getItemStack(1)`) since
    /// an ingredient descriptor only needs to identify *what* is required, not how many are
    /// currently stacked; this matters for [`crate::inventory::recipe_util::translate_to_input`],
    /// which reads the descriptor's count back out.
    pub fn as_ingredient(&self) -> crate::inventory::recipe::SlotDisplay {
        use crate::inventory::recipe::SlotDisplay;

        if self.is_empty() {
            return SlotDisplay::Empty;
        }
        if !self.has_non_base_components() {
            SlotDisplay::Item(self.java_id())
        } else {
            SlotDisplay::ItemStack {
                item_id: self.java_id(),
                count: 1,
                components: self.components().cloned(),
            }
        }
    }

    /// Convert this stack into a recipe *result* slot display - always the full item
    /// representation (never the `Item(id)` shorthand `as_ingredient` uses), preserving the
    /// real count and components so Bedrock displays the exact crafted item.
    ///
    /// Ported from: the unconditional `new ItemStackSlotDisplay(item)` construction in
    /// `JavaContainerSetSlotTranslator.updateCraftingGrid`/`updateSmithingTableOutput` - notably
    /// *not* `asIngredient()`, which only those methods' *ingredient* positions use.
    pub fn as_result_display(&self) -> crate::inventory::recipe::SlotDisplay {
        use crate::inventory::recipe::SlotDisplay;

        debug_assert!(!self.is_empty(), "recipe result slot must not be empty");
        SlotDisplay::ItemStack {
            item_id: self.java_id(),
            count: self.amount(),
            components: self.components().cloned(),
        }
    }

    /// Resolve a recipe [`SlotDisplay`] down to a single concrete item stack, matching Java's
    /// static `GeyserItemStack.from(GeyserSession, SlotDisplay)`.
    ///
    /// Ported from: `GeyserItemStack.from(GeyserSession, SlotDisplay)`.
    ///
    /// Takes `&TagCache`/`&ItemMappings` rather than `&GeyserSession` (Java's parameter, which
    /// is `@Nullable` there to support a static-context caller this port doesn't have) for the
    /// same testability reason narrower signatures are used elsewhere in this module (see
    /// `util::inventory_utils::accepts_as_input`): these are the only two pieces of session
    /// state this method actually needs (tag membership for [`SlotDisplay::Tag`], item
    /// identifiers for the [`SlotDisplay::Dyed`] dye-color lookup).
    ///
    /// Java's `switch` only has cases for `Empty`/`Item`/`ItemStack`/`Composite`/`Tag`/`Dyed`/
    /// `OnlyWithComponent`/`WithAnyPotion` - notably **not** `WithRemainderSlotDisplay` (unlike
    /// `RecipeUtil.translateToInput`, which does handle it). A [`SlotDisplay::WithRemainder`]
    /// here falls through to Java's `default` arm (log a warning, return `EMPTY`), matched
    /// below rather than being unwrapped to its `input`.
    pub fn from_slot_display(
        tag_cache: &TagCache,
        item_mappings: &ItemMappings,
        slot_display: &SlotDisplay,
    ) -> GeyserItemStack {
        match slot_display {
            SlotDisplay::Empty => GeyserItemStack::EMPTY,
            SlotDisplay::Item(item_id) => GeyserItemStack::new(*item_id, 1),
            SlotDisplay::ItemStack {
                item_id,
                count,
                components,
            } => match components {
                Some(components) => {
                    GeyserItemStack::with_components(*item_id, *count, components.clone())
                }
                None => GeyserItemStack::new(*item_id, *count),
            },
            // Just create the first display - matches Java's comment verbatim.
            SlotDisplay::Composite(contents) => match contents.first() {
                Some(first) => Self::from_slot_display(tag_cache, item_mappings, first),
                None => GeyserItemStack::EMPTY,
            },
            SlotDisplay::Tag(tag) => {
                // Again, just create an itemstack of the first item in the tag, if possible
                // (matches Java's comment). Java also null-checks `session` here since its
                // parameter is `@Nullable`; this port's `&TagCache` reference can't be null, so
                // that check has no Rust equivalent.
                let key = ResourceKey::parse(tag);
                let items = tag_cache.get_raw(&tag_registry::item(), &key);
                match items.first() {
                    Some(&item_id) => GeyserItemStack::new(item_id, 1),
                    None => GeyserItemStack::EMPTY,
                }
            }
            SlotDisplay::Dyed { dye, target } => {
                // This probably works... MC does it a little differently. This whole method is
                // kind of cursed anyway. (Matches Java's comment verbatim.)
                let dye_stack = Self::from_slot_display(tag_cache, item_mappings, dye);
                let dye_color = dye_color_of(item_mappings, &dye_stack).unwrap_or(DyeColor::White);
                let mut target_stack = Self::from_slot_display(tag_cache, item_mappings, target);
                let current = target_stack.components().and_then(|c| c.dyed_color);
                let mixed = color_utils::mix_dyes(current, &[dye_color]);
                target_stack.components_mut().dyed_color = Some(mixed);
                target_stack
            }
            SlotDisplay::OnlyWithComponent {
                source,
                component_id,
            } => {
                let stack = Self::from_slot_display(tag_cache, item_mappings, source);
                let has = DataComponentType::from_id(*component_id)
                    .is_some_and(|component| stack.has_component(component));
                if has {
                    stack
                } else {
                    GeyserItemStack::EMPTY
                }
            }
            SlotDisplay::WithAnyPotion(display) => {
                // Just create one item stack with the first potion, WATER (matches Java's comment).
                let mut stack = Self::from_slot_display(tag_cache, item_mappings, display);
                stack.set_potion_contents(Potion::Water.to_component());
                stack
            }
            SlotDisplay::WithRemainder { .. } => {
                tracing::warn!("Unsure how to convert to ItemStack: {slot_display:?}");
                GeyserItemStack::EMPTY
            }
        }
    }

    /// Whether this item stack has the given data component present, matching Java's
    /// `GeyserItemStack.has(DataComponentType<?>)`.
    ///
    /// Ported from: `GeyserItemStack.has` (`asItem().gatherComponents(componentCache,
    /// components).contains(component)`). Java checks the *full* merged component set - base
    /// item registry defaults plus any instance patch. This port's [`ItemComponents`] only
    /// tracks patch/instance-level values (the same limitation documented on
    /// [`GeyserItemStack::max_damage`]/[`GeyserItemStack::is_damageable`] elsewhere in this
    /// type, not a new gap introduced here) - so this only reports patch-level presence, and
    /// only for the component kinds [`ItemComponents`] tracks at all. Untracked/unrecognized
    /// component types report `false` (same observable result as a genuinely-absent component).
    pub fn has_component(&self, component: DataComponentType) -> bool {
        let Some(components) = self.components() else {
            return false;
        };
        match component {
            DataComponentType::CustomName => components.custom_name.is_some(),
            DataComponentType::Damage => components.damage.is_some(),
            DataComponentType::MaxStackSize => components.max_stack_size.is_some(),
            DataComponentType::MaxDamage => components.max_damage.is_some(),
            DataComponentType::Unbreakable => components.unbreakable.is_some(),
            DataComponentType::Enchantments => components.enchantments.is_some(),
            DataComponentType::StoredEnchantments => components.stored_enchantments.is_some(),
            DataComponentType::Lore => components.lore.is_some(),
            DataComponentType::DyedColor => components.dyed_color.is_some(),
            DataComponentType::Trim => components.trim.is_some(),
            DataComponentType::PotionContents => components.potion_contents.is_some(),
            DataComponentType::Equippable => components.equippable_slot.is_some(),
            DataComponentType::CanBreak => components.can_break.is_some(),
            DataComponentType::CanPlaceOn => components.can_place_on.is_some(),
            DataComponentType::RepairCost => components.repair_cost.is_some(),
            _ => false,
        }
    }

    /// A deterministic content hash used to detect whether this item stack changed.
    ///
    /// Mirrors the purpose of Java's `ItemStack#hashCode()`, which
    /// `LecternInventoryTranslator#updateBook` uses to detect whether the book in a
    /// lectern changed (`!Objects.equals(book.hashCode(), container.getCurrentBookHash())`).
    /// We don't have a Java-identical hash algorithm to port (it's `Object.hashCode()` over
    /// a third-party NBT/component library), so this hashes the fields we track instead;
    /// it only needs to be stable for identical stacks and change when content changes,
    /// same as Java's usage of it here. Never returns 0 for a non-empty stack so it never
    /// collides with the "no book received yet" sentinel used by lectern handling.
    pub fn content_hash(&self) -> i32 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        self.java_id.hash(&mut hasher);
        self.amount.hash(&mut hasher);
        // ItemComponents doesn't derive Hash (some nested types are float-bearing / enum
        // wrappers around external data), so hash its stable Debug representation instead.
        format!("{:?}", self.components).hash(&mut hasher);

        let hash = hasher.finish() as i32;
        if hash == 0 {
            1
        } else {
            hash
        }
    }

    /// Get the equippable slot if this item has an equippable component
    pub fn equippable_slot(&self) -> Option<crate::entity::EquipmentSlot> {
        self.components.as_ref().and_then(|c| c.equippable_slot)
    }

    /// Check if this item is equippable in a specific slot
    pub fn is_equippable_in(&self, slot: crate::entity::EquipmentSlot) -> bool {
        self.equippable_slot() == Some(slot)
    }

    /// Get the custom name of this item, if any
    ///
    /// Returns the custom name component value (may contain JSON formatting).
    pub fn custom_name(&self) -> Option<&str> {
        self.components
            .as_ref()
            .and_then(|c| c.custom_name.as_deref())
    }

    /// Get the maximum stack size for this item
    pub fn max_stack_size(&self) -> i32 {
        if let Some(ref components) = self.components {
            if let Some(max) = components.max_stack_size {
                return max;
            }
        }
        // Default max stack size - should query item registry
        64
    }

    /// Get the maximum damage (durability) for this item
    pub fn max_damage(&self) -> i32 {
        if let Some(ref components) = self.components {
            if let Some(max) = components.max_damage {
                return max;
            }
        }
        0
    }

    /// Get the current damage value
    pub fn damage(&self) -> i32 {
        if let Some(ref components) = self.components {
            if let Some(damage) = components.damage {
                return damage.max(0).min(self.max_damage());
            }
        }
        0
    }

    /// Get the anvil repair cost (`DataComponentTypes.REPAIR_COST`), or `0` if absent.
    ///
    /// Ported from: `GeyserItemStack.getComponentElseGet(DataComponentTypes.REPAIR_COST, () -> 0)`
    /// (`AnvilInventoryUpdater.getRepairCost`).
    pub fn repair_cost(&self) -> i32 {
        self.components
            .as_ref()
            .and_then(|components| components.repair_cost)
            .unwrap_or(0)
    }

    /// Check if the item is damageable
    pub fn is_damageable(&self) -> bool {
        if let Some(ref components) = self.components {
            if components.unbreakable == Some(true) {
                return false;
            }
            return components.max_damage.is_some() && components.damage.is_some();
        }
        false
    }

    /// Check if the item is damaged
    pub fn is_damaged(&self) -> bool {
        self.is_damageable() && self.damage() > 0
    }

    /// Check if the next damage will break the item
    pub fn next_damage_will_break(&self) -> bool {
        self.is_damageable() && self.damage() >= self.max_damage() - 1
    }

    /// Create a copy of this item stack
    pub fn copy(&self) -> Self {
        self.copy_with_amount(self.amount)
    }

    /// Create a copy with a different amount
    pub fn copy_with_amount(&self, amount: i32) -> Self {
        if self.is_empty() {
            return Self::EMPTY;
        }
        Self {
            java_id: self.java_id,
            amount,
            net_id: self.net_id,
            components: self.components.clone(),
            component_patch: self.component_patch.clone(),
            bundle_data: self.bundle_data.as_ref().map(|d| d.deep_copy()),
        }
    }

    /// Get bundle data if this is a bundle item
    pub fn bundle_data(&self) -> Option<&BundleData> {
        self.bundle_data.as_ref()
    }

    /// Get mutable bundle data if this is a bundle item
    pub fn bundle_data_mut(&mut self) -> Option<&mut BundleData> {
        self.bundle_data.as_mut()
    }

    /// Set bundle data for this item
    pub fn set_bundle_data(&mut self, data: Option<BundleData>) {
        self.bundle_data = data;
    }

    /// Changes what a bundle contains. Its contents component follows, as that is what Java and
    /// the other checks of an item look at. Returns `None` if this isn't a bundle.
    pub fn edit_bundle<R>(&mut self, edit: impl FnOnce(&mut Vec<GeyserItemStack>) -> R) -> Option<R> {
        let bundle = self.bundle_data.as_mut()?;
        let result = edit(bundle.contents_mut());
        bundle.mark_modified();
        let contents = bundle.contents().iter().map(GeyserItemStack::to_template).collect();
        self.component_patch.get_or_insert_with(DataComponents::new).put(
            DataComponentType::BundleContents,
            DataComponentValue::ItemStackList(contents),
        );
        Some(result)
    }

    fn to_template(&self) -> ItemStackTemplate {
        ItemStackTemplate {
            item_id: self.java_id(),
            count: self.amount(),
            data_components: self.component_patch.clone().unwrap_or_default(),
        }
    }

    /// The stack as it is sent to the Java server
    ///
    /// Ported from: `GeyserItemStack.getItemStack(int)`
    pub fn to_java(&self, amount: i32) -> ItemStackJava {
        if self.is_empty() || amount <= 0 {
            return ItemStackJava::empty();
        }
        ItemStackJava {
            item_id: self.java_id,
            count: amount,
            data_components: self.component_patch.clone().unwrap_or_default(),
        }
    }

    /// Get the bundle ID (-1 if not a bundle)
    pub fn bundle_id(&self) -> i32 {
        self.bundle_data
            .as_ref()
            .map(|d| d.bundle_id())
            .unwrap_or(-1)
    }

    /// Set potion contents for this item
    ///
    /// Sets the `DataComponentTypes.POTION_CONTENTS` component on the item stack. Used when
    /// translating from Bedrock to Java to set the potion type (matches
    /// `PotionItem.translateToJava`'s `itemStack.getOrCreateComponents().put(POTION_CONTENTS,
    /// potion.toComponent())`).
    pub fn set_potion_contents(&mut self, contents: PotionContents) {
        self.components_mut().potion_contents = Some(contents);
    }
}

impl Default for GeyserItemStack {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl PartialEq for GeyserItemStack {
    fn eq(&self, other: &Self) -> bool {
        self.java_id == other.java_id && self.amount == other.amount && self.net_id == other.net_id
    }
}

/// Resolve the [`DyeColor`] a dye item stack represents, for [`GeyserItemStack::from_slot_display`]'s
/// `Dyed` handling.
///
/// Matches Java's `DyeColor.getOrDefault(from(session, dye).getComponent(DataComponentTypes.DYE),
/// DyeColor.WHITE)` (the `getOrDefault`/`WHITE` fallback is applied by the caller, not here).
///
/// This port doesn't track `DataComponentTypes.DYE` as an [`ItemComponents`] field - it isn't
/// part of the wire `DataComponentPatch` this codebase decodes (see
/// `geyserite_protocol_java::data::DataComponentType`'s doc on not modeling every variant), and
/// no other caller needs it. A dye item's `DYE` *base* component is, item-for-item, defined to
/// equal its own color (e.g. `minecraft:red_dye`'s base `DYE` component is `RED`) - Java's own
/// `item_components.json` sets it that way for every dye item - so this derives the same result
/// from the resolved stack's Java identifier instead, via the existing
/// [`DyeColor::from_java_identifier`] lookup, stripping the `minecraft:`/`_dye` wrapping. Returns
/// `None` if the stack isn't a `..._dye` item (matches Java's `getComponent` returning `null` for
/// any stack that has no `DYE` component at all).
fn dye_color_of(item_mappings: &ItemMappings, stack: &GeyserItemStack) -> Option<DyeColor> {
    let mapping: &ItemMapping = item_mappings.get_mapping(stack.java_id())?;
    let identifier = mapping
        .java_identifier
        .strip_prefix("minecraft:")?
        .strip_suffix("_dye")?;
    DyeColor::from_java_identifier(identifier)
}

/// Check if two item stacks can be stacked together
///
/// Items can only stack if they have the same ID and identical components. An empty stack stacks
/// with nothing: a click on it swaps the cursor and the slot instead of merging them.
///
/// Ported from: `InventoryUtils.canStack`.
pub fn can_stack(item1: &GeyserItemStack, item2: &GeyserItemStack) -> bool {
    if item1.is_empty() || item2.is_empty() {
        return false;
    }
    item1.is_same_item(item2)
        && item1.components == item2.components
        && item1.component_patch == item2.component_patch
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gather_components_merges_resource_defaults_resolved_values_and_patch_removals() {
        use crate::registry::populator::DataComponentRegistryPopulator;
        use crate::session::cache::registry_cache::TrimMaterial;
        use geyserite_protocol_java::data::TrimMaterialHolder;

        DataComponentRegistryPopulator::populate();
        DataComponentRegistryPopulator::load_resolvable_components();

        let mut registries = crate::session::cache::RegistryCache::new();
        registries.load_trim_materials(vec![(
            "redstone".to_string(),
            7,
            TrimMaterial {
                id: String::new(),
                registry_id: 7,
                color: String::new(),
                trim_item: String::new(),
            },
        )]);
        let mut cache = ComponentCache::new();
        cache.resolve_components(&registries);

        let mut patch = DataComponents::new();
        patch.put(DataComponentType::MaxStackSize, DataComponentValue::Int(16));
        patch.mark_removed(DataComponentType::ProvidesTrimMaterial);
        let stack = GeyserItemStack::with_data_components(745, 1, patch);
        let gathered = stack.gather_components("minecraft:redstone", &cache);

        // Static mapping default exists, patch has precedence, and explicit removal wins even
        // over the session's resolved default.
        assert_eq!(gathered.get_int(DataComponentType::MaxStackSize), Some(16));
        assert!(gathered.get_provides_trim_material().is_none());

        let base_stack = GeyserItemStack::new(745, 1);
        assert!(matches!(
            base_stack.get_component(
                "minecraft:redstone",
                &cache,
                DataComponentType::ProvidesTrimMaterial,
            ),
            Some(DataComponentValue::ProvidesTrimMaterial(
                TrimMaterialHolder::RegistryId(7)
            ))
        ));
        assert!(base_stack.has_gathered_component(
            "minecraft:redstone",
            &cache,
            DataComponentType::ProvidesTrimMaterial,
        ));
    }

    #[test]
    fn test_from_data_components_reads_trim() {
        use geyserite_protocol_java::data::TrimMaterialHolder;
        use geyserite_protocol_java::packets::TrimPatternHolder;

        let mut data = DataComponents::new();
        assert!(ItemComponents::from_data_components(&data).trim.is_none());

        data.set_trim(ArmorTrim {
            material: TrimMaterialHolder::RegistryId(5),
            pattern: TrimPatternHolder::RegistryId(3),
        });

        let components = ItemComponents::from_data_components(&data);
        let trim = components.trim.expect("trim component should be read");
        assert_eq!(trim.material, TrimMaterialHolder::RegistryId(5));
        assert_eq!(trim.pattern, TrimPatternHolder::RegistryId(3));
    }

    #[test]
    fn test_from_data_components_reads_potion_contents() {
        let mut data = DataComponents::new();
        assert!(ItemComponents::from_data_components(&data)
            .potion_contents
            .is_none());

        data.set_potion_contents(PotionContents {
            potion_id: 21,
            custom_color: -1,
        });

        let components = ItemComponents::from_data_components(&data);
        let potion_contents = components
            .potion_contents
            .expect("potion_contents component should be read");
        assert_eq!(potion_contents.potion_id, 21);
        assert_eq!(potion_contents.custom_color, -1);
    }

    #[test]
    fn test_to_data_components_round_trips_potion_contents() {
        let mut components = ItemComponents::default();
        components.potion_contents = Some(PotionContents {
            potion_id: 25,
            custom_color: -1,
        });

        let data = components.to_data_components();
        let potion_contents = data
            .get_potion_contents()
            .expect("potion_contents should round-trip through to_data_components");
        assert_eq!(potion_contents.potion_id, 25);
    }

    #[test]
    fn test_set_potion_contents_stores_on_item_stack() {
        let mut item = GeyserItemStack::new(1, 1);
        item.set_potion_contents(PotionContents {
            potion_id: 25,
            custom_color: -1,
        });

        let potion_contents = item
            .components()
            .and_then(|c| c.potion_contents.as_ref())
            .expect("set_potion_contents should store into components");
        assert_eq!(potion_contents.potion_id, 25);
    }

    #[test]
    fn test_empty_item() {
        let item = GeyserItemStack::EMPTY;
        assert!(item.is_empty());
        assert_eq!(item.java_id(), 0);
        assert_eq!(item.amount(), 0);
    }

    #[test]
    fn test_new_item() {
        let item = GeyserItemStack::new(1, 64);
        assert!(!item.is_empty());
        assert_eq!(item.java_id(), 1);
        assert_eq!(item.amount(), 64);
    }

    #[test]
    fn test_zero_amount_is_empty() {
        let item = GeyserItemStack::new(1, 0);
        assert!(item.is_empty());
    }

    #[test]
    fn test_copy() {
        let item = GeyserItemStack::new(1, 32);
        let copy = item.copy();
        assert_eq!(item.java_id(), copy.java_id());
        assert_eq!(item.amount(), copy.amount());
    }

    #[test]
    fn test_add_sub() {
        let mut item = GeyserItemStack::new(1, 32);
        item.add(10);
        assert_eq!(item.amount(), 42);
        item.sub(5);
        assert_eq!(item.amount(), 37);
    }

    #[test]
    fn test_as_ingredient_empty() {
        assert_eq!(
            GeyserItemStack::EMPTY.as_ingredient(),
            crate::inventory::recipe::SlotDisplay::Empty
        );
    }

    #[test]
    fn test_as_ingredient_no_components_is_plain_item() {
        let item = GeyserItemStack::new(5, 64);
        assert_eq!(
            item.as_ingredient(),
            crate::inventory::recipe::SlotDisplay::Item(5)
        );
    }

    #[test]
    fn test_as_ingredient_with_components_forces_count_one() {
        let mut components = ItemComponents::default();
        components.custom_name = Some("Fancy".to_string());
        let item = GeyserItemStack::with_components(5, 64, components.clone());
        assert_eq!(
            item.as_ingredient(),
            crate::inventory::recipe::SlotDisplay::ItemStack {
                item_id: 5,
                count: 1,
                components: Some(components),
            }
        );
    }

    #[test]
    fn test_as_result_display_preserves_count() {
        let item = GeyserItemStack::new(5, 3);
        assert_eq!(
            item.as_result_display(),
            crate::inventory::recipe::SlotDisplay::ItemStack {
                item_id: 5,
                count: 3,
                components: None,
            }
        );
    }

    #[test]
    fn test_can_stack() {
        let item1 = GeyserItemStack::new(1, 32);
        let item2 = GeyserItemStack::new(1, 16);
        let item3 = GeyserItemStack::new(2, 16);

        assert!(can_stack(&item1, &item2));
        assert!(!can_stack(&item1, &item3));
        assert!(!can_stack(&item1, &GeyserItemStack::EMPTY));
        assert!(!can_stack(&GeyserItemStack::EMPTY, &item1));
        assert!(!can_stack(&GeyserItemStack::EMPTY, &GeyserItemStack::EMPTY));
    }

    // ==================== has_component ====================

    #[test]
    fn test_has_component_empty_stack_is_always_false() {
        assert!(!GeyserItemStack::EMPTY.has_component(DataComponentType::CustomName));
    }

    #[test]
    fn test_has_component_reports_tracked_field_presence() {
        let mut components = ItemComponents::default();
        components.custom_name = Some("Fancy".to_string());
        let item = GeyserItemStack::with_components(5, 1, components);

        assert!(item.has_component(DataComponentType::CustomName));
        assert!(!item.has_component(DataComponentType::Damage));
    }

    #[test]
    fn test_has_component_untracked_type_is_false() {
        // `Rarity` isn't one of the component kinds `ItemComponents` tracks - matches Java's
        // "component genuinely absent" outcome for anything this simplified model can't see.
        let mut components = ItemComponents::default();
        components.custom_name = Some("Fancy".to_string());
        let item = GeyserItemStack::with_components(5, 1, components);
        assert!(!item.has_component(DataComponentType::Rarity));
    }

    // ==================== from_slot_display ====================

    fn dye_item_mapping(java_id: i32, dye_name: &str) -> ItemMapping {
        ItemMapping {
            java_id,
            bedrock_runtime_id: java_id,
            bedrock_identifier: format!("minecraft:{dye_name}_dye"),
            java_identifier: format!("minecraft:{dye_name}_dye"),
            stack_size: 64,
            is_block: false,
            is_entity_placer: false,
            bedrock_block_runtime_id: None,
            default_block_state_id: 0,
            bedrock_data: 0,
        }
    }

    #[test]
    fn test_from_slot_display_empty() {
        let tags = TagCache::new();
        let mappings = ItemMappings::new();
        let stack = GeyserItemStack::from_slot_display(&tags, &mappings, &SlotDisplay::Empty);
        assert!(stack.is_empty());
    }

    #[test]
    fn test_from_slot_display_item_is_amount_one() {
        let tags = TagCache::new();
        let mappings = ItemMappings::new();
        let stack = GeyserItemStack::from_slot_display(&tags, &mappings, &SlotDisplay::Item(7));
        assert_eq!(stack.java_id(), 7);
        assert_eq!(stack.amount(), 1);
    }

    #[test]
    fn test_from_slot_display_item_stack_carries_components() {
        let tags = TagCache::new();
        let mappings = ItemMappings::new();
        let mut components = ItemComponents::default();
        components.custom_name = Some("Named".to_string());
        let display = SlotDisplay::ItemStack {
            item_id: 9,
            count: 4,
            components: Some(components.clone()),
        };
        let stack = GeyserItemStack::from_slot_display(&tags, &mappings, &display);
        assert_eq!(stack.java_id(), 9);
        assert_eq!(stack.amount(), 4);
        assert_eq!(stack.components(), Some(&components));
    }

    #[test]
    fn test_from_slot_display_composite_uses_first_or_empty() {
        let tags = TagCache::new();
        let mappings = ItemMappings::new();

        let empty_composite = SlotDisplay::Composite(vec![]);
        assert!(GeyserItemStack::from_slot_display(&tags, &mappings, &empty_composite).is_empty());

        let composite = SlotDisplay::Composite(vec![SlotDisplay::Item(3), SlotDisplay::Item(4)]);
        let stack = GeyserItemStack::from_slot_display(&tags, &mappings, &composite);
        assert_eq!(stack.java_id(), 3);
    }

    #[test]
    fn test_from_slot_display_tag_uses_first_tagged_item_or_empty() {
        let mappings = ItemMappings::new();
        let tags = TagCache::new();

        // No tag loaded at all -> empty.
        let display = SlotDisplay::Tag("minecraft:planks".to_string());
        assert!(GeyserItemStack::from_slot_display(&tags, &mappings, &display).is_empty());

        let mut item_tags = std::collections::HashMap::new();
        item_tags.insert(tag_registry::item(), {
            let mut m = std::collections::HashMap::new();
            m.insert(ResourceKey::minecraft("planks"), vec![10, 11, 12]);
            m
        });
        tags.load_tags(item_tags);

        let stack = GeyserItemStack::from_slot_display(&tags, &mappings, &display);
        assert_eq!(stack.java_id(), 10);
        assert_eq!(stack.amount(), 1);
    }

    #[test]
    fn test_from_slot_display_with_remainder_is_unhandled_matching_java() {
        // `GeyserItemStack.from`'s Java switch has no `WithRemainderSlotDisplay` case (unlike
        // `RecipeUtil.translateToInput`) - falls to the default warn+EMPTY branch.
        let tags = TagCache::new();
        let mappings = ItemMappings::new();
        let display = SlotDisplay::WithRemainder {
            input: Box::new(SlotDisplay::Item(1)),
            remainder: Box::new(SlotDisplay::Item(2)),
        };
        assert!(GeyserItemStack::from_slot_display(&tags, &mappings, &display).is_empty());
    }

    #[test]
    fn test_dye_color_of_derives_from_dye_item_identifier() {
        let mut mappings = ItemMappings::new();
        mappings.add(dye_item_mapping(50, "red"));

        let stack = GeyserItemStack::new(50, 1);
        assert_eq!(dye_color_of(&mappings, &stack), Some(DyeColor::Red));
    }

    #[test]
    fn test_dye_color_of_none_for_non_dye_item() {
        let mut mappings = ItemMappings::new();
        mappings.add(ItemMapping {
            java_id: 1,
            bedrock_runtime_id: 1,
            bedrock_identifier: "minecraft:stick".to_string(),
            java_identifier: "minecraft:stick".to_string(),
            stack_size: 64,
            is_block: false,
            is_entity_placer: false,
            bedrock_block_runtime_id: None,
            default_block_state_id: 0,
            bedrock_data: 0,
        });

        let stack = GeyserItemStack::new(1, 1);
        assert_eq!(dye_color_of(&mappings, &stack), None);
    }

    #[test]
    fn test_from_slot_display_dyed_mixes_dye_into_target() {
        let tags = TagCache::new();
        let mut mappings = ItemMappings::new();
        mappings.add(dye_item_mapping(50, "red"));

        let display = SlotDisplay::Dyed {
            dye: Box::new(SlotDisplay::Item(50)),
            target: Box::new(SlotDisplay::Item(200)), // e.g. leather armor
        };
        let stack = GeyserItemStack::from_slot_display(&tags, &mappings, &display);
        assert_eq!(stack.java_id(), 200);
        let dyed_color = stack
            .components()
            .and_then(|c| c.dyed_color)
            .expect("Dyed display must set dyed_color");
        // Mixing a single dye with no prior color is (approximately) that dye's own diffuse
        // color - same expectation `color_utils`'s own `mix_dyes` tests use.
        assert_eq!(
            dyed_color,
            color_utils::argb_color(
                0,
                color_utils::argb_red(DyeColor::Red.texture_diffuse_color()),
                color_utils::argb_green(DyeColor::Red.texture_diffuse_color()),
                color_utils::argb_blue(DyeColor::Red.texture_diffuse_color()),
            )
        );
    }

    #[test]
    fn test_from_slot_display_dyed_defaults_to_white_for_unknown_dye_item() {
        let tags = TagCache::new();
        let mappings = ItemMappings::new(); // no mapping registered for item 999 at all

        let display = SlotDisplay::Dyed {
            dye: Box::new(SlotDisplay::Item(999)),
            target: Box::new(SlotDisplay::Item(200)),
        };
        let stack = GeyserItemStack::from_slot_display(&tags, &mappings, &display);
        let dyed_color = stack
            .components()
            .and_then(|c| c.dyed_color)
            .expect("dyed_color set");
        assert_eq!(
            dyed_color,
            color_utils::argb_color(
                0,
                color_utils::argb_red(DyeColor::White.texture_diffuse_color()),
                color_utils::argb_green(DyeColor::White.texture_diffuse_color()),
                color_utils::argb_blue(DyeColor::White.texture_diffuse_color()),
            )
        );
    }

    #[test]
    fn test_from_slot_display_only_with_component_present() {
        let tags = TagCache::new();
        let mappings = ItemMappings::new();

        // Build a source display resolving to an item stack that has the component tracked.
        let mut components = ItemComponents::default();
        components.custom_name = Some("Named".to_string());
        let source = SlotDisplay::ItemStack {
            item_id: 5,
            count: 1,
            components: Some(components),
        };
        let display = SlotDisplay::OnlyWithComponent {
            source: Box::new(source),
            component_id: DataComponentType::CustomName as i32,
        };
        let stack = GeyserItemStack::from_slot_display(&tags, &mappings, &display);
        assert_eq!(stack.java_id(), 5);
    }

    #[test]
    fn test_from_slot_display_only_with_component_absent_yields_empty() {
        let tags = TagCache::new();
        let mappings = ItemMappings::new();

        let source = SlotDisplay::Item(5); // no components at all
        let display = SlotDisplay::OnlyWithComponent {
            source: Box::new(source),
            component_id: DataComponentType::CustomName as i32,
        };
        let stack = GeyserItemStack::from_slot_display(&tags, &mappings, &display);
        assert!(stack.is_empty());
    }

    #[test]
    fn test_from_slot_display_only_with_component_unknown_id_is_absent() {
        let tags = TagCache::new();
        let mappings = ItemMappings::new();

        let source = SlotDisplay::Item(5);
        let display = SlotDisplay::OnlyWithComponent {
            source: Box::new(source),
            component_id: 999_999, // not a known DataComponentType ID
        };
        let stack = GeyserItemStack::from_slot_display(&tags, &mappings, &display);
        assert!(stack.is_empty());
    }

    #[test]
    fn test_from_slot_display_with_any_potion_sets_water() {
        let tags = TagCache::new();
        let mappings = ItemMappings::new();
        let display = SlotDisplay::WithAnyPotion(Box::new(SlotDisplay::Item(42)));
        let stack = GeyserItemStack::from_slot_display(&tags, &mappings, &display);
        assert_eq!(stack.java_id(), 42);
        let potion_contents = stack
            .components()
            .and_then(|c| c.potion_contents.as_ref())
            .expect("WithAnyPotion must set potion_contents");
        assert_eq!(
            potion_contents.potion_id,
            Potion::Water.to_component().potion_id
        );
    }
}
