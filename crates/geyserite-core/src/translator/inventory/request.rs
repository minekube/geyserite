//! What the Bedrock client asks for when the player moves items, planned as Java clicks.
//!
//! Nothing here talks to the player or the server: a request is turned into a [`RequestPlan`]
//! or rejected. `session/inventory.rs` carries the plan out.
//!
//! Ported from: org/geysermc/geyser/translator/inventory/InventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/InventoryTranslator.java

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use bedrock_protocol_rs::packet::{ItemStackRequestAction, ItemStackRequestSlotData};

use super::base::{Placement, SlotTranslator};
use super::bundle::{handle_bundle, is_bundle_slot};
use crate::inventory::click::{Click, ClickInventory, ClickLimitReached, ClickPlan};
use crate::inventory::recipe::{RecipeData, SlotDisplay};
use crate::inventory::{ContainerSlotType, GeyserItemStack, SlotType};

/// What planning has to look up elsewhere
pub trait RequestInfo {
    /// The Java identifier of the item
    fn identifier(&self, item: &GeyserItemStack) -> Option<String>;
    fn max_stack_size(&self, item: &GeyserItemStack) -> i32;
    fn crafting_recipe(&self, net_id: i32) -> Option<RecipeData>;
    /// The number that the server gave the recipe, `None` for one that was made up here
    fn java_recipe_id(&self, net_id: i32) -> Option<i32>;
    fn display_item(&self, display: &SlotDisplay) -> GeyserItemStack;
    /// An item of the creative inventory, by its place in the list the client was sent
    fn creative_item(&self, index: usize) -> Option<GeyserItemStack>;
    fn can_stack(&self, item1: &GeyserItemStack, item2: &GeyserItemStack) -> bool;
    /// Ported from: `GeyserSession.takeInventoryClick`
    fn take_inventory_click(&self) -> bool;
}

/// The open window as it was when the request arrived.
///
/// Slots can be written to for the few cases where Java changes the inventory before it plans
/// its clicks.
pub struct WindowView<'a> {
    pub(super) info: &'a dyn RequestInfo,
    translator: &'a dyn SlotTranslator,
    items: RefCell<Vec<GeyserItemStack>>,
    written: RefCell<BTreeSet<i32>>,
    cursor: RefCell<GeyserItemStack>,
    cursor_written: Cell<bool>,
}

impl<'a> WindowView<'a> {
    pub fn new(
        info: &'a dyn RequestInfo,
        translator: &'a dyn SlotTranslator,
        items: Vec<GeyserItemStack>,
        cursor: GeyserItemStack,
    ) -> Self {
        Self {
            info,
            translator,
            items: RefCell::new(items),
            written: RefCell::default(),
            cursor: RefCell::new(cursor),
            cursor_written: Cell::new(false),
        }
    }

    pub fn set_item(&self, slot: i32, item: GeyserItemStack) {
        if let Some(stored) = self.items.borrow_mut().get_mut(slot as usize) {
            *stored = item;
            self.written.borrow_mut().insert(slot);
        }
    }

    pub fn set_cursor(&self, item: GeyserItemStack) {
        *self.cursor.borrow_mut() = item;
        self.cursor_written.set(true);
    }

    pub(super) fn sub(&self, slot: i32, amount: i32) {
        let mut item = self.item(slot);
        item.sub(amount);
        self.set_item(slot, if item.is_empty() { GeyserItemStack::EMPTY } else { item });
    }

    /// The slots [`Self::set_item`] changed
    pub fn written(&self) -> BTreeMap<i32, GeyserItemStack> {
        self.written.borrow().iter().map(|slot| (*slot, self.item(*slot))).collect()
    }

    pub fn written_cursor(&self) -> Option<GeyserItemStack> {
        self.cursor_written.get().then(|| self.cursor())
    }

    pub fn java_slot(&self, slot: &ItemStackRequestSlotData) -> i32 {
        self.translator.bedrock_slot_to_java(container_of(slot), i32::from(slot.slot))
    }

    /// [`Self::java_slot`], unless the client names one before the first of the container. Java fails there.
    pub(super) fn existing_java_slot(&self, slot: &ItemStackRequestSlotData) -> Result<i32, Rejected> {
        let slot = self.java_slot(slot);
        ensure(slot >= 0)?;
        Ok(slot)
    }

    /// Whether the client and we agree on what the slot contains
    pub fn check_net_id(&self, slot: &ItemStackRequestSlotData) -> bool {
        if is_bundle_slot(slot) {
            // Will be investigated by the bundle checks
            return true;
        }
        if !is_cursor(slot) && self.existing_java_slot(slot).is_err() {
            return false;
        }
        let net_id = slot.stack_network_id;
        // Sometimes the client thinks the net id of an item in the crafting grid is 1, even
        // though it was never told so
        if net_id < 0 || net_id == 1 {
            return true;
        }
        let item = if is_cursor(slot) { self.cursor() } else { self.item(self.java_slot(slot)) };
        item.net_id() == net_id
    }

    fn rejects_item_place(
        &self,
        source: &ItemStackRequestSlotData,
        destination: &ItemStackRequestSlotData,
    ) -> bool {
        let java_slot = |slot| (!is_cursor(slot)).then(|| self.java_slot(slot));
        let source_slot = java_slot(source);
        let item = source_slot.map_or_else(|| self.cursor(), |slot| self.item(slot));
        let identifier = self.info.identifier(&item);
        self.translator.rejects_item_place(&Placement {
            source: container_of(source),
            source_slot,
            destination: container_of(destination),
            destination_slot: java_slot(destination),
            item: identifier.as_deref().filter(|_| !item.is_empty()),
        })
    }
}

impl ClickInventory for WindowView<'_> {
    fn item(&self, slot: i32) -> GeyserItemStack {
        self.items.borrow().get(slot as usize).cloned().unwrap_or(GeyserItemStack::EMPTY)
    }
    fn cursor(&self) -> GeyserItemStack {
        self.cursor.borrow().clone()
    }
    fn total_size(&self) -> i32 {
        self.items.borrow().len() as i32
    }
    fn container_size(&self) -> i32 {
        self.translator.size()
    }
    fn slot_type(&self, slot: i32) -> SlotType {
        self.translator.slot_type(slot)
    }
    fn grid_size(&self) -> i32 {
        self.translator.grid_size()
    }
    fn offset_for_hotbar(&self, slot: i32) -> i32 {
        self.translator.hotbar_offset() + slot
    }
    fn max_stack_size(&self, item: &GeyserItemStack) -> i32 {
        self.info.max_stack_size(item)
    }
    fn can_stack(&self, item1: &GeyserItemStack, item2: &GeyserItemStack) -> bool {
        self.info.can_stack(item1, item2)
    }
    fn take_click(&self) -> bool {
        self.info.take_inventory_click()
    }
}

/// Why a request isn't carried out. Either way the client is told, and gets all items again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejected {
    /// The request doesn't fit to what we know of the inventory
    Invalid,
    /// Java doesn't allow what Bedrock does here
    Expected,
}

impl From<ClickLimitReached> for Rejected {
    fn from(_: ClickLimitReached) -> Self {
        Self::Invalid
    }
}

pub struct RequestPlan<'a> {
    pub plan: ClickPlan<'a>,
    /// Slots to report in addition to those that are clicked
    pub affected: BTreeSet<i32>,
    /// Ask Java to send all items again after the last click
    pub refresh: bool,
}

pub type PlanResult<'a> = Result<RequestPlan<'a>, Rejected>;

impl<'a> RequestPlan<'a> {
    pub fn new(window: &'a WindowView<'a>) -> Self {
        Self { plan: ClickPlan::new(window), affected: BTreeSet::new(), refresh: false }
    }

    pub fn affected_slots(&self) -> BTreeSet<i32> {
        self.plan.affected_slots().union(&self.affected).copied().collect()
    }
}

pub fn container_of(slot: &ItemStackRequestSlotData) -> ContainerSlotType {
    slot.container_name.as_ref().map_or(slot.container, |name| name.container)
}

pub fn is_cursor(slot: &ItemStackRequestSlotData) -> bool {
    container_of(slot) == ContainerSlotType::Cursor
}

fn is_bundle(item: &GeyserItemStack) -> bool {
    item.bundle_data().is_some()
}

pub(super) fn ensure(valid: bool) -> Result<(), Rejected> {
    valid.then_some(()).ok_or(Rejected::Invalid)
}

fn repeat(
    plan: &mut ClickPlan,
    click: Click,
    slot: i32,
    times: i32,
) -> Result<(), ClickLimitReached> {
    (0..times).try_for_each(|_| plan.add(click, slot))
}

/// Moves, swaps, drops, and whatever else has no meaning of its own
///
/// Ported from: `InventoryTranslator.translateRequest`
pub fn plan_request<'a>(
    window: &'a WindowView<'a>,
    actions: &[ItemStackRequestAction],
) -> PlanResult<'a> {
    let mut request = RequestPlan::new(window);
    let mut output = PendingOutput { amount: 0, temp_slot: None };

    for action in actions {
        match action {
            ItemStackRequestAction::Take { count, source, destination }
            | ItemStackRequestAction::Place { count, source, destination } => {
                ensure(window.check_net_id(source) && window.check_net_id(destination))?;
                if let Some(bundle) = handle_bundle(window, actions) {
                    // Requests with bundles have no other actions
                    return bundle;
                }
                if window.rejects_item_place(source, destination) {
                    return Err(Rejected::Expected);
                }
                let count = i32::from(*count);
                if !output.transfer(&mut request.plan, window, count, source, destination)? {
                    transfer(&mut request.plan, window, count, source, destination)?;
                }
            }
            ItemStackRequestAction::Swap { source, destination } => {
                ensure(window.check_net_id(source) && window.check_net_id(destination))?;
                if window.rejects_item_place(source, destination) {
                    return Err(Rejected::Expected);
                }
                swap(&mut request.plan, window, source, destination)?;
            }
            ItemStackRequestAction::Drop { count, source, .. } => {
                ensure(window.check_net_id(source))?;
                drop_items(&mut request.plan, window, i32::from(*count), source)?;
            }
            ItemStackRequestAction::Consume { count, source }
                if window.translator.consumes_inputs() =>
            {
                request.affected.insert(consume_input(window, i32::from(*count), source)?);
            }
            // Tends to be sent for inventories that don't have to do anything about it
            ItemStackRequestAction::Consume { .. }
            | ItemStackRequestAction::CraftRecipe { .. }
            | ItemStackRequestAction::CraftRecipeAuto { .. }
            | ItemStackRequestAction::CraftNonImplementedDeprecated
            | ItemStackRequestAction::CraftResultsDeprecated { .. }
            | ItemStackRequestAction::CraftRecipeOptional { .. }
            | ItemStackRequestAction::CraftLoom { .. }
            | ItemStackRequestAction::CraftRepairAndDisenchant { .. }
            | ItemStackRequestAction::MineBlock { .. } => {}
            _ => return Err(Rejected::Invalid),
        }
    }

    ensure(output.amount == 0)?;
    Ok(request)
}

/// The result of a recipe can only be taken as a whole. If Bedrock splits it, it stays on the
/// cursor until all of it is placed.
struct PendingOutput {
    amount: i32,
    /// Where the actual cursor waits
    temp_slot: Option<i32>,
}

impl PendingOutput {
    /// Returns whether the action was part of splitting an output
    fn transfer(
        &mut self,
        plan: &mut ClickPlan,
        window: &WindowView,
        count: i32,
        source: &ItemStackRequestSlotData,
        destination: &ItemStackRequestSlotData,
    ) -> Result<bool, Rejected> {
        let source_slot = window.java_slot(source);
        let from_output = !is_cursor(source) && window.slot_type(source_slot) == SlotType::Output;

        if self.amount == 0 && from_output && count < plan.item(source_slot).amount() {
            // The cursor should always get everything
            ensure(!is_cursor(destination))?;
            if !plan.cursor().is_empty() {
                let cursor = plan.cursor().clone();
                let temp_slot = find_temp_slot(plan, &cursor, true, &[]).ok_or(Rejected::Invalid)?;
                plan.add(Click::Left, temp_slot)?;
                self.temp_slot = Some(temp_slot);
            }
            self.amount = plan.item(source_slot).amount();
            plan.add(Click::Left, source_slot)?;
        }
        if self.amount == 0 {
            return Ok(false);
        }

        let slot = window.java_slot(destination);
        ensure(
            from_output
                && count <= self.amount
                && Some(slot) != self.temp_slot
                && !is_cursor(destination),
        )?;
        ensure(plan.is_empty(slot) || plan.can_stack(slot, plan.cursor()))?;

        if count == self.amount {
            plan.add(Click::Left, slot)?;
        } else {
            repeat(plan, Click::Right, slot, count)?;
        }
        self.amount -= count;
        ensure(self.amount == plan.cursor().amount())?;

        if self.amount == 0 {
            if let Some(temp_slot) = self.temp_slot.take() {
                plan.add(Click::Left, temp_slot)?;
            }
        }
        Ok(true)
    }
}

fn transfer(
    plan: &mut ClickPlan,
    window: &WindowView,
    count: i32,
    source: &ItemStackRequestSlotData,
    destination: &ItemStackRequestSlotData,
) -> Result<(), Rejected> {
    let cursor = window.cursor();
    let source_slot = window.java_slot(source);
    let dest_slot = window.java_slot(destination);

    match (is_cursor(source), is_cursor(destination)) {
        (true, true) => return Err(Rejected::Invalid),
        (true, false) => {
            if count == cursor.amount() {
                plan.add(Click::Left, dest_slot)?;
            } else {
                repeat(plan, Click::Right, dest_slot, count)?;
            }
        }
        (false, true) if cursor.is_empty() => {
            let amount = plan.item(source_slot).amount();
            if count == amount {
                plan.add(Click::Left, source_slot)?;
            } else if count == amount - amount / 2 {
                // The larger half, which is a simple right click
                plan.add(Click::Right, source_slot)?;
            } else {
                plan.add(Click::Left, source_slot)?;
                // Release the extra items back into the slot
                repeat(plan, Click::Right, source_slot, amount - count)?;
            }
        }
        (false, true) => {
            let item = plan.item(source_slot);
            ensure(window.can_stack(&cursor, &item))?;
            if count == item.amount() {
                if window.slot_type(source_slot) == SlotType::Normal {
                    // Release the cursor onto the slot, to pick up both at once
                    plan.add(Click::Left, source_slot)?;
                }
                plan.add(Click::Left, source_slot)?;
            } else {
                let temp_slot = find_temp_slot(plan, &cursor, false, &[source_slot])
                    .ok_or(Rejected::Invalid)?;
                plan.add(Click::Left, temp_slot)?;
                plan.add(Click::Left, source_slot)?;
                repeat(plan, Click::Right, temp_slot, count)?;
                plan.add(Click::Left, source_slot)?;
                plan.add(Click::Left, temp_slot)?;
            }
        }
        (false, false) => {
            let mut temp_slot = None;
            if !plan.cursor().is_empty() {
                let empty_only = window.slot_type(source_slot) != SlotType::Normal;
                let slot = find_temp_slot(plan, &cursor, empty_only, &[source_slot, dest_slot])
                    .ok_or(Rejected::Invalid)?;
                plan.add(Click::Left, slot)?;
                temp_slot = Some(slot);
            }
            transfer_slot(plan, source_slot, dest_slot, count)?;
            if let Some(slot) = temp_slot {
                plan.add(Click::Left, slot)?;
            }
        }
    }
    Ok(())
}

/// Moves items from one slot to another, with as few clicks as possible
fn transfer_slot(
    plan: &mut ClickPlan,
    source_slot: i32,
    dest_slot: i32,
    count: i32,
) -> Result<(), ClickLimitReached> {
    let amount = plan.item(source_slot).amount();
    if count == amount {
        plan.add(Click::Left, source_slot)?;
        return plan.add(Click::Left, dest_slot);
    }

    let empty_cursor = plan.cursor().is_empty();
    let half = amount - amount / 2;
    let holding = if empty_cursor && count <= half {
        plan.add(Click::Right, source_slot)?;
        half
    } else {
        plan.add(Click::Left, source_slot)?;
        amount
    };
    // Is it faster to release the extra items, or those that are moved?
    if empty_cursor && count > holding / 2 {
        repeat(plan, Click::Right, source_slot, holding - count)?;
        plan.add(Click::Left, dest_slot)
    } else {
        repeat(plan, Click::Right, dest_slot, count)?;
        plan.add(Click::Left, source_slot)
    }
}

fn swap(
    plan: &mut ClickPlan,
    window: &WindowView,
    source: &ItemStackRequestSlotData,
    destination: &ItemStackRequestSlotData,
) -> Result<(), Rejected> {
    let cursor = window.cursor();
    let source_slot = window.java_slot(source);
    let dest_slot = window.java_slot(destination);

    let dest_container = container_of(destination);
    if !is_cursor(source)
        && matches!(dest_container, ContainerSlotType::Hotbar | ContainerSlotType::HotbarAndInventory)
    {
        // Tell the server we're pressing one of the hotbar keys to save clicks
        if let Some(click) = Click::for_hotbar_swap(i32::from(destination.slot)) {
            plan.add(click, source_slot)?;
            return Ok(());
        }
    }

    // A left click with a bundle would put the item into it. The right click swaps, as a bundle
    // has a stack size of 1.
    let swap_click = |a: &GeyserItemStack, b: &GeyserItemStack| {
        if is_bundle(a) || is_bundle(b) { Click::Right } else { Click::Left }
    };
    match (is_cursor(source), is_cursor(destination)) {
        (true, true) => Err(Rejected::Invalid),
        (true, false) | (false, true) => {
            let slot = if is_cursor(source) { dest_slot } else { source_slot };
            let item = plan.item(slot);
            // Clicking would merge the stacks
            ensure(!window.can_stack(&cursor, &item))?;
            plan.add(swap_click(&item, &cursor), slot)?;
            Ok(())
        }
        (false, false) => {
            ensure(cursor.is_empty() && source_slot != dest_slot)?;
            ensure(!window.can_stack(&plan.item(source_slot), &plan.item(dest_slot)))?;
            plan.add(Click::Left, source_slot)?;
            let click = swap_click(plan.cursor(), &plan.item(dest_slot));
            plan.add(click, dest_slot)?;
            plan.add(Click::Left, source_slot)?;
            Ok(())
        }
    }
}

fn drop_items(
    plan: &mut ClickPlan,
    window: &WindowView,
    count: i32,
    source: &ItemStackRequestSlotData,
) -> Result<(), Rejected> {
    if is_cursor(source) {
        let amount = plan.cursor().amount();
        ensure((1..=amount).contains(&count))?;
        if count == amount {
            plan.add(Click::LeftOutside, Click::OUTSIDE_SLOT)?;
        } else {
            repeat(plan, Click::RightOutside, Click::OUTSIDE_SLOT, count)?;
        }
        return Ok(());
    }
    let slot = window.java_slot(source);
    let amount = plan.item(slot).amount();
    ensure((1..=amount).contains(&count))?;
    if count == amount && amount > 1 {
        plan.add(Click::DropAll, slot)?;
    } else {
        repeat(plan, Click::DropOne, slot, count)?;
    }
    Ok(())
}

fn consume_input(
    window: &WindowView,
    count: i32,
    source: &ItemStackRequestSlotData,
) -> Result<i32, Rejected> {
    let slot = window.existing_java_slot(source)?;
    let other_is_empty = |other| window.item(other).is_empty();
    if slot == 0 && other_is_empty(1) || slot == 1 && other_is_empty(0) {
        // Bedrock can rename an item here, and needs just one slot for that. Java can't.
        return Err(Rejected::Expected);
    }
    if slot == 1 {
        // Only after both slots were checked
        window.sub(1, count);
        window.sub(0, count);
    }
    Ok(slot)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CraftState {
    Start,
    RecipeId,
    Deprecated,
    Ingredients,
    Transfer,
}

/// Returns the amount one craft results in, and how often it is crafted
fn craft_results(action: &ItemStackRequestAction) -> Result<(i32, i32), Rejected> {
    let ItemStackRequestAction::CraftResultsDeprecated { result_items, times_crafted } = action
    else {
        return Err(Rejected::Invalid);
    };
    let [result] = result_items.as_slice() else {
        return Err(Rejected::Invalid);
    };
    ensure(result.item.count > 0 && *times_crafted > 0)?;
    Ok((i32::from(result.item.count), i32::from(*times_crafted)))
}

/// The player takes the result of what lies in the crafting grid
///
/// Ported from: `InventoryTranslator.translateCraftingRequest`
pub fn plan_crafting<'a>(
    window: &'a WindowView<'a>,
    actions: &[ItemStackRequestAction],
) -> PlanResult<'a> {
    let mut request = RequestPlan::new(window);
    let mut state = CraftState::Start;
    let mut result_size = 0;
    // What is on the cursor after the result couldn't be placed as a whole
    let mut leftover = 0;
    let mut done = false;

    for action in actions {
        ensure(!done)?;
        match action {
            ItemStackRequestAction::CraftRecipe { .. } => {
                ensure(state == CraftState::Start)?;
                state = CraftState::RecipeId;
            }
            ItemStackRequestAction::CraftResultsDeprecated { .. } => {
                ensure(state == CraftState::RecipeId)?;
                state = CraftState::Deprecated;
                result_size = craft_results(action)?.0;
            }
            ItemStackRequestAction::Consume { source, .. } => {
                ensure(matches!(state, CraftState::Deprecated | CraftState::Ingredients))?;
                state = CraftState::Ingredients;
                request.affected.insert(window.existing_java_slot(source)?);
            }
            ItemStackRequestAction::Take { count, source, destination }
            | ItemStackRequestAction::Place { count, source, destination } => {
                ensure(matches!(state, CraftState::Ingredients | CraftState::Transfer))?;
                state = CraftState::Transfer;
                ensure(container_of(source) == ContainerSlotType::CreatedOutput && *count > 0)?;

                let count = i32::from(*count);
                let source_slot = window.java_slot(source);
                let plan = &mut request.plan;
                if is_cursor(destination) {
                    plan.add(Click::Left, source_slot)?;
                    done = true;
                    continue;
                }

                let dest_slot = window.existing_java_slot(destination)?;
                if leftover != 0 {
                    ensure(count <= leftover)?;
                    if count == leftover {
                        plan.add(Click::Left, dest_slot)?;
                    } else {
                        repeat(plan, Click::Right, dest_slot, count)?;
                    }
                    leftover -= count;
                    continue;
                }

                let mut temp_slot = None;
                if !plan.cursor().is_empty() {
                    let slot =
                        find_temp_slot(plan, &window.cursor(), true, &[source_slot, dest_slot])
                            .ok_or(Rejected::Invalid)?;
                    plan.add(Click::Left, slot)?;
                    temp_slot = Some(slot);
                }
                for _ in 0..count / result_size {
                    plan.add(Click::Left, source_slot)?;
                    plan.add(Click::Left, dest_slot)?;
                }
                if let Some(slot) = temp_slot {
                    plan.add(Click::Left, slot)?;
                }
                let remainder = count % result_size;
                if remainder > 0 {
                    plan.add(Click::Left, 0)?;
                    repeat(plan, Click::Right, dest_slot, remainder)?;
                    leftover = result_size - remainder;
                }
            }
            _ => return Err(Rejected::Invalid),
        }
    }
    Ok(request)
}

/// How a recipe of the recipe book is crafted
pub struct AutoCraftingPlan<'a> {
    /// Fills the crafting grid as Bedrock predicted it. If the server knows the recipe, it does that itself, and
    /// these clicks only change our copy of the inventory.
    pub fill: RequestPlan<'a>,
    /// The number of the recipe on the server
    pub java_recipe: Option<i32>,
    pub times_crafted: i32,
    pub result: GeyserItemStack,
}

/// The recipe book: Bedrock names the ingredients, which have to be put into the grid first
///
/// Ported from: `InventoryTranslator.translateAutoCraftingRequest`
pub fn plan_auto_crafting<'a>(
    window: &'a WindowView<'a>,
    actions: &[ItemStackRequestAction],
) -> Result<AutoCraftingPlan<'a>, Rejected> {
    let grid_size = window.grid_size();
    ensure(grid_size != -1)?;
    let grid_width = if grid_size == 4 { 2 } else { 3 };

    let mut request = RequestPlan::new(window);
    let mut state = CraftState::Start;
    let mut ingredients: Vec<SlotDisplay> = Vec::new();
    let mut recipe_width = grid_width;
    let mut output = None;
    let mut java_recipe = None;
    let mut times_crafted = 0;
    // How much of the current ingredient is missing
    let mut remaining = 0;
    let mut next_ingredient = 0;
    let mut consumed: BTreeMap<i32, i32> = BTreeMap::new();
    // Grid slot -> the slots its ingredient comes from, with the amounts
    let mut sources: BTreeMap<i32, BTreeMap<i32, i32>> = BTreeMap::new();
    let mut priority_slot = None;

    for action in actions {
        match action {
            ItemStackRequestAction::CraftRecipeAuto { recipe_network_id, .. } => {
                ensure(state == CraftState::Start)?;
                state = CraftState::RecipeId;
                let recipe = window
                    .info
                    .crafting_recipe(*recipe_network_id as i32)
                    .ok_or(Rejected::Invalid)?;
                ensure(request.plan.cursor().is_empty())?;
                ensure((1..=grid_size).all(|slot| window.item(slot).is_empty()))?;
                output = Some(recipe.result().clone());
                java_recipe = window.info.java_recipe_id(*recipe_network_id as i32);
                match recipe {
                    RecipeData::Shaped(recipe) => {
                        ensure(recipe.width <= grid_width && recipe.height <= grid_width)?;
                        recipe_width = recipe.width.max(1);
                        ingredients = recipe.ingredients;
                    }
                    RecipeData::Shapeless(recipe) => {
                        ensure(recipe.ingredients.len() as i32 <= grid_size)?;
                        ingredients = recipe.ingredients;
                    }
                }
            }
            ItemStackRequestAction::CraftResultsDeprecated { .. } => {
                ensure(state == CraftState::RecipeId)?;
                state = CraftState::Deprecated;
                times_crafted = craft_results(action)?.1;
            }
            ItemStackRequestAction::Consume { count, source } => {
                ensure(matches!(state, CraftState::Deprecated | CraftState::Ingredients))?;
                state = CraftState::Ingredients;
                if remaining == 0 {
                    while let Some(ingredient) = ingredients.get(next_ingredient as usize) {
                        next_ingredient += 1;
                        if !matches!(ingredient, SlotDisplay::Empty) {
                            remaining = times_crafted;
                            break;
                        }
                    }
                }
                let count = i32::from(*count);
                remaining -= count;
                ensure(count > 0 && remaining >= 0)?;

                let slot = window.existing_java_slot(source)?;
                *consumed.entry(slot).or_default() += count;
                let index = next_ingredient - 1;
                let grid_slot = 1 + index + index / recipe_width * (grid_width - recipe_width);
                *sources.entry(grid_slot).or_default().entry(slot).or_default() += count;
            }
            ItemStackRequestAction::Take { count, source, destination }
            | ItemStackRequestAction::Place { count, source, destination } => {
                ensure(matches!(state, CraftState::Ingredients | CraftState::Transfer))?;
                state = CraftState::Transfer;
                ensure(container_of(source) == ContainerSlotType::CreatedOutput && *count > 0)?;

                if is_cursor(destination) {
                    break;
                }
                // If the result goes into a slot that this empties, its ingredients are taken first
                let slot = window.existing_java_slot(destination)?;
                if consumed.get(&slot).copied().unwrap_or(0) == window.item(slot).amount() {
                    priority_slot = Some(slot);
                    break;
                }
            }
            _ => return Err(Rejected::Invalid),
        }
    }

    let output = output.ok_or(Rejected::Invalid)?;
    ensure(times_crafted > 0)?;
    for (grid_slot, sources) in sources {
        // An ingredient can come from more than one stack
        let first = priority_slot.and_then(|slot| sources.get_key_value(&slot));
        let others = sources.iter().filter(|(slot, _)| Some(**slot) != priority_slot);
        for (slot, count) in first.into_iter().chain(others) {
            transfer_slot(&mut request.plan, *slot, grid_slot, *count)?;
        }
    }
    let result = window.info.display_item(&output);
    Ok(AutoCraftingPlan { fill: request, java_recipe, times_crafted, result })
}

/// Finds a slot that is preferably empty, or does not stack with the given item or any of the
/// blacklisted slots. Only looks in the main inventory and hotbar.
///
/// Slots are searched in the reverse order that the Bedrock client uses for quick moving.
fn find_temp_slot(
    plan: &ClickPlan,
    item: &GeyserItemStack,
    empty_only: bool,
    blacklist: &[i32],
) -> Option<i32> {
    let hotbar = plan.inventory().offset_for_hotbar(0);
    let slots = (hotbar - 27..hotbar)
        .rev()
        .chain((hotbar..hotbar + 9).rev())
        .filter(|slot| !blacklist.contains(slot));
    let empty = slots.clone().find(|slot| plan.is_empty(*slot));
    if empty.is_some() || empty_only {
        return empty;
    }
    slots.into_iter().find(|slot| {
        !plan.can_stack(*slot, item)
            && blacklist.iter().all(|other| !plan.can_stack(*slot, &plan.item(*other)))
    })
}
