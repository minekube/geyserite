//! Clicks of the Bedrock client on the contents of a bundle.
//!
//! Ported from: org/geysermc/geyser/translator/inventory/BundleInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/BundleInventoryTranslator.java

use bedrock_protocol_rs::packet::{ItemStackRequestAction, ItemStackRequestSlotData};
use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};

use super::request::{container_of, is_cursor, PlanResult, Rejected, RequestPlan, WindowView};
use crate::inventory::click::{Click, ClickInventory};
use crate::inventory::{can_stack, ContainerSlotType, GeyserItemStack};
use crate::session::cache::bundle_cache::BundleCache;
use crate::util::fraction::Fraction;

pub fn is_bundle_slot(slot: &ItemStackRequestSlotData) -> bool {
    container_of(slot) == ContainerSlotType::DynamicContainer
}

fn bundle_id(slot: &ItemStackRequestSlotData) -> i32 {
    slot.container_name
        .as_ref()
        .and_then(|name| name.dynamic_id)
        .map_or(-1, |id| id as i32)
}

/// The one action of a request that moves an item into or out of a bundle, `None` if the
/// request is about something else.
fn bundle_action(
    actions: &[ItemStackRequestAction],
) -> Option<(i32, &ItemStackRequestSlotData, &ItemStackRequestSlotData)> {
    let mut found = None;
    for action in actions {
        let (count, source, destination) = match action {
            // Can be seen when inserting an item that's already present within the bundle
            ItemStackRequestAction::Swap { source, destination }
                if is_bundle_slot(source) && is_bundle_slot(destination) =>
            {
                continue
            }
            ItemStackRequestAction::Take { count, source, destination }
            | ItemStackRequestAction::Place { count, source, destination } => {
                (i32::from(*count), source, destination)
            }
            _ => return None,
        };
        match (is_bundle_slot(source), is_bundle_slot(destination)) {
            // The client rearranges the contents of the bundle, which Java has no notion of
            (true, true) => {}
            (false, false) => return None,
            _ => found = Some((count, source, destination)),
        }
    }
    found
}

/// `None` if no bundle is involved, and the request has to be handled as any other.
pub(super) fn handle_bundle<'a>(
    window: &'a WindowView<'a>,
    actions: &[ItemStackRequestAction],
) -> Option<PlanResult<'a>> {
    let (count, source, destination) = bundle_action(actions)?;
    Some(if is_bundle_slot(destination) {
        place_into_bundle(window, count, source, bundle_id(destination))
    } else {
        take_from_bundle(window, source, destination)
    })
}

/// How much of the item a click moves into the bundle
fn fitting_amount(window: &WindowView, contents: &[GeyserItemStack], item: &GeyserItemStack) -> i32 {
    let max_stack_size = |item: &GeyserItemStack| window.max_stack_size(item);
    let weight = calculate_bundle_weight(contents, &max_stack_size);
    capacity_for_item_stack(weight, item, &max_stack_size).min(item.amount())
}

fn contents(bundle: &GeyserItemStack) -> &[GeyserItemStack] {
    bundle.bundle_data().map_or(&[], |data| data.contents())
}

fn find_bundle(window: &WindowView, id: i32) -> Option<(i32, GeyserItemStack)> {
    (0..window.total_size())
        .map(|slot| (slot, window.item(slot)))
        .find(|(_, item)| id != -1 && item.bundle_id() == id)
}

fn place_into_bundle<'a>(
    window: &'a WindowView<'a>,
    count: i32,
    source: &ItemStackRequestSlotData,
    bundle_id: i32,
) -> PlanResult<'a> {
    let mut request = RequestPlan::new(window);
    let cursor = window.cursor();

    if bundle_id != -1 && cursor.bundle_id() == bundle_id {
        // We are currently holding the bundle and trying to pick an item up
        let source_slot = window.java_slot(source);
        let item = window.item(source_slot);
        // An empty slot would be treated as just plumping the bundle down
        if item.is_empty() || source.stack_network_id != item.net_id() {
            return Err(Rejected::Invalid);
        }
        // Differs if the weight of the bundle isn't the same on Java and Bedrock
        if count != fitting_amount(window, contents(&cursor), &item) {
            return Err(Rejected::Invalid);
        }
        request.plan.add(Click::LeftBundleFromCursor, source_slot);
        return Ok(request);
    }

    let (bundle_slot, bundle) = find_bundle(window, bundle_id).ok_or(Rejected::Invalid)?;
    if !window.check_net_id(source) {
        return Err(Rejected::Invalid);
    }

    // The slot in the bundle does not matter; Java always inserts items at the beginning.
    // Java only knows adding the item on the cursor, so an item of a slot is picked up first.
    let source_slot = (!is_cursor(source)).then(|| window.java_slot(source));
    if let Some(slot) = source_slot {
        request.plan.add(Click::Left, slot);
    }
    let amount = fitting_amount(window, contents(&bundle), request.plan.cursor());
    if count != amount {
        return Err(Rejected::Invalid);
    }
    request.plan.add(Click::LeftBundle, bundle_slot);
    if let Some(slot) = source_slot {
        if !request.plan.cursor().is_empty() {
            // Return what did not fit
            request.plan.add(Click::Left, slot);
        }
    }
    Ok(request)
}

fn take_from_bundle<'a>(
    window: &'a WindowView<'a>,
    source: &ItemStackRequestSlotData,
    destination: &ItemStackRequestSlotData,
) -> PlanResult<'a> {
    let mut request = RequestPlan::new(window);
    let cursor = window.cursor();
    let bundle_id = bundle_id(source);

    if bundle_id != -1 && cursor.bundle_id() == bundle_id {
        // Which item is taken can't be selected while the bundle is held: it's the first one
        let first = contents(&cursor).first().ok_or(Rejected::Invalid)?;
        let slot = window.java_slot(destination);
        // An item can't be put down on an existing stack, even if it is the same
        if source.stack_network_id != first.net_id() || !window.item(slot).is_empty() {
            return Err(Rejected::Invalid);
        }
        request.plan.add(Click::RightBundle, slot);
        return Ok(request);
    }

    let (bundle_slot, bundle) = find_bundle(window, bundle_id).ok_or(Rejected::Invalid)?;
    let contents = contents(&bundle);
    let raw_slot = usize::from(source.slot);
    // The item always moves through the cursor
    if raw_slot >= contents.len() || !cursor.is_empty() {
        return Err(Rejected::Invalid);
    }
    // Bedrock's indexes are flipped around - the first item shown to it is the last index
    let index = BundleCache::platform_convert_slot(contents.len(), raw_slot);
    let item = &contents[index];
    if item.net_id() != source.stack_network_id {
        return Err(Rejected::Invalid);
    }
    request.plan.set_desired_bundle_slot(index);
    request.plan.add(Click::RightBundle, bundle_slot);

    if !is_cursor(destination) {
        let slot = window.java_slot(destination);
        let existing = window.item(slot);
        if !existing.is_empty() && !can_stack(item, &existing) {
            return Err(Rejected::Invalid);
        }
        request.plan.add(Click::Left, slot);
    }
    Ok(request)
}

type MaxStackSize<'a> = dyn Fn(&GeyserItemStack) -> i32 + 'a;

/// How full a bundle is, 1 being full.
pub fn calculate_bundle_weight(contents: &[GeyserItemStack], max_stack_size: &MaxStackSize) -> Fraction {
    contents.iter().fold(Fraction::ZERO, |weight, item| {
        weight + item_weight(item, max_stack_size) * Fraction::from(item.amount())
    })
}

fn item_weight(item: &GeyserItemStack, max_stack_size: &MaxStackSize) -> Fraction {
    if let Some(bundle) = item.bundle_data() {
        return Fraction::new(1, 16) + calculate_bundle_weight(bundle.contents(), max_stack_size);
    }
    // This seems to be Java-only, so it can technically cause a weight desync
    if has_bees(item) {
        return Fraction::ONE;
    }
    Fraction::new(1, max_stack_size(item).max(1))
}

fn has_bees(item: &GeyserItemStack) -> bool {
    let bees = item.component_patch().and_then(|patch| patch.get(DataComponentType::Bees));
    match bees {
        // The amount of bees comes first
        Some(DataComponentValue::Raw(bytes)) => bytes.first().is_some_and(|count| *count != 0),
        Some(_) => true,
        None => false,
    }
}

/// How many of the item fit into a bundle that is as full as given.
pub fn capacity_for_item_stack(
    bundle_weight: Fraction,
    item: &GeyserItemStack,
    max_stack_size: &MaxStackSize,
) -> i32 {
    ((Fraction::ONE - bundle_weight) / item_weight(item, max_stack_size)).to_int().max(0)
}
