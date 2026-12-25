//! Inventory utility functions
//!
//! Ported from: org/geysermc/geyser/util/InventoryUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/InventoryUtils.java
//!
//! Contains helper functions for inventory management including opening,
//! closing, and updating inventories.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use crate::inventory::recipe::{RecipeCache, RecipeData, SlotDisplay};
use crate::inventory::updater::container_id;
use crate::inventory::{GeyserItemStack, Inventory, InventoryHolderRef};
use crate::registry::java::{JavaRegistries, JavaRegistryProvider};
use crate::session::GeyserSession;
use crate::translator::protocol::java::inventory::merchant_offers::open_merchant;
use bedrock_protocol_rs::packet::InventorySlotPacket;
use geyserite_protocol_java::data::DataComponentType;

/// Stores the last used recipe network ID.
///
/// Since 1.16.200 (and for server-authoritative inventories),
/// each recipe needs a unique network ID (or else in .200 the client crashes).
pub static LAST_RECIPE_NET_ID: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);

/// An arbitrary, negative long used to delay the opening of virtual inventories
/// until the client is likely ready for it.
///
/// The BedrockNetworkStackLatencyTranslator will call `open_pending_inventory`,
/// which would finish opening the inventory.
pub const MAGIC_VIRTUAL_INVENTORY_HACK: i64 = -9876543210;

/// The main entrypoint to open an inventory.
///
/// It will mark inventories as pending when the client isn't ready to open the new inventory yet.
///
/// Ported from: `InventoryUtils.openInventory`
pub fn open_inventory(session: &GeyserSession, holder: &InventoryHolderRef) {
    session.set_current_inventory(Some(holder.clone()));
    let not_ready = session.is_closing_inventory()
        || !session.is_upstream_initialized()
        || session.pending_or_current_bedrock_inventory_id() != -1;
    if not_ready {
        // Wait for close confirmation from client before opening the new inventory.
        // Handled in BedrockContainerCloseTranslator
        // or - client hasn't yet loaded in; wait until inventory is shown
        holder.set_pending(session, true);
        tracing::debug!(
            "Inventory {} set pending: closing_inv={}, pending_inv_id={}",
            holder.java_id(),
            session.is_closing_inventory(),
            session.pending_or_current_bedrock_inventory_id()
        );
        return;
    }
    display_inventory(session, holder);
}

/// Opens the player's own inventory, which the client asks for and waits until it is told to.
pub fn open_player_inventory(session: &GeyserSession) {
    let _turn = session.inventory_turn();
    if session.current_inventory().is_none() {
        open_inventory(session, &InventoryHolderRef::Player);
    }
}

/// Called when the Bedrock client is ready to open a pending inventory.
///
/// Due to the nature of possible changes in the delayed time, this method also re-checks for
/// changes that might have occurred in the time. For example, a queued virtual inventory might
/// be "outdated", so we wouldn't open it.
///
/// Ported from: `InventoryUtils.openPendingInventory`
pub fn open_pending_inventory(session: &GeyserSession) {
    let _turn = session.inventory_turn();
    let Some(holder) = session.current_inventory() else {
        session.set_pending_or_current_bedrock_inventory_id(-1);
        return;
    };

    let bedrock_id = holder.bedrock_id();
    if bedrock_id == session.pending_or_current_bedrock_inventory_id() {
        // Don't re-open an inventory that is already open
        if !holder.is_pending(session) && holder.is_displayed(session) {
            tracing::debug!("Container with id {bedrock_id} is already displayed!");
            return;
        }
        open_and_update_inventory(session, &holder);
        return;
    }

    tracing::debug!("Opening pending inventory {bedrock_id}");
    display_inventory(session, &holder);
    if let Some(container) = holder.container() {
        let offers = container.inventory_mut().merchant.pending_offers.take();
        if let Some(offers) = offers {
            open_merchant(session, container, offers);
        }
    }
}

/// Prepares and displays the current inventory.
///
/// If necessary, it will queue the opening of virtual inventories.
///
/// Ported from: `InventoryUtils.displayInventory`
fn display_inventory(session: &GeyserSession, holder: &InventoryHolderRef) {
    if !holder.prepare(session) {
        // Can occur if we e.g. did not find a spot to put a fake container in
        session.set_pending_or_current_bedrock_inventory_id(-1);
        send_java_container_close(session, holder);
        session.set_current_inventory(None);
        return;
    }
    session.set_pending_or_current_bedrock_inventory_id(holder.bedrock_id());
    if holder.requires_opening_delay() {
        holder.set_pending(session, true);
        schedule_inventory_open(session);
    } else {
        open_and_update_inventory(session, holder);
    }
}

/// Opens the pending inventory as soon as the client answers.
///
/// Ported from: `InventoryUtils.scheduleInventoryOpen`
pub fn schedule_inventory_open(session: &GeyserSession) {
    let Some(weak) = session.get_arc().map(|session| std::sync::Arc::downgrade(&session)) else {
        return;
    };
    session.send_network_latency_stack_packet(MAGIC_VIRTUAL_INVENTORY_HACK, true, move || {
        if let Some(session) = weak.upgrade() {
            if session.pending_or_current_bedrock_inventory_id() != -1 {
                open_pending_inventory(&session);
            }
        }
    });
}

fn open_and_update_inventory(session: &GeyserSession, holder: &InventoryHolderRef) {
    holder.open(session);
    holder.update_inventory(session);
}

/// Ported from: `InventoryUtils.sendJavaContainerClose`
pub fn send_java_container_close(session: &GeyserSession, holder: &InventoryHolderRef) {
    if holder.with_inventory(session, Inventory::should_confirm_container_close) {
        session.send_container_close(holder.java_id());
    }
}

/// Ported from: `InventoryUtils.updateCursor`
pub fn update_cursor(session: &GeyserSession) {
    let cursor = session.player_inventory().read().cursor().clone();
    let item = session.item_data(&cursor);
    session.send_packet(&InventorySlotPacket::new(container_id::UI, 0, item));
}

/// Closes the inventory with the Java id.
pub fn close_inventory_by_id(session: &GeyserSession, java_id: i32, confirm: bool) {
    close_inventory(session, session.get_inventory(java_id).as_ref(), confirm);
}

/// Closes an inventory. `confirm` tells whether to wait for the client to process that before a
/// new inventory is opened.
///
/// Ported from: `InventoryUtils.closeInventory`
pub fn close_inventory(session: &GeyserSession, holder: Option<&InventoryHolderRef>, confirm: bool) {
    session.set_cursor(GeyserItemStack::EMPTY);
    update_cursor(session);

    if let Some(holder) = holder {
        // Must be set first: lecterns reset it while they close, as the client doesn't confirm it
        if confirm && holder.is_displayed(session) && !holder.is_pending(session) {
            session.set_closing_inventory(true);
        }
        holder.close(session, confirm);
        session.forget_bundles_of(holder);
        tracing::debug!(
            "Closed inventory: java_id={}, bedrock_id={}, waiting_on_confirm={}",
            holder.java_id(),
            holder.bedrock_id(),
            session.is_closing_inventory()
        );
    }
    session.set_current_inventory(None);
}

/// Check if an item stack represents air or has no count
pub fn is_empty(item: &GeyserItemStack) -> bool {
    item.is_empty() || item.amount() <= 0
}

/// Get the next recipe network ID
pub fn next_recipe_net_id() -> i32 {
    LAST_RECIPE_NET_ID.fetch_add(1, Ordering::SeqCst)
}

/// Reset the recipe network ID counter
pub fn reset_recipe_net_id() {
    LAST_RECIPE_NET_ID.store(1, Ordering::SeqCst);
}

/// Returns whether the given item stack would be accepted by the slot display (i.e. whether
/// `item_stack` satisfies the ingredient/result pattern described by `slot_display`).
///
/// Ported from: `InventoryUtils.acceptsAsInput(GeyserSession, SlotDisplay, GeyserItemStack)`.
///
/// Takes `&JavaRegistryProvider` rather than the full `&GeyserSession` Java's signature uses - the only
/// session state this needs is tag membership lookups (the `Tag` branch), and narrowing the
/// dependency lets this run in plain unit tests without constructing a full session (which
/// needs a live network `Connection` - not practical to mock in this crate; see
/// `crates/bedrock-protocol-rs/CLAUDE.md`).
pub fn accepts_as_input(
    registries: &JavaRegistryProvider,
    slot_display: &SlotDisplay,
    item_stack: &GeyserItemStack,
) -> bool {
    match slot_display {
        SlotDisplay::Empty => item_stack.is_empty(),
        SlotDisplay::Composite(contents) => {
            if contents.len() == 1 {
                return accepts_as_input(registries, &contents[0], item_stack);
            }
            contents
                .iter()
                .any(|display| accepts_as_input(registries, display, item_stack))
        }
        SlotDisplay::WithRemainder { input, .. } => accepts_as_input(registries, input, item_stack),
        SlotDisplay::Item(item_id) => item_stack.java_id() == *item_id,
        SlotDisplay::ItemStack(other) => {
            // Amount check might be flimsy? (matches Java's own comment)
            item_stack.java_id() == other.item_id
                && item_stack.amount() >= other.count
                && item_stack.component_patch()
                    == Some(&other.data_components).filter(|it| !it.is_empty())
        }
        SlotDisplay::Tag(tag) => registries.is_in_set(JavaRegistries::ITEM, tag, item_stack.java_id()),
        SlotDisplay::OnlyWithComponent {
            source,
            component_id,
        } => {
            let has_component =
                DataComponentType::from_id(*component_id)
                    .is_some_and(|component| item_stack.has_component(component));
            has_component && accepts_as_input(registries, source, item_stack)
        }
        // The dye is an output transformation; inputs match the target display.
        SlotDisplay::Dyed { target, .. } => accepts_as_input(registries, target, item_stack),
        // Potion variants only differ in their contents, so compare them without
        SlotDisplay::WithAnyPotion(display) => match display.as_ref() {
            SlotDisplay::ItemStack(stack) => {
                let mut expected = stack.clone();
                expected.data_components.remove(DataComponentType::PotionContents);
                let mut actual = item_stack.component_patch().cloned().unwrap_or_default();
                actual.remove(DataComponentType::PotionContents);
                let actual = GeyserItemStack::with_data_components(
                    item_stack.java_id(),
                    item_stack.amount(),
                    actual,
                );
                accepts_as_input(
                    registries,
                    &SlotDisplay::ItemStack(expected),
                    &actual,
                )
            }
            other => accepts_as_input(registries, other, item_stack),
        },
        SlotDisplay::AnyFuel | SlotDisplay::SmithingTrim { .. } => {
            tracing::warn!("Unknown slot display type: {slot_display:?}");
            false
        }
    }
}

/// Test all known recipes to find one that matches the player's current crafting-grid contents.
///
/// Ported from: `InventoryUtils.getValidRecipe`.
///
/// `output`, if present, is matched against each candidate recipe's declared result (matches
/// Java's `output != null` check). `inventory_getter` maps a 1-indexed crafting-grid slot number
/// to the item currently in it (matches Java's `IntFunction<GeyserItemStack> inventoryGetter`,
/// which in practice is `holder.inventory()::getItem`). Takes `&RecipeCache`/`&JavaRegistryProvider` instead
/// of `&GeyserSession` for the same testability reason as [`accepts_as_input`].
pub fn get_valid_recipe(
    recipe_cache: &RecipeCache,
    registries: &JavaRegistryProvider,
    output: Option<&GeyserItemStack>,
    inventory_getter: impl Fn(i32) -> GeyserItemStack,
    grid_dimensions: i32,
    first_row: i32,
    height: i32,
    first_col: i32,
    width: i32,
) -> Option<Arc<RecipeData>> {
    // Used for shapeless recipes for amount of items needed in recipe
    let mut non_air_count = 0i32;
    for row in first_row..(height + first_row) {
        for col in first_col..(width + first_col) {
            if !inventory_getter(col + (row * grid_dimensions) + 1).is_empty() {
                non_air_count += 1;
            }
        }
    }

    'recipes: for recipe in recipe_cache.crafting_recipes() {
        match recipe.as_ref() {
            RecipeData::Shaped(shaped) => {
                if let Some(output_item) = output {
                    if !accepts_as_input(registries, &shaped.output, output_item) {
                        continue;
                    }
                }
                let ingredients = &shaped.ingredients;
                if shaped.width != width
                    || shaped.height != height
                    || (width * height) as usize != ingredients.len()
                {
                    continue;
                }

                if !test_shaped_recipe(
                    registries,
                    ingredients,
                    &inventory_getter,
                    grid_dimensions,
                    first_row,
                    height,
                    first_col,
                    width,
                ) {
                    let mut mirrored_ingredients: Vec<SlotDisplay> = ingredients.clone();
                    for row in 0..height {
                        for col in 0..width {
                            let index = (col + (row * width)) as usize;
                            let mirrored_index = ((width - 1 - col) + (row * width)) as usize;
                            mirrored_ingredients[index] = ingredients[mirrored_index].clone();
                        }
                    }

                    if *ingredients == mirrored_ingredients
                        || !test_shaped_recipe(
                            registries,
                            &mirrored_ingredients,
                            &inventory_getter,
                            grid_dimensions,
                            first_row,
                            height,
                            first_col,
                            width,
                        )
                    {
                        continue;
                    }
                }
            }
            RecipeData::Shapeless(shapeless) => {
                if let Some(output_item) = output {
                    if !accepts_as_input(registries, &shapeless.output, output_item) {
                        continue;
                    }
                }
                if non_air_count != shapeless.ingredients.len() as i32 {
                    // There is an amount of items on the crafting table that is not the same as
                    // the ingredient count so this is invalid
                    continue;
                }
                for slot_display in &shapeless.ingredients {
                    let mut inventory_has_item = false;
                    // Iterate only over the crafting table to find this item
                    'find_item: for row in first_row..(height + first_row) {
                        for col in first_col..(width + first_col) {
                            let stack = inventory_getter(col + (row * grid_dimensions) + 1);
                            if accepts_as_input(registries, slot_display, &stack) {
                                inventory_has_item = true;
                                break 'find_item;
                            }
                        }
                    }
                    if !inventory_has_item {
                        continue 'recipes;
                    }
                }
            }
            RecipeData::Smithing(_) => {
                // `session.getCraftingRecipes()` (and therefore `RecipeCache::crafting_recipes`)
                // never contains smithing recipes in upstream Java either - those live in the
                // separate `session.getSmithingRecipes()` list (`RecipeCache::smithing_recipes`),
                // matched directly by `updateSmithingTableOutput` rather than through this
                // function. Kept defensive rather than unreachable!() in case that invariant
                // ever changes.
                continue;
            }
        }
        return Some(recipe);
    }
    None
}

/// Test whether every position of a shaped recipe's ingredient list accepts what's currently in
/// the corresponding crafting-grid slot.
///
/// Ported from: `InventoryUtils.testShapedRecipe`.
fn test_shaped_recipe(
    registries: &JavaRegistryProvider,
    ingredients: &[SlotDisplay],
    inventory_getter: &impl Fn(i32) -> GeyserItemStack,
    grid_dimensions: i32,
    first_row: i32,
    height: i32,
    first_col: i32,
    width: i32,
) -> bool {
    let mut ingredient_index = 0usize;
    for row in first_row..(height + first_row) {
        for col in first_col..(width + first_col) {
            let stack = inventory_getter(col + (row * grid_dimensions) + 1);
            let slot_display = &ingredients[ingredient_index];
            ingredient_index += 1;
            if !accepts_as_input(registries, slot_display, &stack) {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use geyserite_protocol_java::data::{DataComponents, HolderSet, ItemStackTemplate, ResourceKey};

    use super::*;
    use crate::inventory::recipe::{
        GeyserShapedRecipe, GeyserShapelessRecipe, GeyserSmithingRecipe,
    };

    #[test]
    fn test_magic_constant() {
        assert_eq!(MAGIC_VIRTUAL_INVENTORY_HACK, -9876543210);
    }

    #[test]
    fn test_recipe_net_id() {
        // Reset first
        reset_recipe_net_id();
        assert_eq!(next_recipe_net_id(), 1);
        assert_eq!(next_recipe_net_id(), 2);
        assert_eq!(next_recipe_net_id(), 3);
    }

    // ==================== accepts_as_input ====================

    #[test]
    fn test_accepts_empty_slot_display() {
        let registries = JavaRegistryProvider::default();
        assert!(accepts_as_input(
            &registries,
            &SlotDisplay::Empty,
            &GeyserItemStack::EMPTY
        ));
        assert!(!accepts_as_input(
            &registries,
            &SlotDisplay::Empty,
            &GeyserItemStack::new(1, 1)
        ));
    }

    #[test]
    fn test_accepts_item_matches_by_id_only() {
        let registries = JavaRegistryProvider::default();
        let display = SlotDisplay::Item(5);
        assert!(accepts_as_input(
            &registries,
            &display,
            &GeyserItemStack::new(5, 1)
        ));
        assert!(accepts_as_input(
            &registries,
            &display,
            &GeyserItemStack::new(5, 64)
        ));
        assert!(!accepts_as_input(
            &registries,
            &display,
            &GeyserItemStack::new(6, 1)
        ));
    }

    #[test]
    fn test_accepts_item_stack_checks_id_count_and_components() {
        let registries = JavaRegistryProvider::default();
        let display = SlotDisplay::ItemStack(ItemStackTemplate {
                item_id: 5,
                count: 2,
                data_components: DataComponents::new(),
            });
        // Same id, enough count, matching (absent) components.
        assert!(accepts_as_input(
            &registries,
            &display,
            &GeyserItemStack::new(5, 2)
        ));
        assert!(accepts_as_input(
            &registries,
            &display,
            &GeyserItemStack::new(5, 3)
        ));
        // Not enough count.
        assert!(!accepts_as_input(
            &registries,
            &display,
            &GeyserItemStack::new(5, 1)
        ));
        // Wrong id.
        assert!(!accepts_as_input(
            &registries,
            &display,
            &GeyserItemStack::new(6, 2)
        ));

        // Components must match too.
        let mut components = geyserite_protocol_java::data::DataComponents::new();
        components.set_custom_name("Named".to_string());
        let named_stack = GeyserItemStack::with_data_components(5, 2, components.clone());
        assert!(!accepts_as_input(&registries, &display, &named_stack));

        let display_with_components = SlotDisplay::ItemStack(ItemStackTemplate {
                item_id: 5,
                count: 2,
                data_components: components,
            });
        assert!(accepts_as_input(
            &registries,
            &display_with_components,
            &named_stack
        ));
    }

    #[test]
    fn test_accepts_composite_any_match() {
        let registries = JavaRegistryProvider::default();
        let display = SlotDisplay::Composite(vec![SlotDisplay::Item(1), SlotDisplay::Item(2)]);
        assert!(accepts_as_input(
            &registries,
            &display,
            &GeyserItemStack::new(2, 1)
        ));
        assert!(!accepts_as_input(
            &registries,
            &display,
            &GeyserItemStack::new(3, 1)
        ));
    }

    #[test]
    fn test_accepts_composite_single_content_unwraps() {
        let registries = JavaRegistryProvider::default();
        let display = SlotDisplay::Composite(vec![SlotDisplay::Item(1)]);
        assert!(accepts_as_input(
            &registries,
            &display,
            &GeyserItemStack::new(1, 1)
        ));
    }

    #[test]
    fn test_accepts_with_remainder_delegates_to_input() {
        let registries = JavaRegistryProvider::default();
        let display = SlotDisplay::WithRemainder {
            input: Box::new(SlotDisplay::Item(1)),
            remainder: Box::new(SlotDisplay::Item(999)),
        };
        assert!(accepts_as_input(
            &registries,
            &display,
            &GeyserItemStack::new(1, 1)
        ));
        assert!(!accepts_as_input(
            &registries,
            &display,
            &GeyserItemStack::new(999, 1)
        ));
    }

    #[test]
    fn test_accepts_tag_checks_membership() {
        let cache = crate::session::cache::registry::JavaRegistryTagCache::default();
        let planks = HashMap::from([(ResourceKey::minecraft("planks"), vec![10, 11, 12])]);
        cache.load_tags(HashMap::from([(ResourceKey::minecraft("item"), planks)]));
        let registries = cache.get();

        let display = SlotDisplay::Tag(HolderSet::Tag("minecraft:planks".to_string()));
        assert!(accepts_as_input(
            &registries,
            &display,
            &GeyserItemStack::new(11, 1)
        ));
        assert!(!accepts_as_input(
            &registries,
            &display,
            &GeyserItemStack::new(99, 1)
        ));
    }

    #[test]
    fn test_accepts_only_with_component_requires_component_and_source_match() {
        let registries = JavaRegistryProvider::default();
        let display = SlotDisplay::OnlyWithComponent {
            source: Box::new(SlotDisplay::Item(5)),
            component_id: geyserite_protocol_java::data::DataComponentType::CustomName as i32,
        };

        // Right item id, but the component isn't present.
        assert!(!accepts_as_input(
            &registries,
            &display,
            &GeyserItemStack::new(5, 1)
        ));

        // Component present, but wrong item id (source doesn't match).
        let mut components = geyserite_protocol_java::data::DataComponents::new();
        components.set_custom_name("Named".to_string());
        let named_other_item = GeyserItemStack::with_data_components(6, 1, components.clone());
        assert!(!accepts_as_input(&registries, &display, &named_other_item));

        // Both the component and the source item id match.
        let named_stack = GeyserItemStack::with_data_components(5, 1, components);
        assert!(accepts_as_input(&registries, &display, &named_stack));
    }

    #[test]
    fn test_accepts_only_with_component_unknown_id_never_matches() {
        let registries = JavaRegistryProvider::default();
        let display = SlotDisplay::OnlyWithComponent {
            source: Box::new(SlotDisplay::Item(5)),
            component_id: 999_999,
        };
        let mut components = geyserite_protocol_java::data::DataComponents::new();
        components.set_custom_name("Named".to_string());
        let stack = GeyserItemStack::with_data_components(5, 1, components);
        assert!(!accepts_as_input(&registries, &display, &stack));
    }

    /// Dyed inputs match their target, and potion variants compare after potion contents are
    /// removed, matching Java's 8b0640a9c fix.
    #[test]
    fn test_accepts_dyed_and_with_any_potion() {
        let registries = JavaRegistryProvider::default();

        let dyed = SlotDisplay::Dyed {
            dye: Box::new(SlotDisplay::Item(1)),
            target: Box::new(SlotDisplay::Item(2)),
        };
        assert!(accepts_as_input(&registries, &dyed, &GeyserItemStack::new(2, 1)));

        let mut required = geyserite_protocol_java::data::DataComponents::new();
        required.set_custom_name("custom".to_string());
        required.set_potion_contents(geyserite_protocol_java::data::PotionContents::new(1));
        let with_any_potion = SlotDisplay::WithAnyPotion(Box::new(SlotDisplay::ItemStack(ItemStackTemplate {
                item_id: 3,
                count: 1,
                data_components: required,
            })));
        let mut actual = geyserite_protocol_java::data::DataComponents::new();
        actual.set_custom_name("custom".to_string());
        actual.set_potion_contents(geyserite_protocol_java::data::PotionContents::new(25));
        assert!(accepts_as_input(
            &registries,
            &with_any_potion,
            &GeyserItemStack::with_data_components(3, 1, actual)
        ));
    }

    // ==================== get_valid_recipe ====================

    /// Build an `inventory_getter` closure backed by a fixed slot->item map (missing slots
    /// report empty, matching `Inventory::get_item`'s out-of-bounds behavior).
    fn grid(items: Vec<(i32, GeyserItemStack)>) -> impl Fn(i32) -> GeyserItemStack {
        move |slot: i32| {
            items
                .iter()
                .find(|(s, _)| *s == slot)
                .map(|(_, item)| item.clone())
                .unwrap_or(GeyserItemStack::EMPTY)
        }
    }

    #[test]
    fn test_get_valid_recipe_no_recipes_returns_none() {
        let cache = RecipeCache::new();
        let registries = JavaRegistryProvider::default();
        let inv = grid(vec![(1, GeyserItemStack::new(1, 1))]);
        let result = get_valid_recipe(&cache, &registries, None, inv, 2, 0, 1, 0, 1);
        assert!(result.is_none());
    }

    #[test]
    fn test_get_valid_recipe_shaped_exact_match() {
        let cache = RecipeCache::new();
        let registries = JavaRegistryProvider::default();
        let recipe = GeyserShapedRecipe::new(
            0,
            0,
            2,
            1,
            vec![SlotDisplay::Item(1), SlotDisplay::Item(2)],
            SlotDisplay::Item(100),
        );
        cache.add_crafting_recipe(1, RecipeData::Shaped(recipe));

        // 2x2 grid (grid_dimensions=2), only row 0 populated: slot1=item1, slot2=item2.
        let inv = grid(vec![
            (1, GeyserItemStack::new(1, 1)),
            (2, GeyserItemStack::new(2, 1)),
        ]);
        let result = get_valid_recipe(&cache, &registries, None, inv, 2, 0, 1, 0, 2);
        assert!(matches!(result.as_deref(), Some(RecipeData::Shaped(_))));
    }

    #[test]
    fn test_get_valid_recipe_shaped_matches_via_mirroring() {
        let cache = RecipeCache::new();
        let registries = JavaRegistryProvider::default();
        // Asymmetric recipe: [Item(1), Item(2)] != its mirror [Item(2), Item(1)].
        let recipe = GeyserShapedRecipe::new(
            0,
            0,
            2,
            1,
            vec![SlotDisplay::Item(1), SlotDisplay::Item(2)],
            SlotDisplay::Item(100),
        );
        cache.add_crafting_recipe(1, RecipeData::Shaped(recipe));

        // Grid holds the *mirrored* placement: slot1=item2, slot2=item1.
        let inv = grid(vec![
            (1, GeyserItemStack::new(2, 1)),
            (2, GeyserItemStack::new(1, 1)),
        ]);
        let result = get_valid_recipe(&cache, &registries, None, inv, 2, 0, 1, 0, 2);
        assert!(result.is_some(), "mirrored placement should still match");
    }

    #[test]
    fn test_get_valid_recipe_shaped_rejects_wrong_shape() {
        let cache = RecipeCache::new();
        let registries = JavaRegistryProvider::default();
        let recipe = GeyserShapedRecipe::new(
            0,
            0,
            2,
            1,
            vec![SlotDisplay::Item(1), SlotDisplay::Item(2)],
            SlotDisplay::Item(100),
        );
        cache.add_crafting_recipe(1, RecipeData::Shaped(recipe));

        // Only one item placed - grid bounding box is 1x1, recipe needs 2x1.
        let inv = grid(vec![(1, GeyserItemStack::new(1, 1))]);
        let result = get_valid_recipe(&cache, &registries, None, inv, 2, 0, 1, 0, 1);
        assert!(result.is_none());
    }

    #[test]
    fn test_get_valid_recipe_shapeless_matches_any_position() {
        let cache = RecipeCache::new();
        let registries = JavaRegistryProvider::default();
        let recipe = GeyserShapelessRecipe::new(
            0,
            0,
            vec![SlotDisplay::Item(1), SlotDisplay::Item(2)],
            SlotDisplay::Item(100),
        );
        cache.add_crafting_recipe(1, RecipeData::Shapeless(recipe));

        // Swapped placement relative to ingredient declaration order - still valid, shapeless.
        let inv = grid(vec![
            (1, GeyserItemStack::new(2, 1)),
            (2, GeyserItemStack::new(1, 1)),
        ]);
        let result = get_valid_recipe(&cache, &registries, None, inv, 2, 0, 1, 0, 2);
        assert!(matches!(result.as_deref(), Some(RecipeData::Shapeless(_))));
    }

    #[test]
    fn test_get_valid_recipe_shapeless_rejects_wrong_item_count() {
        let cache = RecipeCache::new();
        let registries = JavaRegistryProvider::default();
        let recipe = GeyserShapelessRecipe::new(
            0,
            0,
            vec![SlotDisplay::Item(1), SlotDisplay::Item(2)],
            SlotDisplay::Item(100),
        );
        cache.add_crafting_recipe(1, RecipeData::Shapeless(recipe));

        // Only one non-empty slot, but the recipe requires 2 ingredients.
        let inv = grid(vec![(1, GeyserItemStack::new(1, 1))]);
        let result = get_valid_recipe(&cache, &registries, None, inv, 2, 0, 1, 0, 2);
        assert!(result.is_none());
    }

    #[test]
    fn test_get_valid_recipe_filters_by_output() {
        let cache = RecipeCache::new();
        let registries = JavaRegistryProvider::default();
        let recipe = GeyserShapedRecipe::new(
            0,
            0,
            2,
            1,
            vec![SlotDisplay::Item(1), SlotDisplay::Item(2)],
            SlotDisplay::Item(100),
        );
        cache.add_crafting_recipe(1, RecipeData::Shaped(recipe));

        let inv = grid(vec![
            (1, GeyserItemStack::new(1, 1)),
            (2, GeyserItemStack::new(2, 1)),
        ]);

        // Output matches the recipe's declared result (item 100).
        let matching_output = GeyserItemStack::new(100, 1);
        assert!(
            get_valid_recipe(&cache, &registries, Some(&matching_output), &inv, 2, 0, 1, 0, 2).is_some()
        );

        // Output does not match - should not report this recipe as already known.
        let other_output = GeyserItemStack::new(200, 1);
        assert!(
            get_valid_recipe(&cache, &registries, Some(&other_output), &inv, 2, 0, 1, 0, 2).is_none()
        );
    }

    #[test]
    fn test_get_valid_recipe_ignores_smithing_recipes_in_crafting_cache() {
        // Defensive: even if a `Smithing` variant somehow ended up in the crafting-recipe
        // cache (it never should - see the doc comment on `get_valid_recipe`), matching must
        // skip it rather than panic.
        let cache = RecipeCache::new();
        let registries = JavaRegistryProvider::default();
        let recipe = GeyserSmithingRecipe::new(
            0,
            0,
            SlotDisplay::Item(1),
            SlotDisplay::Item(2),
            SlotDisplay::Item(3),
            SlotDisplay::Item(100),
        );
        cache.add_crafting_recipe(1, RecipeData::Smithing(recipe));

        let inv = grid(vec![(1, GeyserItemStack::new(1, 1))]);
        let result = get_valid_recipe(&cache, &registries, None, inv, 2, 0, 1, 0, 1);
        assert!(result.is_none());
    }
}
