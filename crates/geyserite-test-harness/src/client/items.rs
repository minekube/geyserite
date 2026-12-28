//! What a player does with the items in a window. The client changes its slots right away and asks
//! the server, which answers with the amounts and the new net ids.

use std::time::Duration;

use anyhow::{ensure, Context, Result};
use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::ContainerSlotType;

use tokio::time::{sleep, Instant};

use super::{as_packet, Client, ClientState, Moment, ARMOR, INVENTORY, OFFHAND, PATIENCE, UI};

/// A slot as requests name it
pub type Slot = (ContainerSlotType, u8);
/// The window and the index in it
type Place = (u32, usize);

pub const CURSOR: Slot = (ContainerSlotType::Cursor, 0);
/// Where the result of a recipe is until it is taken
pub const RESULT: Slot = (ContainerSlotType::CreatedOutput, 50);

/// A slot of the player. The hotbar comes first.
pub const fn own(slot: u8) -> Slot {
    (ContainerSlotType::HotbarAndInventory, slot)
}

/// A slot of a chest
pub const fn chest(slot: u8) -> Slot {
    (ContainerSlotType::LevelEntity, slot)
}

/// What one click of the player does
pub struct Order<'a> {
    state: &'a mut ClientState,
    request: ItemStackRequest,
    changed: Vec<Slot>,
}

impl Order<'_> {
    pub fn action(&mut self, action: ItemStackRequestAction) {
        self.request.actions.push(action);
    }

    /// A text that was typed, for the actions that name one
    pub fn text(&mut self, text: &str) {
        self.request.filter_strings.push(text.to_owned());
    }

    pub fn move_items(&mut self, count: u8, from: Slot, to: Slot) {
        let (source, destination) = (self.slot(from), self.slot(to));
        self.action(if to == CURSOR {
            ItemStackRequestAction::Take { count, source, destination }
        } else {
            ItemStackRequestAction::Place { count, source, destination }
        });
        let mut moved = self.remove(count, from);
        self.change(to, |item| {
            if !item.is_air() {
                moved.count += item.count;
            }
            *item = moved;
        });
    }

    pub fn swap(&mut self, one: Slot, other: Slot) {
        let (source, destination) = (self.slot(one), self.slot(other));
        self.action(ItemStackRequestAction::Swap { source, destination });
        let first = self.state.slot_mut(one).clone();
        let second = std::mem::replace(self.state.slot_mut(other), first);
        *self.state.slot_mut(one) = second;
        self.change(one, |_| {});
        self.change(other, |_| {});
    }

    pub fn drop_items(&mut self, count: u8, from: Slot) {
        let source = self.slot(from);
        self.action(ItemStackRequestAction::Drop { count, source, randomly: false });
        self.remove(count, from);
    }

    pub fn destroy(&mut self, count: u8, from: Slot) {
        let source = self.slot(from);
        self.action(ItemStackRequestAction::Destroy { count, source });
        self.remove(count, from);
    }

    /// Uses up items and has the result ready to be taken.
    pub fn craft(
        &mut self,
        recipe: ItemStackRequestAction,
        result: CraftResultItem,
        times: u8,
        ingredients: &[(Slot, u8)],
    ) {
        self.action(recipe);
        self.action(ItemStackRequestAction::CraftResultsDeprecated {
            result_items: vec![result.clone()],
            times_crafted: times,
        });
        for &(slot, count) in ingredients {
            let source = self.slot(slot);
            self.action(ItemStackRequestAction::Consume { count, source });
            self.remove(count, slot);
        }
        let identifier = result.identifier.unwrap_or_default();
        let known = self.state.item_names.iter().find(|(_, name)| **name == identifier).map(|(id, _)| *id);
        let count = result.item.count * u16::from(times);
        let result = ItemData { runtime_id: known.unwrap_or(i32::MIN), count, ..result.item };
        self.change(RESULT, |item| *item = result);
    }

    fn slot(&mut self, slot: Slot) -> ItemStackRequestSlotData {
        let item = self.state.slot_mut(slot);
        let net_id = if slot == RESULT { self.request.request_id } else { item.net_id };
        ItemStackRequestSlotData::new(slot.0, slot.1, net_id)
    }

    fn remove(&mut self, count: u8, from: Slot) -> ItemData {
        let mut removed = ItemData::AIR;
        self.change(from, |item| {
            removed = item.clone();
            removed.count = count.into();
            item.count = item.count.saturating_sub(count.into());
        });
        removed
    }

    /// The item has no net id until the server answers, so its place is taken by the request.
    fn change(&mut self, slot: Slot, change: impl FnOnce(&mut ItemData)) {
        let item = self.state.slot_mut(slot);
        change(item);
        if item.is_air() || item.count == 0 {
            *item = ItemData::AIR;
        } else {
            item.net_id = self.request.request_id;
            item.using_net_id = true;
        }
        if !self.changed.contains(&slot) {
            self.changed.push(slot);
        }
    }
}

/// The result of a recipe as the client names it
pub fn result(identifier: &str, count: u16) -> CraftResultItem {
    // The original Geyser can not read a shield without them, and ends the session
    let has_blocking_ticks = identifier == "minecraft:shield";
    let item = ItemData { count, has_blocking_ticks, ..ItemData::AIR };
    CraftResultItem { item, identifier: Some(identifier.to_owned()) }
}

impl ClientState {
    /// The container and the place in it that a slot of a request stands for
    fn place_of(&self, (container, slot): Slot) -> Place {
        use ContainerSlotType as Type;
        let id = match container {
            Type::HotbarAndInventory | Type::Hotbar | Type::Inventory => INVENTORY,
            Type::Armor => ARMOR,
            // Requests call it slot 1
            Type::Offhand => return (OFFHAND, 0),
            Type::LevelEntity
            | Type::ShulkerBox
            | Type::Barrel
            | Type::Crafter
            | Type::HorseEquip
            | Type::BrewingInput
            | Type::BrewingResult
            | Type::BrewingFuel
            | Type::FurnaceFuel
            | Type::FurnaceIngredient
            | Type::FurnaceResult
            | Type::BlastFurnaceIngredient
            | Type::SmokerIngredient => self.open_container.as_ref().map_or(UI, |open| open.id as u32),
            _ => UI,
        };
        (id, slot.into())
    }

    fn slot_mut(&mut self, slot: Slot) -> &mut ItemData {
        let (container, slot) = self.place_of(slot);
        let slots = self.containers.entry(container).or_default();
        if slots.len() <= slot {
            slots.resize(slot + 1, ItemData::AIR);
        }
        &mut slots[slot]
    }

    /// What is in a slot, as its name and count
    pub fn has(&self, slot: Slot) -> (&str, u16) {
        let (container, slot) = self.place_of(slot);
        self.slot(container, slot)
    }

    pub fn item_in(&self, slot: Slot) -> ItemData {
        let (container, slot) = self.place_of(slot);
        self.item(container, slot).cloned().unwrap_or_default()
    }

    /// How many items the server put into a place last, after a moment. What the client expects does not
    /// count, and neither does the answer to its request.
    fn told(&self, since: Moment, (container, slot): Place) -> Option<u16> {
        since.packets(self).iter().rev().find_map(|(_, packet)| {
            if let Some(packet) = as_packet::<InventorySlotPacket>(&**packet) {
                return ((packet.container_id, packet.slot as usize) == (container, slot)).then_some(packet.item.count);
            }
            let packet = as_packet::<InventoryContentPacket>(&**packet).filter(|it| it.container_id == container)?;
            packet.contents.get(slot).map(|item| item.count)
        })
    }

    /// Takes the amounts and net ids of the server.
    pub(super) fn on_item_response(&mut self, response: &ItemStackResponse) {
        if response.result != ItemStackResponseStatus::Ok {
            return;
        }
        for container in &response.containers {
            for answer in &container.items {
                let item = self.slot_mut((container.container.container, answer.slot));
                if answer.count == 0 {
                    *item = ItemData::AIR;
                } else {
                    item.count = answer.count.into();
                    item.net_id = answer.stack_network_id;
                }
            }
        }
    }
}

impl Client {
    /// Does something with items that the server has to allow. It also has to end up with the same
    /// amounts as the client.
    pub async fn order(&self, build: impl FnOnce(&mut Order)) -> Result<()> {
        self.see_all_items().await?;
        self.order_at_once(build).await
    }

    /// Like `order`, but without the wait. That is for many clicks in a row where no window opened and
    /// no result changes, because the waits take minutes together.
    pub async fn order_at_once(&self, build: impl FnOnce(&mut Order)) -> Result<()> {
        let (request, expected) = self.build(build);
        let since = self.now();
        let response = self.answer_to(&request).await?;
        ensure!(
            response.result == ItemStackResponseStatus::Ok,
            "the server refuses what {} does: {:?} for {:?}",
            self.name(),
            response.result,
            request.actions
        );
        // Only the server knows what comes out, and outside of a crafting grid also what is used up. The
        // proxy still answers with what was there before, or not about it at all. The scenario checks what
        // it gets.
        let used: Vec<Slot> = {
            let slots = request.actions.iter().filter_map(|action| match action {
                // A villager gets the next payment out of the inventory at once
                ItemStackRequestAction::Consume { source, .. }
                    if matches!(
                        source.container,
                        ContainerSlotType::Trade2Ingredient1 | ContainerSlotType::Trade2Ingredient2
                    ) =>
                {
                    None
                }
                ItemStackRequestAction::Consume { source, .. } => Some((source.container, source.slot)),
                _ => None,
            });
            slots.collect()
        };
        let is_grid = |container| container == ContainerSlotType::CraftingInput;
        let compared = response.containers.iter().filter(|it| used.is_empty() || is_grid(it.container.container));
        for container in compared {
            for answer in &container.items {
                let slot = (container.container.container, answer.slot);
                let place = self.state().place_of(slot);
                let known = expected.iter().find(|(expected, _)| *expected == place);
                ensure!(
                    known.is_none_or(|(_, count)| *count == u16::from(answer.count)),
                    "the server says {} are in {slot:?} and not {:?}, after {:?}",
                    answer.count,
                    known.map(|(_, count)| count),
                    request.actions
                );
            }
        }
        // The client already shows what it expects. A loom or a stonecutter first repeats what was there
        // when its button was pressed, so only the word of the server counts.
        for slot in used.into_iter().filter(|(container, _)| !is_grid(*container)) {
            let place = self.state().place_of(slot);
            let (_, count) = expected.iter().find(|(it, _)| *it == place).context("nothing was used up")?;
            let what = format!("the server says that {count} are left in {slot:?} of what they used up");
            self.until(&what, |state| state.told(since, place) == Some(*count)).await?;
        }
        Ok(())
    }

    /// Waits until the server has nothing more to say about items. It repeats all of them after a
    /// window opened and after a result changed, and whoever clicks before that sees older ones.
    async fn see_all_items(&self) -> Result<()> {
        const QUIET: Duration = Duration::from_millis(200);
        let deadline = Instant::now() + PATIENCE;
        loop {
            let since = self.now();
            sleep(QUIET).await;
            if self.packets::<InventoryContentPacket>(since).is_empty()
                && self.packets::<InventorySlotPacket>(since).is_empty()
            {
                return Ok(());
            }
            ensure!(Instant::now() < deadline, "the server does not stop to tell {} about items", self.name());
        }
    }

    /// Does something with items that the server must not allow.
    pub async fn refused_order(&self, build: impl FnOnce(&mut Order)) -> Result<()> {
        self.see_all_items().await?;
        let (request, _) = self.build(build);
        let response = self.answer_to(&request).await?;
        ensure!(
            response.result != ItemStackResponseStatus::Ok,
            "the server lets {} do {:?}",
            self.name(),
            request.actions
        );
        Ok(())
    }

    fn build(&self, build: impl FnOnce(&mut Order)) -> (ItemStackRequest, Vec<(Place, u16)>) {
        let mut state = self.state();
        // The client only uses negative odd numbers
        state.last_request -= 2;
        let request = ItemStackRequest::new(state.last_request, Vec::new());
        let mut order = Order { state: &mut state, request, changed: Vec::new() };
        build(&mut order);
        let Order { request, changed, .. } = order;
        *state.slot_mut(RESULT) = ItemData::AIR;
        let expected = changed.into_iter().filter(|slot| *slot != RESULT);
        let expected = expected.map(|slot| (state.place_of(slot), state.has(slot).1)).collect();
        (request, expected)
    }

    async fn answer_to(&self, request: &ItemStackRequest) -> Result<ItemStackResponse> {
        let since = self.now();
        self.send(&ItemStackRequestPacket::with_requests(vec![request.clone()])).await?;
        let find = |it: &ItemStackResponsePacket| {
            it.entries.iter().find(|entry| entry.request_id == request.request_id).cloned()
        };
        let packet =
            self.packet(since, "the server answers what they did with an item", |it| find(it).is_some()).await?;
        find(&packet).context("no answer")
    }

    /// Presses the key for the own inventory.
    pub async fn open_inventory(&self) -> Result<()> {
        let runtime_entity_id = self.state().runtime_id;
        let packet = InteractPacket { action: InteractAction::OpenInventory, runtime_entity_id, mouse_position: None };
        self.send(&packet).await?;
        self.until("their inventory is open", |state| state.open_container.is_some()).await
    }

    /// Clicks on everything in a slot, and then on another one.
    pub async fn move_stack(&self, from: Slot, to: Slot) -> Result<()> {
        // Nobody can take what is not there yet, and an older number is wrong
        self.see_all_items().await?;
        self.until(&format!("something is in {from:?}"), |state| state.has(from).1 > 0).await?;
        let count = u8::try_from(self.state().has(from).1)?;
        self.order_at_once(|it| it.move_items(count, from, CURSOR)).await?;
        self.order(|it| it.move_items(count, CURSOR, to)).await
    }

    /// Moves a part of a stack with the cursor.
    pub async fn move_some(&self, count: u8, from: Slot, to: Slot) -> Result<()> {
        self.order(|it| it.move_items(count, from, CURSOR)).await?;
        self.order(|it| it.move_items(count, CURSOR, to)).await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::client::{Keeps, NEWEST};

    #[test]
    fn only_the_last_word_of_the_server_counts() {
        const BANNER: Slot = (ContainerSlotType::LoomInput, 9);
        let banners = |count| ItemData { runtime_id: 1, count, ..ItemData::AIR };
        let mut state = ClientState::new(NEWEST, Keeps::AllButChunks, false, false);
        let place = state.place_of(BANNER);
        // The client expects that one is left
        *state.slot_mut(BANNER) = banners(1);
        assert_eq!(state.told(Moment::START, place), None);

        let slot = |slot, count| InventorySlotPacket {
            container_id: UI,
            slot,
            item: banners(count),
            ..InventorySlotPacket::default()
        };
        // Paper repeats what was there before, and only then takes one away
        for (packet, told) in [(slot(9, 2), Some(2)), (slot(10, 5), Some(2)), (slot(9, 1), Some(1))] {
            state.history.push(("InventorySlot", Arc::new(packet)));
            assert_eq!(state.told(Moment::START, place), told);
        }
        assert_eq!(state.told(Moment(state.history.len()), place), None);

        let contents = vec![banners(7), ItemData::AIR];
        let packet = InventoryContentPacket { container_id: INVENTORY, contents, ..InventoryContentPacket::default() };
        state.history.push(("InventoryContent", Arc::new(packet)));
        assert_eq!([0, 1, 2].map(|slot| state.told(Moment::START, (INVENTORY, slot))), [Some(7), Some(0), None]);
    }
}
