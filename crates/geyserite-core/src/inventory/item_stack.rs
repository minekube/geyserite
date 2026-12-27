//! Geyser item stack wrapper
//!
//! Ported from: org/geysermc/geyser/inventory/GeyserItemStack.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/GeyserItemStack.java

use std::borrow::Cow;

use geyserite_protocol_java::data::{
    DataComponentType, DataComponentValue, DataComponents, EquipmentSlot, ItemStackTemplate,
    PotionContents, TooltipDisplay,
};
use geyserite_protocol_java::packets::ItemStackJava;

use crate::inventory::banner::DyeColor;
use crate::inventory::potion::Potion;
use crate::inventory::recipe::SlotDisplay;
use crate::inventory::stored_components::ItemComponents;
use crate::registry::java::{JavaRegistries, JavaRegistryProvider};
use crate::registry::populator::data_component_registry_populator::{
    default_component, default_component_for_item, default_components_for_item, resolvable_components,
};
use crate::session::cache::bundle_cache::BundleData;
use crate::session::cache::ComponentCache;
use crate::text::brief;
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
    /// The components that the server sent or that were changed since, on top of the default ones
    /// of the item
    pub(super) components: Option<ItemComponents>,
    /// Bundle data (if this item is a bundle)
    bundle_data: Option<Box<BundleData>>,
}

impl GeyserItemStack {
    /// The empty item stack (air)
    pub const EMPTY: GeyserItemStack = GeyserItemStack {
        java_id: 0, // Air ID
        amount: 0,
        net_id: 0,
        components: None,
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
            bundle_data: None,
        }
    }

    /// Creates a stack with a component patch. Java has none for an empty one.
    pub fn with_data_components(java_id: i32, amount: i32, components: DataComponents) -> Self {
        let components = Some(components).filter(|it| !it.is_empty()).map(ItemComponents::from);
        Self { components, ..Self::new(java_id, amount) }
    }

    /// A stack that Java describes in a recipe
    pub fn from_template(stack: &ItemStackTemplate) -> Self {
        Self::with_data_components(stack.item_id, stack.count, stack.data_components.clone())
    }

    /// A stack without components, or [`Self::EMPTY`]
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

    /// Changes to air are dropped, so that it stays the same as [`Self::EMPTY`]
    fn drops_change(&self) -> bool {
        let air = self.java_id == Self::AIR_ID;
        if air {
            tracing::debug!("Ignoring a change to an empty item stack");
        }
        air
    }

    /// Set the stack amount
    pub fn set_amount(&mut self, amount: i32) {
        if !self.drops_change() {
            self.amount = amount;
        }
    }

    /// Add to the stack amount
    pub fn add(&mut self, count: i32) {
        self.set_amount(self.amount + count);
    }

    /// Subtract from the stack amount
    pub fn sub(&mut self, count: i32) {
        self.set_amount(self.amount - count);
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
        if !self.drops_change() {
            self.net_id = net_id;
        }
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

    /// The components that differ from the default ones of the item, if there are any. This may have to read
    /// them from the disk.
    ///
    /// Ported from: `GeyserItemStack.getComponents`
    pub fn component_patch(&self) -> Option<DataComponents> {
        self.loaded_components().filter(|_| !self.is_empty())
    }

    /// The stack with its components in memory, for those who look at them more than once
    pub fn loaded(&self) -> Cow<'_, Self> {
        match &self.components {
            Some(stored @ ItemComponents::Stored(_)) => {
                Cow::Owned(Self { components: Some(stored.loaded()), ..self.clone() })
            }
            _ => Cow::Borrowed(self),
        }
    }

    fn loaded_components(&self) -> Option<DataComponents> {
        self.components.as_ref().map(ItemComponents::get)
    }

    /// Whether [`Self::component_patch`] is the same, mostly without reading it
    pub fn has_same_components(&self, other: &Self) -> bool {
        let patch = |stack: &Self| stack.components.clone().filter(|_| !stack.is_empty());
        patch(self) == patch(other)
    }

    /// Whether a broken disk lost the components, also of something inside of a bundle. In creative mode the
    /// server would believe that the item has none.
    pub fn has_lost_components(&self) -> bool {
        self.components.as_ref().is_some_and(ItemComponents::are_lost)
            || self.bundle_data().is_some_and(|bundle| bundle.contents().iter().any(Self::has_lost_components))
    }

    /// Large components that didn't change since the last call aren't kept in here
    pub(super) fn store_old_components(&mut self) {
        if let Some(components) = &mut self.components {
            components.store_if_old();
        }
        let bundle = self.bundle_data.iter_mut().flat_map(|bundle| bundle.contents_mut());
        bundle.for_each(Self::store_old_components);
    }

    /// Ported from: `GeyserItemStack.getOrCreateComponents`
    pub fn components_mut(&mut self) -> &mut DataComponents {
        if self.drops_change() {
            // What is put in here is neither shown nor compared
            self.components = None;
        }
        self.components.get_or_insert_with(|| DataComponents::new().into()).get_mut()
    }

    /// Looks up a component in the patch, which may remove it, and then in the default components
    /// of the item.
    ///
    /// Use [`Self::get_component`] for the ones that depend on a registry of the server, such as
    /// the instrument of a goat horn.
    ///
    /// Ported from: `GeyserItemStack.getComponent`
    pub fn component(&self, component: DataComponentType) -> Option<Cow<'_, DataComponentValue>> {
        if self.is_empty() {
            return None;
        }
        let of_stack = match &self.components {
            Some(ItemComponents::Loaded(patch, _)) => {
                let value = patch.get(component).map(Cow::Borrowed);
                value.ok_or_else(|| patch.is_removed(component))
            }
            Some(stored) => {
                let patch = stored.get();
                let value = patch.get(component).cloned().map(Cow::Owned);
                value.ok_or_else(|| patch.is_removed(component))
            }
            None => Err(false),
        };
        match of_stack {
            Ok(value) => Some(value),
            Err(true) => None,
            Err(false) => default_component(self.java_id, component).map(Cow::Borrowed),
        }
    }

    fn int_component(&self, component: DataComponentType) -> Option<i32> {
        match &*self.component(component)? {
            DataComponentValue::Int(value) => Some(*value),
            _ => None,
        }
    }

    /// Gathers static item defaults, this session's resolved defaults, and the stack patch in
    /// Java's `Item.gatherComponents(componentGetter, patch)` order.
    pub fn gather_components(
        &self,
        java_identifier: &str,
        component_cache: &ComponentCache,
    ) -> DataComponents {
        let mut gathered = default_components_for_item(java_identifier).unwrap_or_default();
        if let Some(resolved) = component_cache.get_resolved_components(java_identifier) {
            resolved.apply_patch_to(&mut gathered);
        }
        if let Some(patch) = self.loaded_components() {
            patch.apply_patch_to(&mut gathered);
        }
        if let Some(display) = gathered.get(DataComponentType::TooltipDisplay).and_then(with_split_lines) {
            gathered.put(DataComponentType::TooltipDisplay, display);
        }
        gathered
    }

    /// The patch wins over the default components, also if it removes one. The default ones that
    /// name an entry of a registry are missing if the server doesn't have the entry.
    ///
    /// Ported from: `GeyserItemStack.getComponent`, `Item.getComponent`
    pub fn get_component(
        &self,
        java_identifier: &str,
        component_cache: &ComponentCache,
        component_type: DataComponentType,
    ) -> Option<DataComponentValue> {
        if let Some(patch) = self.loaded_components() {
            if patch.is_removed(component_type) {
                return None;
            }
            if let Some(value) = patch.get(component_type) {
                return Some(value.clone());
            }
        }
        let resolved = component_cache
            .get_resolved_components(java_identifier)
            .filter(|_| has_resolvable_component(self.java_id, component_type));
        match resolved {
            Some(resolved) => resolved.get(component_type),
            None => default_component_for_item(java_identifier, component_type),
        }
        .cloned()
    }

    /// What the item has if the stack doesn't say anything else
    ///
    /// Ported from: `Item.getComponent`
    fn default_component<'a>(
        &self,
        component: DataComponentType,
        component_cache: &'a ComponentCache,
    ) -> Option<&'a DataComponentValue> {
        let resolved = has_resolvable_component(self.java_id, component)
            .then(|| component_cache.resolved_components_by_id(self.java_id))
            .flatten();
        match resolved {
            Some(resolved) => resolved.get(component),
            None => default_component(self.java_id, component),
        }
    }

    /// Java `GeyserItemStack.hasComponent` over the gathered component map.
    pub fn has_gathered_component(
        &self,
        java_identifier: &str,
        component_cache: &ComponentCache,
        component_type: DataComponentType,
    ) -> bool {
        let own = self.loaded_components();
        let resolved = component_cache.get_resolved_components(java_identifier);
        for patch in [own.as_ref(), resolved].into_iter().flatten() {
            if patch.contains(component_type) || patch.is_removed(component_type) {
                return patch.contains(component_type);
            }
        }
        default_component_for_item(java_identifier, component_type).is_some()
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
    pub fn as_ingredient(&self) -> SlotDisplay {

        if self.is_empty() {
            return SlotDisplay::Empty;
        }
        if !self.has_non_base_components() {
            SlotDisplay::Item(self.java_id())
        } else {
            SlotDisplay::ItemStack(ItemStackTemplate { count: 1, ..self.to_template() })
        }
    }

    /// Convert this stack into a recipe *result* slot display - always the full item
    /// representation (never the `Item(id)` shorthand `as_ingredient` uses), preserving the
    /// real count and components so Bedrock displays the exact crafted item.
    ///
    /// Ported from: the unconditional `new ItemStackSlotDisplay(item)` construction in
    /// `JavaContainerSetSlotTranslator.updateCraftingGrid`/`updateSmithingTableOutput` - notably
    /// *not* `asIngredient()`, which only those methods' *ingredient* positions use.
    pub fn as_result_display(&self) -> SlotDisplay {

        debug_assert!(!self.is_empty(), "recipe result slot must not be empty");
        SlotDisplay::ItemStack(self.to_template())
    }

    /// Resolve a recipe [`SlotDisplay`] down to a single concrete item stack, matching Java's
    /// static `GeyserItemStack.from(GeyserSession, SlotDisplay)`.
    ///
    /// Ported from: `GeyserItemStack.from(GeyserSession, SlotDisplay)`.
    ///
    /// Java's `switch` only has cases for `Empty`/`Item`/`ItemStack`/`Composite`/`Tag`/`Dyed`/
    /// `OnlyWithComponent`/`WithAnyPotion` - notably **not** `WithRemainderSlotDisplay` (unlike
    /// `RecipeUtil.translateToInput`, which does handle it). A [`SlotDisplay::WithRemainder`]
    /// here falls through to Java's `default` arm (log a warning, return `EMPTY`), matched
    /// below rather than being unwrapped to its `input`.
    pub fn from_slot_display(
        registries: &JavaRegistryProvider,
        slot_display: &SlotDisplay,
    ) -> GeyserItemStack {
        match slot_display {
            SlotDisplay::Empty => GeyserItemStack::EMPTY,
            SlotDisplay::Item(item_id) => GeyserItemStack::new(*item_id, 1),
            SlotDisplay::ItemStack(stack) => Self::from_template(stack),
            // Just create the first display - matches Java's comment verbatim.
            SlotDisplay::Composite(contents) => match contents.first() {
                Some(first) => Self::from_slot_display(registries, first),
                None => GeyserItemStack::EMPTY,
            },
            SlotDisplay::Tag(tag) => {
                // Again, just create an itemstack of the first item in the tag, if possible
                match registries.holders(JavaRegistries::ITEM, tag).first() {
                    Some(&item_id) => GeyserItemStack::new(item_id, 1),
                    None => GeyserItemStack::EMPTY,
                }
            }
            SlotDisplay::Dyed { dye, target } => {
                // This probably works... MC does it a little differently. This whole method is
                // kind of cursed anyway. (Matches Java's comment verbatim.)
                let dye_stack = Self::from_slot_display(registries, dye);
                let dye_color = DyeColor::get_or_default(
                    dye_stack.int_component(DataComponentType::Dye),
                    DyeColor::White,
                );
                let mut target_stack = Self::from_slot_display(registries, target);
                let current = target_stack.int_component(DataComponentType::DyedColor);
                let mixed = color_utils::mix_dyes(current, &[dye_color]);
                target_stack
                    .components_mut()
                    .put(DataComponentType::DyedColor, DataComponentValue::Int(mixed));
                target_stack
            }
            SlotDisplay::OnlyWithComponent {
                source,
                component_id,
            } => {
                let stack = Self::from_slot_display(registries, source);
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
                let mut stack = Self::from_slot_display(registries, display);
                stack.set_potion_contents(Potion::Water.to_component());
                stack
            }
            SlotDisplay::WithRemainder { .. }
            | SlotDisplay::AnyFuel
            | SlotDisplay::SmithingTrim { .. } => {
                tracing::warn!("Unsure how to convert to ItemStack: {}", brief(format_args!("{slot_display:?}")));
                GeyserItemStack::EMPTY
            }
        }
    }

    /// Whether this item stack has the component, either in its patch or by default.
    ///
    /// Ported from: `GeyserItemStack.has`
    pub fn has_component(&self, component: DataComponentType) -> bool {
        if self.component(component).is_some() {
            return true;
        }
        // Those that every session looks up in the registries of its server
        let removed = self.loaded_components().is_some_and(|patch| patch.is_removed(component));
        !self.is_empty() && !removed && has_resolvable_component(self.java_id, component)
    }

    /// A deterministic content hash used to detect whether this item stack changed.
    ///
    /// Mirrors the purpose of Java's `ItemStack#hashCode()`, which
    /// `LecternInventoryTranslator#updateBook` uses to detect whether the book in a
    /// lectern changed (`!Objects.equals(book.hashCode(), container.getCurrentBookHash())`).
    /// It only needs to be stable for identical stacks and change when content changes. Never returns 0 for a non-empty stack so it never
    /// collides with the "no book received yet" sentinel used by lectern handling.
    pub fn content_hash(&self) -> i32 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        self.java_id.hash(&mut hasher);
        self.amount.hash(&mut hasher);
        self.loaded_components().as_ref().map(DataComponents::content_hash).hash(&mut hasher);

        let hash = hasher.finish() as i32;
        if hash == 0 {
            1
        } else {
            hash
        }
    }

    /// Check if this item is equippable in a specific slot
    pub fn is_equippable_in(&self, slot: EquipmentSlot) -> bool {
        matches!(
            self.component(DataComponentType::Equippable).as_deref(),
            Some(DataComponentValue::Equippable(equippable)) if equippable.slot == slot
        )
    }

    /// The custom name of this item as a JSON text component, if any
    pub fn custom_name(&self) -> Option<String> {
        match self.component(DataComponentType::CustomName)?.into_owned() {
            DataComponentValue::TextComponent(name) => Some(name),
            _ => None,
        }
    }

    /// Whether this is a loaded crossbow
    pub fn has_charged_projectiles(&self) -> bool {
        matches!(
            self.component(DataComponentType::ChargedProjectiles).as_deref(),
            Some(DataComponentValue::ItemStackList(projectiles)) if !projectiles.is_empty()
        )
    }

    /// Get the maximum stack size for this item
    pub fn max_stack_size(&self) -> i32 {
        self.int_component(DataComponentType::MaxStackSize).unwrap_or(1)
    }

    /// Get the maximum damage (durability) for this item
    pub fn max_damage(&self) -> i32 {
        self.int_component(DataComponentType::MaxDamage).unwrap_or(0)
    }

    /// Get the current damage value
    pub fn damage(&self) -> i32 {
        // Damage can't be negative
        let damage = self.int_component(DataComponentType::Damage).unwrap_or(0).max(0);
        damage.min(self.max_damage())
    }

    /// The anvil repair cost
    pub fn repair_cost(&self) -> i32 {
        self.int_component(DataComponentType::RepairCost).unwrap_or(0)
    }

    /// Check if the item is damageable
    pub fn is_damageable(&self) -> bool {
        self.component(DataComponentType::MaxDamage).is_some()
            && self.component(DataComponentType::Unbreakable).is_none()
            && self.component(DataComponentType::Damage).is_some()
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
            bundle_data: self.bundle_data.as_ref().map(|data| Box::new(data.deep_copy())),
        }
    }

    /// Get bundle data if this is a bundle item
    pub fn bundle_data(&self) -> Option<&BundleData> {
        self.bundle_data.as_deref()
    }

    /// Get mutable bundle data if this is a bundle item
    pub fn bundle_data_mut(&mut self) -> Option<&mut BundleData> {
        self.bundle_data.as_deref_mut()
    }

    /// Set bundle data for this item
    pub fn set_bundle_data(&mut self, data: Option<BundleData>) {
        if !self.drops_change() {
            self.bundle_data = data.map(Box::new);
        }
    }

    /// Changes what a bundle contains. Its contents component follows, as that is what Java and
    /// the other checks of an item look at. Returns `None` if this isn't a bundle.
    pub fn edit_bundle<R>(&mut self, edit: impl FnOnce(&mut Vec<GeyserItemStack>) -> R) -> Option<R> {
        let bundle = self.bundle_data.as_mut()?;
        let result = edit(bundle.contents_mut());
        bundle.mark_modified();
        let contents = bundle.contents().iter().map(GeyserItemStack::to_template).collect();
        if bundle.contents().is_empty() {
            // Empty list = no component = should delete
            if let Some(components) = &mut self.components {
                components.get_mut().remove(DataComponentType::BundleContents);
            }
        } else {
            self.components_mut().put(
                DataComponentType::BundleContents,
                DataComponentValue::ItemStackList(contents),
            );
        }
        Some(result)
    }

    fn to_template(&self) -> ItemStackTemplate {
        ItemStackTemplate {
            item_id: self.java_id(),
            count: self.amount(),
            data_components: self.loaded_components().unwrap_or_default(),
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
            data_components: self.loaded_components().unwrap_or_default(),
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
        self.components_mut().set_potion_contents(contents);
    }
}

impl From<&ItemStackJava> for GeyserItemStack {
    fn from(item: &ItemStackJava) -> Self {
        if item.is_empty() {
            Self::EMPTY
        } else if item.data_components.is_empty() {
            Self::new(item.item_id, item.count)
        } else {
            Self::with_data_components(item.item_id, item.count, item.data_components.clone())
        }
    }
}

impl Default for GeyserItemStack {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl PartialEq for GeyserItemStack {
    fn eq(&self, other: &Self) -> bool {
        self.java_id == other.java_id
            && (self.java_id == Self::AIR_ID
                || self.amount == other.amount
                    && self.net_id == other.net_id
                    && self.components == other.components)
    }
}

/// Whether the default components of the item have this one, with a value that depends on the
/// registries of the server
fn has_resolvable_component(java_id: i32, component: DataComponentType) -> bool {
    resolvable_components(java_id).iter().any(|resolvable| resolvable.component() == component)
}

/// Check if two item stacks can be stacked together
///
/// Items can only stack if they have the same ID and identical components, no matter whether the server names
/// a default one. An empty stack stacks with nothing: a click on it swaps the cursor and the slot instead of
/// merging them.
///
/// Ported from: `InventoryUtils.canStack`.
pub fn can_stack(item1: &GeyserItemStack, item2: &GeyserItemStack, component_cache: &ComponentCache) -> bool {
    if item1.is_empty() || item2.is_empty() || !item1.is_same_item(item2) {
        return false;
    }
    if item1.components == item2.components {
        return true;
    }
    // What a broken disk lost looks like the default
    if item1.has_lost_components() || item2.has_lost_components() {
        return false;
    }
    let patches = [item1, item2].map(|item| item.loaded_components().unwrap_or_default());
    // All others are the default ones for both
    let mut named = patches.iter().flat_map(|patch| patch.component_types().chain(patch.removed_types()));
    named.all(|component| {
        let [own, other] = [&patches[0], &patches[1]].map(|patch| {
            // Java keeps a removed one as `null` in the map, which isn't the same as none
            if patch.is_removed(component) {
                return Err(());
            }
            let value = patch.get(component).or_else(|| item1.default_component(component, component_cache));
            Ok(value.map(|value| with_split_lines(value).map_or(Cow::Borrowed(value), Cow::Owned)))
        });
        own == other
    })
}

/// ViaVersion turns this off for every item of a server before 26.4, which nothing here translates. Such an item
/// wouldn't stack with, or be crafted from, the same one without it. `None` if the value stays as it is.
///
/// Ported from: `Item.gatherComponents`, https://github.com/GeyserMC/Geyser/issues/6342
fn with_split_lines(value: &DataComponentValue) -> Option<DataComponentValue> {
    match value {
        DataComponentValue::TooltipDisplay(display) if !display.split_lines => {
            Some(DataComponentValue::TooltipDisplay(Box::new(TooltipDisplay { split_lines: true, ..(**display).clone() })))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::populator::DataComponentRegistryPopulator;
    use geyserite_protocol_java::data::{HolderSet, ResourceKey};

    #[test]
    fn test_gather_components_merges_resource_defaults_resolved_values_and_patch_removals() {
        use crate::session::cache::registry::JavaRegistryTagCache;
        use geyserite_protocol_java::data::TrimMaterialHolder;

        DataComponentRegistryPopulator::load_resolvable_components();

        let registries = JavaRegistryTagCache::default();
        registries.set_for_test(&[("minecraft:trim_material", &[("iron", None), ("redstone", None)])]);
        let registries = registries.get();
        let mut cache = ComponentCache::new();
        cache.resolve_components(&registries);

        let mut patch = DataComponents::new();
        patch.put(DataComponentType::MaxStackSize, DataComponentValue::Int(16));
        patch.mark_removed(DataComponentType::ProvidesTrimMaterial);
        let stack = GeyserItemStack::with_data_components(id_of("minecraft:redstone"), 1, patch);
        let gathered = stack.gather_components("minecraft:redstone", &cache);

        // Static mapping default exists, patch has precedence, and explicit removal wins even
        // over the session's resolved default.
        assert_eq!(gathered.get_int(DataComponentType::MaxStackSize), Some(16));
        assert!(gathered.get_provides_trim_material().is_none());
        let one = |component| stack.get_component("minecraft:redstone", &cache, component);
        assert_eq!(one(DataComponentType::MaxStackSize), Some(DataComponentValue::Int(16)));
        assert_eq!(one(DataComponentType::ProvidesTrimMaterial), None);
        assert_eq!(one(DataComponentType::Rarity), gathered.get(DataComponentType::Rarity).cloned());

        let base_stack = GeyserItemStack::new(id_of("minecraft:redstone"), 1);
        assert_eq!(
            base_stack.get_component(
                "minecraft:redstone",
                &cache,
                DataComponentType::ProvidesTrimMaterial,
            ),
            Some(DataComponentValue::ProvidesTrimMaterial(Box::new(TrimMaterialHolder::RegistryId(1)))),
        );
        assert!(base_stack.has_gathered_component(
            "minecraft:redstone",
            &cache,
            DataComponentType::ProvidesTrimMaterial,
        ));
    }

    /// A server that has other materials doesn't get the number that redstone has in Minecraft
    #[test]
    fn a_default_component_needs_its_entry_on_the_server() {
        use crate::session::cache::registry::JavaRegistryTagCache;

        DataComponentRegistryPopulator::load_resolvable_components();
        let registries = JavaRegistryTagCache::default();
        registries.set_for_test(&[("minecraft:trim_material", &[("test:ruby", None)])]);
        let mut cache = ComponentCache::new();
        cache.resolve_components(&registries.get());

        let redstone = GeyserItemStack::new(id_of("minecraft:redstone"), 1);
        let component = |cache: &ComponentCache, component| {
            redstone.get_component("minecraft:redstone", cache, component)
        };
        let material = DataComponentType::ProvidesTrimMaterial;
        assert_eq!(component(&cache, material), None);
        let size = DataComponentType::MaxStackSize;
        assert_eq!(component(&cache, size), Some(DataComponentValue::Int(64)));
        // Before the server has sent its registries
        assert!(component(&ComponentCache::new(), material).is_some());
    }

    #[test]
    fn a_component_that_is_the_default_one_doesnt_keep_items_apart() {
        use crate::session::cache::registry::JavaRegistryTagCache;
        use geyserite_protocol_java::data::TrimMaterialHolder;

        DataComponentRegistryPopulator::load_resolvable_components();
        let registries = JavaRegistryTagCache::default();
        registries.set_for_test(&[("minecraft:trim_material", &[("iron", None), ("redstone", None)])]);
        let mut cache = ComponentCache::new();
        cache.resolve_components(&registries.get());

        let redstone = |edit: &dyn Fn(&mut DataComponents)| {
            let mut patch = DataComponents::new();
            edit(&mut patch);
            GeyserItemStack::with_data_components(id_of("minecraft:redstone"), 1, patch)
        };
        let stacks = |edit: &dyn Fn(&mut DataComponents)| {
            let (plain, item) = (redstone(&|_| {}), redstone(edit));
            assert_eq!(can_stack(&plain, &item, &cache), can_stack(&item, &plain, &cache));
            can_stack(&item, &plain, &cache)
        };
        let size = |size| move |patch: &mut DataComponents| {
            patch.put(DataComponentType::MaxStackSize, DataComponentValue::Int(size));
        };
        assert!(stacks(&size(64)));
        assert!(!stacks(&size(16)));
        assert!(!stacks(&|patch| patch.mark_removed(DataComponentType::MaxStackSize)));
        // Java also tells this one from none, although the item doesn't have it
        assert!(!stacks(&|patch| patch.mark_removed(DataComponentType::Damage)));

        // The number of the material on this server
        let material = |id| move |patch: &mut DataComponents| {
            let material = DataComponentValue::ProvidesTrimMaterial(Box::new(TrimMaterialHolder::RegistryId(id)));
            patch.put(DataComponentType::ProvidesTrimMaterial, material);
        };
        assert!(stacks(&material(1)));
        assert!(!stacks(&material(0)));

        // As ViaVersion sends every item of a server before 26.4
        let display = |hide_tooltip| move |patch: &mut DataComponents| {
            let display = TooltipDisplay { split_lines: false, hide_tooltip, hidden_components: vec![] };
            patch.put(DataComponentType::TooltipDisplay, DataComponentValue::TooltipDisplay(Box::new(display)));
        };
        assert!(stacks(&display(false)));
        assert!(!stacks(&display(true)));
        let gathered = redstone(&display(true)).gather_components("minecraft:redstone", &cache);
        let shown = gathered.get_tooltip_display().unwrap();
        assert!(shown.split_lines && shown.hide_tooltip);
    }

    #[test]
    fn changes_to_air_are_dropped() {
        let mut item = GeyserItemStack::EMPTY;
        item.set_amount(5);
        item.add(3);
        item.sub(1);
        item.set_net_id(7);
        item.set_potion_contents(PotionContents::new(25));
        assert!(item.is_empty());
        assert_eq!((item.amount, item.net_id), (0, 0));
        assert!(item.component_patch().is_none());
        assert!(item == GeyserItemStack::EMPTY);

        let mut stone = GeyserItemStack::new(1, 1);
        stone.add(3);
        stone.sub(1);
        assert_eq!(stone.amount(), 3);
        assert!(stone != GeyserItemStack::EMPTY);
    }

    #[test]
    fn test_set_potion_contents_stores_on_item_stack() {
        let mut item = GeyserItemStack::new(1, 1);
        item.set_potion_contents(PotionContents::new(25));

        let potion_contents = item
            .component_patch()
            .and_then(|patch| patch.get_potion_contents().cloned())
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
            SlotDisplay::Empty
        );
    }

    #[test]
    fn test_as_ingredient_no_components_is_plain_item() {
        let item = GeyserItemStack::new(5, 64);
        assert_eq!(
            item.as_ingredient(),
            SlotDisplay::Item(5)
        );
    }

    #[test]
    fn test_as_ingredient_with_components_forces_count_one() {
        let components = named("Fancy");
        let item = GeyserItemStack::with_data_components(5, 64, components.clone());
        assert_eq!(
            item.as_ingredient(),
            SlotDisplay::ItemStack(ItemStackTemplate {
                item_id: 5,
                count: 1,
                data_components: components,
            })
        );
    }

    #[test]
    fn test_as_result_display_preserves_count() {
        let item = GeyserItemStack::new(5, 3);
        assert_eq!(
            item.as_result_display(),
            SlotDisplay::ItemStack(ItemStackTemplate {
                item_id: 5,
                count: 3,
                data_components: DataComponents::new(),
            })
        );
    }

    #[test]
    fn test_can_stack() {
        let item1 = GeyserItemStack::new(1, 32);
        let item2 = GeyserItemStack::new(1, 16);
        let item3 = GeyserItemStack::new(2, 16);

        let can_stack = |item1: &GeyserItemStack, item2: &GeyserItemStack| can_stack(item1, item2, &ComponentCache::new());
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
        let components = named("Fancy");
        let item = GeyserItemStack::with_data_components(5, 1, components);

        assert!(item.has_component(DataComponentType::CustomName));
        assert!(!item.has_component(DataComponentType::Damage));
    }

    #[test]
    fn test_has_component_knows_the_default_ones() {
        DataComponentRegistryPopulator::load_resolvable_components();
        let mut horn = GeyserItemStack::new(id_of("minecraft:goat_horn"), 1);
        assert!(horn.has_component(DataComponentType::Rarity));
        assert!(horn.has_component(DataComponentType::Instrument));
        horn.components_mut().mark_removed(DataComponentType::Rarity);
        assert!(!horn.has_component(DataComponentType::Rarity));
        assert!(!horn.has_component(DataComponentType::Food));
    }

    #[test]
    fn an_item_has_the_durability_that_is_its_default() {
        let mut sword = GeyserItemStack::new(id_of("minecraft:diamond_sword"), 1);
        assert_eq!((sword.max_stack_size(), sword.max_damage(), sword.damage()), (1, 1561, 0));
        assert!(sword.is_damageable() && !sword.is_damaged());
        sword.components_mut().set_damage(1560);
        assert!(sword.next_damage_will_break());
        sword.components_mut().put(DataComponentType::Unbreakable, DataComponentValue::Unit);
        assert!(!sword.is_damageable());
    }

    // ==================== from_slot_display ====================

    fn named(name: &str) -> DataComponents {
        let mut components = DataComponents::new();
        components.set_custom_name(name.to_string());
        components
    }

    fn id_of(identifier: &str) -> i32 {
        JavaRegistryProvider::default().registry(JavaRegistries::ITEM).id(identifier).unwrap()
    }

    #[test]
    fn test_from_slot_display_empty() {
        let tags = JavaRegistryProvider::default();
        let stack = GeyserItemStack::from_slot_display(&tags, &SlotDisplay::Empty);
        assert!(stack.is_empty());
    }

    #[test]
    fn test_from_slot_display_item_is_amount_one() {
        let tags = JavaRegistryProvider::default();
        let stack = GeyserItemStack::from_slot_display(&tags, &SlotDisplay::Item(7));
        assert_eq!(stack.java_id(), 7);
        assert_eq!(stack.amount(), 1);
    }

    #[test]
    fn test_from_slot_display_item_stack_carries_components() {
        let tags = JavaRegistryProvider::default();
        let components = named("Named");
        let display = SlotDisplay::ItemStack(ItemStackTemplate {
                item_id: 9,
                count: 4,
                data_components: components.clone(),
            });
        let stack = GeyserItemStack::from_slot_display(&tags, &display);
        assert_eq!(stack.java_id(), 9);
        assert_eq!(stack.amount(), 4);
        assert_eq!(stack.component_patch(), Some(components));
    }

    #[test]
    fn test_from_slot_display_composite_uses_first_or_empty() {
        let tags = JavaRegistryProvider::default();

        let empty_composite = SlotDisplay::Composite(vec![]);
        assert!(GeyserItemStack::from_slot_display(&tags, &empty_composite).is_empty());

        let composite = SlotDisplay::Composite(vec![SlotDisplay::Item(3), SlotDisplay::Item(4)]);
        let stack = GeyserItemStack::from_slot_display(&tags, &composite);
        assert_eq!(stack.java_id(), 3);
    }

    #[test]
    fn test_from_slot_display_tag_uses_first_tagged_item_or_empty() {
        let tags = crate::session::cache::registry::JavaRegistryTagCache::default();

        // No tag loaded at all -> empty.
        let display = SlotDisplay::Tag(HolderSet::Tag("minecraft:planks".to_string()));
        assert!(GeyserItemStack::from_slot_display(&tags.get(), &display).is_empty());

        let planks = std::collections::HashMap::from([(ResourceKey::minecraft("planks"), vec![10, 11, 12])]);
        tags.load_tags(std::collections::HashMap::from([(ResourceKey::minecraft("item"), planks)]));

        let stack = GeyserItemStack::from_slot_display(&tags.get(), &display);
        assert_eq!(stack.java_id(), 10);
        assert_eq!(stack.amount(), 1);
    }

    #[test]
    fn test_from_slot_display_with_remainder_is_unhandled_matching_java() {
        // `GeyserItemStack.from`'s Java switch has no `WithRemainderSlotDisplay` case (unlike
        // `RecipeUtil.translateToInput`) - falls to the default warn+EMPTY branch.
        let tags = JavaRegistryProvider::default();
        let display = SlotDisplay::WithRemainder {
            input: Box::new(SlotDisplay::Item(1)),
            remainder: Box::new(SlotDisplay::Item(2)),
        };
        assert!(GeyserItemStack::from_slot_display(&tags, &display).is_empty());
    }

    #[test]
    fn test_from_slot_display_dyed_mixes_dye_into_target() {
        let tags = JavaRegistryProvider::default();

        let display = SlotDisplay::Dyed {
            dye: Box::new(SlotDisplay::Item(id_of("minecraft:red_dye"))),
            target: Box::new(SlotDisplay::Item(200)), // e.g. leather armor
        };
        let stack = GeyserItemStack::from_slot_display(&tags, &display);
        assert_eq!(stack.java_id(), 200);
        let dyed_color = stack
            .int_component(DataComponentType::DyedColor)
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
        let tags = JavaRegistryProvider::default();

        let display = SlotDisplay::Dyed {
            dye: Box::new(SlotDisplay::Item(1)), // not a dye
            target: Box::new(SlotDisplay::Item(200)),
        };
        let stack = GeyserItemStack::from_slot_display(&tags, &display);
        let dyed_color = stack
            .int_component(DataComponentType::DyedColor)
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
        let tags = JavaRegistryProvider::default();

        // Build a source display resolving to an item stack that has the component tracked.
        let components = named("Named");
        let source = SlotDisplay::ItemStack(ItemStackTemplate {
                item_id: 5,
                count: 1,
                data_components: components,
            });
        let display = SlotDisplay::OnlyWithComponent {
            source: Box::new(source),
            component_id: DataComponentType::CustomName as i32,
        };
        let stack = GeyserItemStack::from_slot_display(&tags, &display);
        assert_eq!(stack.java_id(), 5);
    }

    #[test]
    fn test_from_slot_display_only_with_component_absent_yields_empty() {
        let tags = JavaRegistryProvider::default();

        let source = SlotDisplay::Item(5); // no components at all
        let display = SlotDisplay::OnlyWithComponent {
            source: Box::new(source),
            component_id: DataComponentType::CustomName as i32,
        };
        let stack = GeyserItemStack::from_slot_display(&tags, &display);
        assert!(stack.is_empty());
    }

    #[test]
    fn test_from_slot_display_only_with_component_unknown_id_is_absent() {
        let tags = JavaRegistryProvider::default();

        let source = SlotDisplay::Item(5);
        let display = SlotDisplay::OnlyWithComponent {
            source: Box::new(source),
            component_id: 999_999, // not a known DataComponentType ID
        };
        let stack = GeyserItemStack::from_slot_display(&tags, &display);
        assert!(stack.is_empty());
    }

    #[test]
    fn test_from_slot_display_with_any_potion_sets_water() {
        let tags = JavaRegistryProvider::default();
        let display = SlotDisplay::WithAnyPotion(Box::new(SlotDisplay::Item(42)));
        let stack = GeyserItemStack::from_slot_display(&tags, &display);
        assert_eq!(stack.java_id(), 42);
        let potion_contents = stack
            .component_patch()
            .and_then(|patch| patch.get_potion_contents().cloned())
            .expect("WithAnyPotion must set potion_contents");
        assert_eq!(
            potion_contents.potion_id,
            Potion::Water.to_component().potion_id
        );
    }
}
