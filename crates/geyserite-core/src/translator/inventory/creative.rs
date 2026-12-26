//! Requests of players in creative mode, which own their inventory: instead of clicks, the
//! server is told what the slots contain afterwards.
//!
//! Ported from: org/geysermc/geyser/translator/inventory/PlayerInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/PlayerInventoryTranslator.java

use std::collections::BTreeSet;

use bedrock_protocol_rs::packet::{ItemStackRequestAction, ItemStackRequestSlotData};

use super::bundle::handle_bundle;
use super::request::{container_of, ensure, is_cursor, Rejected, RequestPlan, WindowView};
use crate::inventory::click::ClickInventory;
use crate::inventory::{can_stack, ContainerSlotType, GeyserItemStack};

/// The slot of an item that is still in the creative inventory
const CREATED_ITEM_SLOT: u8 = 50;

#[derive(Default)]
pub struct CreativePlan {
    /// The slots Java has to hear about
    pub affected: BTreeSet<i32>,
    pub dropped: Vec<GeyserItemStack>,
    /// The client has to receive all items again, as only that tells it the id of a new bundle
    pub new_bundle: bool,
}

pub enum CreativeRequest<'a> {
    Direct(CreativePlan),
    Bundle(Box<RequestPlan<'a>>),
}

/// The place of an item: a slot, or the cursor
type Place = Option<i32>;

fn place(window: &WindowView, slot: &ItemStackRequestSlotData) -> Place {
    (!is_cursor(slot)).then(|| window.java_slot(slot))
}

fn get(window: &WindowView, place: Place) -> GeyserItemStack {
    place.map_or_else(|| window.cursor(), |slot| window.item(slot))
}

fn set(window: &WindowView, place: Place, item: GeyserItemStack) {
    let item = if item.is_empty() { GeyserItemStack::EMPTY } else { item };
    match place {
        Some(slot) => window.set_item(slot, item),
        None => window.set_cursor(item),
    }
}

fn take(window: &WindowView, place: Place, amount: i32) {
    let mut item = get(window, place);
    item.sub(amount);
    set(window, place, item);
}

fn is_crafting_grid(slot: &ItemStackRequestSlotData) -> bool {
    container_of(slot) == ContainerSlotType::CraftingInput
}

/// Ported from: `PlayerInventoryTranslator.translateRequest`
pub fn plan_creative_request<'a>(
    window: &'a WindowView<'a>,
    actions: &[ItemStackRequestAction],
) -> Result<CreativeRequest<'a>, Rejected> {
    let mut plan = CreativePlan::default();
    // The 2x2 grid can't be used in creative mode
    let ensure_usable = |slots: &[&ItemStackRequestSlotData]| {
        ensure(slots.iter().all(|slot| window.check_net_id(slot)))?;
        if slots.iter().any(|slot| is_crafting_grid(slot)) {
            return Err(Rejected::Expected);
        }
        Ok(())
    };

    for action in actions {
        match action {
            ItemStackRequestAction::Take { count, source, destination }
            | ItemStackRequestAction::Place { count, source, destination } => {
                ensure_usable(&[source, destination])?;
                if let Some(bundle) = handle_bundle(window, actions) {
                    return bundle.map(|plan| CreativeRequest::Bundle(Box::new(plan)));
                }
                let (from, to) = (place(window, source), place(window, destination));
                let count = i32::from(*count);
                if from != to {
                    let item = get(window, from);
                    let mut target = get(window, to);
                    if target.is_empty() {
                        target = item.copy_with_amount(count);
                    } else {
                        ensure(can_stack(&item, &target))?;
                        target.add(count);
                    }
                    set(window, to, target);
                    take(window, from, count);
                }
                plan.affected.extend(from.into_iter().chain(to));
            }
            ItemStackRequestAction::Swap { source, destination } => {
                ensure_usable(&[source, destination])?;
                let (from, to) = (place(window, source), place(window, destination));
                let (item, target) = (get(window, from), get(window, to));
                set(window, to, item);
                set(window, from, target);
                plan.affected.extend(from.into_iter().chain(to));
            }
            ItemStackRequestAction::Drop { count, source, .. } => {
                ensure_usable(&[source])?;
                let from = place(window, source);
                let item = get(window, from);
                ensure(!item.is_empty())?;
                plan.dropped.push(item.copy_with_amount(i32::from(*count)));
                take(window, from, i32::from(*count));
                plan.affected.extend(from);
            }
            ItemStackRequestAction::Destroy { count, source } => {
                ensure_usable(&[source])?;
                let from = place(window, source);
                take(window, from, i32::from(*count));
                plan.affected.extend(from);
            }
            _ => return Err(Rejected::Invalid),
        }
    }
    Ok(CreativeRequest::Direct(plan))
}

/// An item is taken out of the creative inventory
///
/// Ported from: `PlayerInventoryTranslator.translateCreativeRequest`
pub fn plan_creative_item(
    window: &WindowView,
    actions: &[ItemStackRequestAction],
) -> Result<CreativePlan, Rejected> {
    #[derive(PartialEq)]
    enum State {
        Start,
        Item,
        Results,
        Transfer,
    }

    let mut plan = CreativePlan::default();
    let mut state = State::Start;
    let mut item = GeyserItemStack::EMPTY;

    for action in actions {
        match action {
            ItemStackRequestAction::CraftCreative { creative_item_network_id, .. } => {
                ensure(state == State::Start)?;
                state = State::Item;
                item = (*creative_item_network_id as usize)
                    .checked_sub(1)
                    .and_then(|index| window.info.creative_item(index))
                    .ok_or(Rejected::Invalid)?;
            }
            ItemStackRequestAction::CraftResultsDeprecated { .. } => {
                ensure(state == State::Item)?;
                state = State::Results;
            }
            ItemStackRequestAction::Destroy { source, .. } => {
                ensure(state == State::Results)?;
                // Assume all creative destroy requests will empty the slot
                let slot = window.java_slot(source);
                window.set_item(slot, GeyserItemStack::EMPTY);
                plan.affected.insert(slot);
            }
            ItemStackRequestAction::Take { count, source, destination }
            | ItemStackRequestAction::Place { count, source, destination } => {
                ensure(matches!(state, State::Results | State::Transfer))?;
                state = State::Transfer;
                ensure(container_of(source) == ContainerSlotType::CreatedOutput)?;
                let to = place(window, destination);
                let mut target = get(window, to);
                if target.is_empty() {
                    target = item.copy_with_amount(i32::from(*count));
                    plan.new_bundle = target.bundle_data().is_some();
                } else {
                    target.add(i32::from(*count));
                }
                set(window, to, target);
                plan.affected.extend(to);
            }
            ItemStackRequestAction::Drop { count, source, .. } => {
                // Can be replicated on mobile by clicking from the creative menu to outside it
                ensure(
                    state == State::Results
                        && container_of(source) == ContainerSlotType::CreatedOutput
                        && source.slot == CREATED_ITEM_SLOT,
                )?;
                plan.dropped.push(item.copy_with_amount(i32::from(*count)));
            }
            _ => return Err(Rejected::Invalid),
        }
    }
    Ok(plan)
}
