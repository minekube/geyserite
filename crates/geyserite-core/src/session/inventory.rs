//! What a session does with its inventories: keeps track of their items, and carries out what
//! the client asks for as clicks on the Java server.
//!
//! Ported from: org/geysermc/geyser/translator/inventory/InventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/PlayerInventoryTranslator.java
//! Ported from: org/geysermc/geyser/inventory/Inventory.java
//! Ported from: org/geysermc/geyser/inventory/click/ClickPlan.java
//! Ported from: org/geysermc/geyser/session/cache/BundleCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/InventoryTranslator.java

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    ContainerRegistryCleanupPacket, EntityEventType, FullContainerName, InventoryContentPacket, InventorySlotPacket,
    ItemData, ItemStackRequest, ItemStackRequestAction, ItemStackResponse, ItemStackResponseContainer,
    ItemStackResponsePacket, ItemStackResponseSlot,
};
use bytes::BytesMut;
use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};
use geyserite_protocol_java::minecraft_codec::MINECRAFT_CODEC;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::serverbound::{
    Hand, ServerboundContainerClickPacket, ServerboundSelectBundleItemPacket, ServerboundSetCreativeModeSlotPacket,
};
use geyserite_protocol_java::packets::{ItemStackJava, ServerboundPlaceRecipePacket};
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::ProtocolState;

use super::cache::bundle_cache::{BundleCache, BundleData, BUNDLE_CONTAINER_ID};
use super::GeyserSession;
use crate::entity::class::Cx;
use crate::entity::EntityFlag;
use crate::inventory::click::{BundleEffect, Click, ClickInventory, PlannedClick, MAX_CLICKS_PER_TICK};
use crate::inventory::recipe::{RecipeData, SlotDisplay};
use crate::inventory::{
    can_stack, ContainerSlotType, ContainerType, GeyserItemStack, Inventory, InventoryHolder, InventoryHolderRef,
};
use crate::item::hashing::hash_stack;
use crate::session::cache::tags::ItemTag;
use crate::skin::fake_head_provider::HELMET_SLOT;
use crate::text::brief;
use crate::translator::inventory::player::update_worn_head;
use crate::translator::inventory::{
    plan_auto_crafting, plan_crafting, plan_creative_item, plan_creative_request, plan_request, AutoCraftingPlan,
    CreativePlan, CreativeRequest, Outcome, PlanResult, Rejected, RequestInfo, RequestPlan, WindowView,
};
use crate::translator::item::item_details::track_lodestone;
use crate::translator::item::ItemTranslator;
use crate::util::inventory_utils;
use crate::util::item_utils::ItemUtils;

const CREATIVE: u32 = 1;
/// Where the result of a crafting grid lies, in Java
const RESULT_SLOT: i32 = 0;
/// The slot that makes creative players drop an item
const DROP_SLOT: i16 = -1;
/// How many slots Bedrock clears when it gets the contents of a bundle
const BUNDLE_SLOTS: usize = 64;

/// The container Bedrock knows the contents of a bundle by
fn bundle_container(id: i32) -> FullContainerName {
    FullContainerName::with_dynamic_id(ContainerSlotType::DynamicContainer, id as u32)
}

/// Sends the client a slot of a bundle
fn send_bundle_slot(session: &GeyserSession, bundle_id: i32, slot: usize, item: ItemData, bundle: &ItemData) {
    let mut packet = InventorySlotPacket::new(BUNDLE_CONTAINER_ID as u32, slot as u32, item);
    packet.container_name_data = Some(bundle_container(bundle_id));
    packet.storage_item = Some(bundle.clone());
    session.send_packet(&packet);
}

/// What a session keeps about its inventories besides their contents
pub struct InventoryState {
    clicks_left: AtomicI32,
    /// Whether the open crafting grid was emptied on the client while its recipes are sent again
    pub crafting_grid_hidden: AtomicBool,
}

impl Default for InventoryState {
    fn default() -> Self {
        Self { clicks_left: AtomicI32::new(MAX_CLICKS_PER_TICK), crafting_grid_hidden: AtomicBool::new(false) }
    }
}

impl InventoryState {
    /// Every tick has clicks of its own
    pub(super) fn refill_clicks(&self) {
        self.clicks_left.store(MAX_CLICKS_PER_TICK, Ordering::Release);
    }

    fn take_click(&self) -> bool {
        let take = |left: i32| (left > 0).then(|| left - 1);
        self.clicks_left.try_update(Ordering::AcqRel, Ordering::Acquire, take).is_ok()
    }
}

impl GeyserSession {
    // The inventories

    pub fn inventory_state(&self) -> &InventoryState {
        &self.inventory_state
    }

    /// The inventory that is open, which may be the player's own
    pub fn current_inventory(&self) -> Option<InventoryHolderRef> {
        self.current_inventory.read().clone()
    }

    pub fn set_current_inventory(&self, holder: Option<InventoryHolderRef>) {
        *self.current_inventory.write() = holder;
    }

    /// The container that is open
    pub fn open_inventory(&self) -> Option<Arc<InventoryHolder>> {
        self.current_inventory.read().as_ref()?.container().cloned()
    }

    pub(crate) fn store_old_items(&self) {
        self.player_inventory_mut().inventory_mut().store_old_components();
        if let Some(container) = self.open_inventory() {
            container.inventory_mut().store_old_components();
        }
    }

    /// The inventory with a Java window id. That of the player always exists.
    ///
    /// Ported from: `InventoryUtils.getInventory`
    pub fn get_inventory(&self, java_id: i32) -> Option<InventoryHolderRef> {
        if java_id == 0 {
            return Some(InventoryHolderRef::Player);
        }
        self.current_inventory().filter(|holder| holder.java_id() == java_id)
    }

    /// Bedrock shouldn't be told to open an id that it still has to close.
    ///
    /// Ported from: the constructor of `Inventory`
    pub fn avoid_used_bedrock_id(&self, inventory: &mut Inventory) {
        let id = inventory.bedrock_id();
        let used = self.current_inventory().is_some_and(|holder| holder.bedrock_id() == id);
        if used || self.is_closing_inventory() {
            inventory.set_bedrock_id(id + 1);
        }
    }

    pub fn cancel_container_output_check(&self) {
        self.container_output_generation.fetch_add(1, Ordering::AcqRel);
    }

    // Their items

    /// Ported from: `GeyserItemStack.from` and `BundleCache.initialize`
    pub fn item_from_java(&self, item: &ItemStackJava) -> GeyserItemStack {
        if item.is_empty() {
            return GeyserItemStack::EMPTY;
        }
        let mut stack = if item.data_components.is_empty() {
            GeyserItemStack::from_item_stack(item.item_id, item.count)
        } else {
            GeyserItemStack::with_data_components(item.item_id, item.count, item.data_components.clone())
        };
        self.initialize_bundle(&mut stack);
        stack
    }

    /// Unpacks what a bundle contains, so that each item can have a net id
    fn initialize_bundle(&self, stack: &mut GeyserItemStack) {
        if stack.is_empty() || !self.java_registries().is(&ItemTag::BUNDLES, stack.java_id()) {
            return;
        }
        let patch = stack.component_patch();
        let contents =
            patch.as_ref().and_then(|patch| patch.get(DataComponentType::BundleContents)).map(
                |contents| match contents {
                    DataComponentValue::ItemStackList(contents) => contents
                        .iter()
                        .map(|item| {
                            self.item_from_java(&ItemStackJava {
                                item_id: item.item_id,
                                count: item.count,
                                data_components: item.data_components.clone(),
                            })
                        })
                        .collect(),
                    _ => Vec::new(),
                },
            );
        stack.set_bundle_data(Some(BundleData::with_contents(contents.unwrap_or_default())));
    }

    /// An item as the client gets to see it in an inventory
    ///
    /// Ported from: `GeyserItemStack.getItemData` and `BundleCache.checkForBundle`
    pub fn item_data(&self, item: &GeyserItemStack) -> ItemData {
        let data = self.item_data_without_contents(item);
        let Some(bundle) = item.bundle_data().filter(|_| !item.is_empty()) else {
            return data;
        };

        // This is how BDS does it: all slots are sent, since the client keeps the old item of a
        // slot that isn't mentioned. The order is reversed to line up with Java
        let mut contents: Vec<ItemData> = bundle.contents().iter().rev().map(|item| self.item_data(item)).collect();
        contents.resize_with(BUNDLE_SLOTS.max(contents.len()), ItemData::air);
        let mut packet = InventoryContentPacket::with_contents(BUNDLE_CONTAINER_ID as u32, contents);
        packet.container_name_data = bundle_container(bundle.bundle_id());
        packet.storage_item = data.clone();
        self.send_packet(&packet);
        data
    }

    /// Like [`Self::item_data`], but doesn't tell the client again what a bundle contains
    fn item_data_without_contents(&self, item: &GeyserItemStack) -> ItemData {
        let mut data = ItemTranslator::translate_to_bedrock(self, item).to_item_data();
        // Also if the version of the client doesn't have the item, and gets air for it
        if !item.is_empty() {
            data.net_id = item.net_id();
            data.using_net_id = true;
        }
        if let Some(bundle) = item.bundle_data().filter(|_| !item.is_empty()) {
            if bundle.bundle_id() == -1 {
                tracing::warn!("Bundle ID should not be -1!");
            }
            data.nbt_data = with_bundle_id(&data.nbt_data, bundle.bundle_id());
        }
        data
    }

    /// Gives an item that is put into a slot its net id. It stays as long as the slot holds the
    /// same Bedrock item.
    ///
    /// Ported from: `Inventory.updateItemNetId`
    pub fn track_item(&self, old: &GeyserItemStack, new: &mut GeyserItemStack) {
        if new.is_empty() {
            self.forget_bundle(old);
            self.remove_lodestone_item(old.net_id());
            return;
        }
        let definition = |item| ItemTranslator::bedrock_definition(self, item);
        if definition(old) == definition(new) {
            new.set_net_id(old.net_id());
            match (old.bundle_data(), new.bundle_data_mut()) {
                (Some(old), Some(new)) => self.track_bundle(old, new),
                (None, Some(new)) => self.mark_new_bundle(Some(new)),
                _ => {}
            }
        } else {
            new.set_net_id(self.next_item_net_id());
            self.mark_new_bundle(new.bundle_data_mut());
            self.forget_bundle(old);
            self.remove_lodestone_item(old.net_id());
        }
        track_lodestone(self, new);
    }

    fn mark_new_bundle(&self, bundle: Option<&mut BundleData>) {
        self.bundle_cache.write().mark_new_bundle(bundle, &mut || self.next_item_net_id());
    }

    /// Merges in changes from the server and uses the net ids again where possible.
    ///
    /// Ported from: `BundleData.updateNetIds`
    fn track_bundle(&self, old: &BundleData, new: &mut BundleData) {
        let fresh = new.is_fresh_from_server();
        let old_contents = old.contents();
        // Items can't exactly be rearranged in a bundle; they can only be removed at an index,
        // or inserted.
        let mut old_index = 0;
        for item in new.contents_mut() {
            if old_index >= old_contents.len() {
                // Otherwise it has a net id already
                if fresh {
                    self.track_item(&GeyserItemStack::EMPTY, item);
                }
                continue;
            }
            // Assume that everything that follows is shifted as well
            let matching =
                [Some(old_index), Some(old_index + 1), old_index.checked_sub(1)].into_iter().flatten().find(|index| {
                    old_contents.get(*index).is_some_and(|old| can_stack(old, item, &self.component_cache().read()))
                });
            match matching {
                Some(index) => {
                    old_index = index;
                    self.track_item(&old_contents[index], item);
                }
                None if fresh => self.track_item(&GeyserItemStack::EMPTY, item),
                None => {}
            }
            old_index += 1;
        }
        new.set_bundle_id(old.bundle_id());
    }

    /// Tells the client that it doesn't need the contents of a bundle anymore
    ///
    /// Ported from: `BundleCache.onOldItemDelete`
    fn forget_bundle(&self, item: &GeyserItemStack) {
        let id = item.bundle_id();
        if id != -1 {
            let containers = vec![bundle_container(id)];
            self.send_packet(&ContainerRegistryCleanupPacket::with_containers(containers));
        }
    }

    /// Ported from: `BundleCache.onInventoryClose`
    pub fn forget_bundles_of(&self, holder: &InventoryHolderRef) {
        if holder.container().is_some() {
            for item in holder.items(self) {
                self.forget_bundle(&item);
            }
        }
    }

    /// Forgets the lodestones of compasses that are in no inventory anymore, for which Java has its
    /// garbage collector. Only call this once new items are in place: they keep the tracking ids of
    /// the old ones, which the client knows already.
    pub fn forget_lost_lodestones(&self) {
        fn collect(items: &[GeyserItemStack], net_ids: &mut HashSet<i32>) {
            for item in items {
                net_ids.insert(item.net_id());
                collect(item.bundle_data().map_or(&[], BundleData::contents), net_ids);
            }
        }
        if !self.lodestone_cache().read().has_items() {
            return;
        }
        let mut net_ids = HashSet::new();
        if let Some(container) = self.open_inventory() {
            collect(container.inventory().items(), &mut net_ids);
        }
        {
            let inventory = self.player_inventory().read();
            collect(inventory.items(), &mut net_ids);
            collect(std::slice::from_ref(inventory.cursor()), &mut net_ids);
        }
        self.lodestone_cache().write().retain_items(&net_ids);
    }

    /// Ported from: `BundleCache.onItemAdded`
    fn send_added_bundle_item(&self, bundle: &GeyserItemStack) {
        let Some(data) = bundle.bundle_data() else { return };
        let Some(added) = data.contents().first() else { return };
        let slot = BundleCache::platform_convert_slot(data.contents().len(), 0);
        let added = self.item_data(added);
        let bundle_data = self.item_data_without_contents(bundle);
        send_bundle_slot(self, data.bundle_id(), slot, added, &bundle_data);
    }

    /// Ported from: `BundleCache.onItemRemoved`
    fn send_removed_bundle_item(&self, bundle: &GeyserItemStack, index: usize) {
        let Some(data) = bundle.bundle_data() else { return };
        let contents = data.contents();
        let bundle_data = self.item_data_without_contents(bundle);
        // The first slot is now blank
        let blank = BundleCache::platform_convert_slot(contents.len() + 1, 0);
        send_bundle_slot(self, data.bundle_id(), blank, ItemData::air(), &bundle_data);
        // Every item that came before the removed one moves
        for (position, item) in contents.iter().enumerate().take(index) {
            let slot = BundleCache::platform_convert_slot(contents.len(), position);
            send_bundle_slot(self, data.bundle_id(), slot, self.item_data(item), &bundle_data);
        }
    }

    /// Ends the use of the held crossbow once the server says that it is loaded.
    ///
    /// Bedrock would load it again as long as the button is held, and never says when it isn't
    /// anymore. The event makes the client wait for a new press.
    ///
    /// Ported from: `PlayerInventory.setItem`
    pub(super) fn stop_charging_crossbow(&self, held: &GeyserItemStack) {
        let player = self.player_entity();
        if player.used_item_hand() != Hand::MainHand
            || !player.base().get_flag(EntityFlag::UsingItem)
            || self.identifier(held).as_deref() != Some("minecraft:crossbow")
            || !held.has_charged_projectiles()
        {
            return;
        }
        Cx::new(self, player).play_entity_event(EntityEventType::FinishedChargingItem, 0);
        player.base().set_flag(EntityFlag::UsingItem, false);
        player.update_bedrock_metadata(self);
        self.release_item();
    }

    pub fn set_cursor(&self, mut item: GeyserItemStack) {
        let old = self.player_inventory().read().cursor().clone();
        self.track_item(&old, &mut item);
        self.player_inventory_mut().set_cursor(item);
    }

    // Clicks

    /// Sends a packet of the game state to the Java server, in the order of the calls
    ///
    /// Ported from: `GeyserSession.sendDownstreamGamePacket`
    pub fn send_java(&self, packet_id: i32, encode: impl FnOnce(&mut BytesMut)) {
        self.in_java_state(|state| match state {
            Some(ProtocolState::Game) => self.send_java_in_any_state(packet_id, encode),
            Some(_) => {
                tracing::debug!("Not sending game packet {packet_id:#x}: the server isn't ready for it");
            }
            None => {}
        });
    }

    /// Sends a packet with the id it has in the state of the connection. Not every state has every packet.
    ///
    /// Ported from: `GeyserSession.sendDownstreamPacket`
    pub fn send_java_packet<P: MinecraftPacket + 'static>(&self, packet: &P) {
        self.in_java_state(|state| {
            let Some(state) = state else {
                tracing::debug!("Not sending {}: there is no connection to a server", std::any::type_name::<P>());
                return;
            };
            if let Some(packet) = self.write_java_packet(state, packet) {
                self.send_raw_java(packet);
            }
        });
    }

    /// Runs something with the state of the connection to the Java server, which no other thread can change
    /// meanwhile. There is none without a connection.
    pub(crate) fn in_java_state<T>(&self, run: impl FnOnce(Option<ProtocolState>) -> T) -> T {
        // Not locked meanwhile, as sending needs it too
        let downstream = self.downstream().read().clone();
        match downstream {
            Some(downstream) => downstream.in_state(|state| run(Some(state))),
            None => run(self.java_state()),
        }
    }

    /// Gives nothing if the state doesn't have the packet
    pub(crate) fn write_java_packet<P: MinecraftPacket + 'static>(
        &self,
        state: ProtocolState,
        packet: &P,
    ) -> Option<RawPacket> {
        let registry = MINECRAFT_CODEC.get_registry(state);
        let Some(id) = registry.and_then(geyserite_protocol_java::PacketRegistry::get_serverbound_id::<P>) else {
            tracing::debug!("Not sending {} in the state {state:?}", std::any::type_name::<P>());
            return None;
        };
        let mut data = BytesMut::new();
        packet.serialize(&mut data);
        Some(RawPacket::new(id, data.freeze()))
    }

    pub fn send_java_in_any_state(&self, packet_id: i32, encode: impl FnOnce(&mut BytesMut)) {
        let mut buf = BytesMut::new();
        encode(&mut buf);
        self.send_raw_java(RawPacket::new(packet_id, buf.freeze()));
    }

    /// The state of the connection to the Java server, `None` without one
    pub fn java_state(&self) -> Option<ProtocolState> {
        // Not locked meanwhile, as whoever holds the state may need it to send
        let downstream = self.downstream.read().clone();
        let state = downstream.map(|downstream| downstream.state_sync());
        #[cfg(test)]
        let state = state.or_else(|| (!self.is_closed()).then(|| *self.java_state_for_test.lock()));
        state
    }

    fn window_view(&self, holder: &InventoryHolderRef) -> ViewSource {
        ViewSource {
            holder: holder.clone(),
            items: holder.items(self),
            cursor: self.player_inventory().read().cursor().clone(),
        }
    }

    /// Plans clicks on what a window contains at the moment, and carries them out.
    pub fn carry_out<F>(&self, holder: &InventoryHolderRef, plan: F) -> Outcome
    where
        F: for<'a> FnOnce(&'a WindowView<'a>) -> PlanResult<'a>,
    {
        let source = self.window_view(holder);
        let view = WindowView::new(self, source.holder.slots(), source.items, source.cursor);
        let mut request = plan(&view)?;
        self.store_written(holder, &view);
        Ok(self.click(holder, &mut request))
    }

    /// Carries out actions that have no special meaning
    pub fn carry_out_request(&self, holder: &InventoryHolderRef, actions: &[ItemStackRequestAction]) -> Outcome {
        self.carry_out(holder, |window| plan_request(window, actions))
    }

    /// Crafts a recipe that the player clicked in the recipe book
    ///
    /// Ported from: `InventoryTranslator.translateAutoCraftingRequest`
    fn carry_out_auto_crafting(&self, holder: &InventoryHolderRef, actions: &[ItemStackRequestAction]) -> Outcome {
        let source = self.window_view(holder);
        let view = WindowView::new(self, source.holder.slots(), source.items, source.cursor);
        let AutoCraftingPlan { mut fill, java_recipe, times_crafted, result } = plan_auto_crafting(&view, actions)?;

        let filled = fill.affected_slots();
        if let Some(recipe) = java_recipe {
            // Our copy of the inventory gets what Bedrock predicted, without any click. The server fills the grid
            // itself and may take the ingredients from other slots. The click below reports what is here, so the
            // server corrects every slot that it filled differently.
            self.store_simulated(holder, &fill);
            // What a Java client sends for a click in its recipe book, or for a shift click
            let packet = ServerboundPlaceRecipePacket {
                container_id: holder.java_id(),
                recipe,
                use_max_items: times_crafted > 1,
            };
            self.send_java_packet(&packet);
            // In a crafting table, Java counts the state id up once for every recipe it places
            // (CraftingMenu#slotChangedCraftingGrid as of 26.4.1). If the server drops the packet, as the packet
            // limiter of Paper does, the click below doesn't match and the whole window is sent again. That always
            // happens in the grid of the player's inventory, where Java counts up for every slot of the grid it
            // touches (InventoryMenu#slotsChanged).
            holder.with_inventory_mut(self, |inventory| inventory.state_ids_mut().increment(1));
        } else {
            // The Java server doesn't know recipes that were made up here, such as those for firework rockets. A Java
            // player fills the grid by hand.
            self.click(holder, &mut fill);
        }

        // Shift-click the result, as a player does after filling the grid
        holder.set_item(self, RESULT_SLOT, result);
        let collected = self.carry_out(holder, |window| {
            let mut request = RequestPlan::new(window);
            request.plan.add(Click::LeftShift, RESULT_SLOT)?;
            if java_recipe.is_some() {
                request.plan.report_slots(filled.clone());
            }
            request.refresh = true;
            Ok(request)
        })?;
        // A Java client doesn't keep the result that it predicted either (CraftingMenu#quickMoveStack as of 26.4.1).
        // The server sends the slot whenever the grid changes.
        holder.set_item(self, RESULT_SLOT, GeyserItemStack::EMPTY);
        Ok(filled.union(&collected).copied().collect())
    }

    /// Takes over what a plan changed itself, without a click
    fn store_written(&self, holder: &InventoryHolderRef, view: &WindowView) {
        for (slot, item) in view.written() {
            holder.set_item(self, slot, item);
        }
        if let Some(cursor) = view.written_cursor() {
            self.set_cursor(cursor);
        }
    }

    fn store_simulated(&self, holder: &InventoryHolderRef, request: &RequestPlan) {
        self.set_cursor(request.plan.cursor().clone());
        for (slot, item) in request.plan.simulated_items() {
            holder.set_item(self, *slot, item.clone());
        }
    }

    fn show_bundle_effects(&self, effects: &[BundleEffect]) {
        for effect in effects {
            match effect {
                BundleEffect::Select { .. } => {}
                BundleEffect::Added { bundle } => self.send_added_bundle_item(bundle),
                BundleEffect::Removed { bundle, index } => {
                    self.send_removed_bundle_item(bundle, *index);
                }
            }
        }
    }

    /// Ported from: `ClickPlan.execute`
    fn click(&self, holder: &InventoryHolderRef, request: &mut RequestPlan) -> BTreeSet<i32> {
        let affected = request.affected_slots();
        let window_id = holder.java_id();
        let (refresh, emulate) = (request.refresh, self.emulate_post_1_16_logic.load(Ordering::Acquire));
        let clicks = holder.with_inventory_mut(self, |inventory| {
            let crafting_table = inventory.container_type() == Some(ContainerType::Crafting);
            request.plan.execute(inventory.state_ids_mut(), crafting_table, emulate, refresh)
        });
        for click in &clicks {
            self.send_click(window_id, click);
        }
        self.store_simulated(holder, request);
        affected
    }

    fn send_click(&self, window_id: i32, planned: &PlannedClick) {
        for effect in &planned.bundle_effects {
            if let BundleEffect::Select { slot, index } = effect {
                let packet = ServerboundSelectBundleItemPacket::new(*slot, *index);
                self.send_java(ServerboundSelectBundleItemPacket::PACKET_ID, |buf| packet.encode(buf));
            }
        }
        self.show_bundle_effects(&planned.bundle_effects);

        let (action_type, action_param) = planned.click.action();
        let registries = self.java_registries();
        let packet = ServerboundContainerClickPacket {
            container_id: window_id,
            state_id: planned.state_id,
            slot: planned.slot as i16,
            action_type,
            action_param,
            changed_slots: planned
                .changed_slots
                .iter()
                .map(|(slot, item)| (*slot as i16, hash_stack(&registries, item)))
                .collect(),
            carried_item: hash_stack(&registries, &planned.carried_item),
        };
        self.send_java(ServerboundContainerClickPacket::PACKET_ID, |buf| packet.encode(buf));
    }

    /// Drops an item out of the hotbar that isn't selected. Java doesn't support that, but a
    /// click in the inventory has the same effect.
    ///
    /// Ported from: `BedrockInventoryTransactionTranslator`
    pub fn drop_hotbar_item(&self, slot: usize, all: bool) {
        let slot = self.player_inventory().read().offset_for_hotbar(slot) as i32;
        let click = if all { Click::DropAll } else { Click::DropOne };
        let _ = self.carry_out(&InventoryHolderRef::Player, |window| {
            let mut request = RequestPlan::new(window);
            // Java drops the item without a plan, so this one doesn't count
            request.plan.add_uncounted(click, slot);
            Ok(request)
        });
    }

    // Creative mode

    /// Tells the server what players in creative mode changed. It believes everything.
    fn send_creative_item(&self, slot: i16, item: ItemStackJava) {
        let packet = ServerboundSetCreativeModeSlotPacket::new(slot, item);
        self.send_java(ServerboundSetCreativeModeSlotPacket::PACKET_ID, |buf| packet.encode(buf));
    }

    fn send_creative_slots(&self, holder: &InventoryHolderRef, slots: &BTreeSet<i32>) {
        for slot in slots {
            let item = holder.item(self, *slot);
            self.send_creative_item(*slot as i16, item.to_java(item.amount()));
        }
    }

    fn carry_out_creative_plan(&self, holder: &InventoryHolderRef, view: &WindowView, plan: CreativePlan) -> Outcome {
        let written = view.written().into_values().chain(view.written_cursor());
        // The server also hears of slots that nothing was written to, if an item is moved to its own place
        let told = plan.affected.iter().map(|slot| view.item(*slot)).chain(plan.dropped.iter().cloned());
        ensure_nothing_is_lost(written.chain(told))?;
        for item in &plan.dropped {
            self.send_creative_item(DROP_SLOT, item.to_java(item.amount()));
        }
        // An emptied slot keeps nothing to track: a bundle that was moved still exists
        let (emptied, filled): (BTreeMap<_, _>, BTreeMap<_, _>) =
            view.written().into_iter().partition(|(_, item)| item.is_empty());
        for (slot, item) in emptied {
            self.player_inventory_mut().set_item(slot as usize, item);
        }
        for (slot, item) in filled {
            holder.set_item(self, slot, item);
        }
        match view.written_cursor() {
            Some(cursor) if cursor.is_empty() => self.player_inventory_mut().set_cursor(cursor),
            Some(cursor) => self.set_cursor(cursor),
            None => {}
        }
        self.forget_lost_lodestones();
        self.send_creative_slots(holder, &plan.affected);
        if plan.new_bundle {
            // The client gets all items again, as only that tells it the id of the bundle
            return Err(Rejected::Expected);
        }
        Ok(plan.affected)
    }

    /// Requests that concern the player's own inventory in creative mode
    fn carry_out_creative(&self, holder: &InventoryHolderRef, actions: &[ItemStackRequestAction]) -> Outcome {
        let source = self.window_view(holder);
        let view = WindowView::new(self, source.holder.slots(), source.items, source.cursor);
        if matches!(actions.first(), Some(ItemStackRequestAction::CraftCreative { .. })) {
            let plan = plan_creative_item(&view, actions)?;
            return self.carry_out_creative_plan(holder, &view, plan);
        }
        match plan_creative_request(&view, actions)? {
            CreativeRequest::Direct(plan) => self.carry_out_creative_plan(holder, &view, plan),
            CreativeRequest::Bundle(mut request) => {
                let cursor = request.plan.cursor().clone();
                ensure_nothing_is_lost(request.plan.simulated_items().values().cloned().chain([cursor]))?;
                let affected = request.affected_slots();
                let (changed, effects) = request.plan.execute_for_creative_mode();
                self.show_bundle_effects(&effects);
                self.store_simulated(holder, &request);
                self.send_creative_slots(holder, &changed.into_keys().collect());
                Ok(affected)
            }
        }
    }

    // Requests of the client

    /// Ported from: `InventoryTranslator.translateRequests`
    pub fn translate_requests(&self, holder: &InventoryHolderRef, requests: &[ItemStackRequest]) {
        let mut refresh = false;
        let mut entries = Vec::with_capacity(requests.len());
        for request in requests {
            entries.push(match self.translate_request(holder, request) {
                Ok(affected) => {
                    if matches!(holder, InventoryHolderRef::Player) && affected.contains(&HELMET_SLOT) {
                        update_worn_head(self);
                    }
                    ItemStackResponse::success(request.request_id, self.response_containers(holder, &affected))
                }
                Err(reason) => {
                    if reason == Rejected::Invalid {
                        let actions = format_args!("{:?}", request.actions);
                        tracing::debug!("Rejected inventory request: {}", brief(actions));
                    }
                    // Sync our copy of the inventory with Bedrock's to prevent desyncs
                    refresh = true;
                    ItemStackResponse::error(request.request_id)
                }
            });
        }
        self.send_packet(&ItemStackResponsePacket::with_entries(entries));

        if refresh {
            inventory_utils::update_cursor(self);
            holder.update_inventory(self);
        }

        // We're done with this batch
        holder.with_inventory_mut(self, |inventory| inventory.state_ids_mut().next = -1);
    }

    fn translate_request(&self, holder: &InventoryHolderRef, request: &ItemStackRequest) -> Outcome {
        let actions = &request.actions;
        let first = actions.first().ok_or(Rejected::Invalid)?;
        let special = holder
            .container()
            .and_then(|container| container.translator().translate_special_request(self, container, request));
        if let Some(outcome) = special {
            return outcome;
        }
        let creative = holder.container().is_none() && self.game_mode() == CREATIVE;
        match first {
            ItemStackRequestAction::CraftRecipe { .. } => {
                self.carry_out(holder, |window| plan_crafting(window, actions))
            }
            ItemStackRequestAction::CraftRecipeAuto { .. } => self.carry_out_auto_crafting(holder, actions),
            ItemStackRequestAction::CraftCreative { .. } if !creative => Err(Rejected::Invalid),
            _ if creative => self.carry_out_creative(holder, actions),
            _ => self.carry_out_request(holder, actions),
        }
    }

    /// What the slots of a request contain now
    ///
    /// Ported from: `InventoryTranslator.makeContainerEntries`
    fn response_containers(
        &self,
        holder: &InventoryHolderRef,
        affected: &BTreeSet<i32>,
    ) -> Vec<ItemStackResponseContainer> {
        let mut containers: Vec<(ContainerSlotType, Vec<ItemStackResponseSlot>)> = Vec::new();
        for slot in affected {
            let shown = holder.bedrock_container_slot(*slot);
            let entry = self.response_slot(shown.slot, &holder.item(self, *slot));
            match containers.iter_mut().find(|(container, _)| *container == shown.container) {
                Some((_, slots)) => slots.push(entry),
                None => containers.push((shown.container, vec![entry])),
            }
        }
        let cursor = self.player_inventory().read().cursor().clone();
        containers.push((ContainerSlotType::Cursor, vec![self.response_slot(0, &cursor)]));
        containers
            .into_iter()
            .map(|(container, slots)| {
                ItemStackResponseContainer::with_full_name(FullContainerName::new(container), slots)
            })
            .collect()
    }

    fn response_slot(&self, slot: i32, item: &GeyserItemStack) -> ItemStackResponseSlot {
        let slot = slot as u8;
        if item.is_empty() {
            return ItemStackResponseSlot::new(slot, slot, 0, 0);
        }
        let mut entry = ItemStackResponseSlot::new(slot, slot, item.amount() as u8, item.net_id());
        // As of 1.16.210: Bedrock needs confirmation on what the current item durability is.
        // If 0 is sent, then Bedrock thinks the item is not damaged
        let damage = self.int_component(item, DataComponentType::Damage);
        if let Some((identifier, damage)) = self.identifier(item).zip(damage) {
            entry.durability_correction = ItemUtils::get_correct_bedrock_durability(&identifier, damage);
        }
        entry
    }

    fn int_component(&self, item: &GeyserItemStack, component: DataComponentType) -> Option<i32> {
        let identifier = self.identifier(item)?;
        let value = item.get_component(&identifier, &self.component_cache().read(), component)?;
        match value {
            DataComponentValue::Int(value) => Some(value),
            _ => None,
        }
    }
}

/// What a [`WindowView`] is built of. It borrows the translator of the holder.
struct ViewSource {
    holder: InventoryHolderRef,
    items: Vec<GeyserItemStack>,
    cursor: GeyserItemStack,
}

impl RequestInfo for GeyserSession {
    fn identifier(&self, item: &GeyserItemStack) -> Option<String> {
        self.item_mappings().get_mapping(item.java_id()).map(|mapping| mapping.java_identifier.to_string())
    }

    fn max_stack_size(&self, item: &GeyserItemStack) -> i32 {
        self.int_component(item, DataComponentType::MaxStackSize).unwrap_or(1)
    }

    fn crafting_recipe(&self, net_id: i32) -> Option<RecipeData> {
        self.recipe_cache().crafting_recipe(net_id).map(Arc::unwrap_or_clone)
    }

    fn java_recipe_id(&self, net_id: i32) -> Option<i32> {
        self.recipe_cache().java_recipe_id(net_id)
    }

    fn display_item(&self, display: &SlotDisplay) -> GeyserItemStack {
        let mut item = GeyserItemStack::from_slot_display(&self.java_registries(), display);
        self.initialize_bundle(&mut item);
        item
    }

    fn creative_item(&self, index: usize) -> Option<GeyserItemStack> {
        let item = self.item_mappings().creative_item(index)?.item;
        let mut item = ItemTranslator::item_data_to_java(self, &item);
        self.initialize_bundle(&mut item);
        Some(item)
    }

    fn can_stack(&self, item1: &GeyserItemStack, item2: &GeyserItemStack) -> bool {
        can_stack(item1, item2, &self.component_cache().read())
    }

    fn take_inventory_click(&self) -> bool {
        self.inventory_state().take_click()
    }
}

/// In creative mode the server believes what an item is. One whose components a broken disk lost has to stay
/// where it is, or they would be gone there as well.
fn ensure_nothing_is_lost(mut items: impl Iterator<Item = GeyserItemStack>) -> Result<(), Rejected> {
    if items.any(|item| item.has_lost_components()) {
        return Err(Rejected::Expected);
    }
    Ok(())
}

/// The NBT of an item with the number of its bundle.
///
/// Java just reads the contents of each item, while Bedrock kind of wants its own id for each
/// bundle.
fn with_bundle_id(mut nbt: &[u8], id: i32) -> Vec<u8> {
    let mut tag = match nbtx::from_le_bytes::<nbtx::Value, _>(&mut nbt) {
        Ok(nbtx::Value::Compound(tag)) => tag,
        _ => HashMap::new(),
    };
    tag.insert("bundle_id".to_string(), nbtx::Value::Int(id));
    crate::translator::item::item_nbt_bytes(nbtx::Value::Compound(tag))
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{AutoCraft, CraftResultItem, ItemStackRequestSlotData};
    use geyserite_protocol_java::data::component::{CustomModelData, GlobalPos, LodestoneTracker};
    use geyserite_protocol_java::data::DataComponents;

    use super::*;
    use crate::entity::Vec3f;
    use crate::registry::populator::custom_content::mappings_with;
    use crate::translator::inventory::init_registry;
    use crate::translator::protocol::java::inventory::open_screen::{
        ClientboundOpenScreenPacket, JavaOpenScreenTranslator,
    };
    use crate::translator::protocol::java::inventory::{
        ClientboundContainerSetContentPacket, JavaContainerSetContentTranslator,
    };
    use crate::translator::PacketTranslator;

    const STONE: i32 = 1;

    async fn session_with(slots: &[(usize, i32)]) -> GeyserSession {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        for (slot, amount) in slots {
            session.player_inventory_mut().set_item(*slot, GeyserItemStack::new(STONE, *amount));
        }
        session
    }

    fn slot(container: ContainerSlotType, slot: u8) -> ItemStackRequestSlotData {
        // The client doesn't know the net id
        ItemStackRequestSlotData::new(container, slot, 1)
    }

    /// Carries out the action and returns how many clicks it took
    fn clicks(session: &GeyserSession, action: ItemStackRequestAction) -> Result<usize, Rejected> {
        let result = session.carry_out_request(&InventoryHolderRef::Player, &[action]);
        let clicks = std::mem::take(&mut *session.sent_java_packets.lock()).len();
        result.map(|_| clicks).inspect_err(|_| assert_eq!(clicks, 0))
    }

    #[tokio::test]
    async fn no_more_items_are_dropped_than_there_are() {
        let session = session_with(&[(9, 5)]).await;
        let drop = |count| ItemStackRequestAction::Drop {
            count,
            source: slot(ContainerSlotType::Inventory, 9),
            randomly: false,
        };
        assert_eq!(clicks(&session, drop(6)), Err(Rejected::Invalid));
        assert_eq!(clicks(&session, drop(0)), Err(Rejected::Invalid));
        assert_eq!(clicks(&session, drop(2)), Ok(2));
        assert_eq!(clicks(&session, drop(3)), Ok(1), "the whole stack at once");
        assert!(session.player_inventory().read().get_item(9).is_empty());
        assert_eq!(clicks(&session, drop(1)), Err(Rejected::Invalid));
    }

    #[tokio::test]
    async fn hotbar_keys_are_only_pressed_for_slots() {
        let session = session_with(&[(9, 5)]).await;
        let to_hotbar =
            |source| ItemStackRequestAction::Swap { source, destination: slot(ContainerSlotType::Hotbar, 2) };
        assert_eq!(clicks(&session, to_hotbar(slot(ContainerSlotType::Inventory, 9))), Ok(1));
        assert_eq!(session.player_inventory().read().get_item(38).amount(), 5);

        // There is no key for the cursor
        session.set_cursor(GeyserItemStack::new(2, 1));
        assert_eq!(clicks(&session, to_hotbar(slot(ContainerSlotType::Cursor, 0))), Ok(1));
        assert_eq!(session.player_inventory().read().get_item(38).java_id(), 2);
        assert_eq!(session.player_inventory().read().cursor().amount(), 5);
    }

    /// Only a client that was changed names them. Java fails when it looks for the item.
    #[tokio::test]
    async fn a_slot_before_the_first_of_a_container_is_refused() {
        use ContainerSlotType::{BrewingResult, CraftingInput, CreatedOutput, Inventory};
        let session = session_with(&[]).await;
        let translators = init_registry();
        type Plan = for<'a> fn(&'a WindowView<'a>, &[ItemStackRequestAction]) -> PlanResult<'a>;
        let planned = |container, plan: Plan, actions: &[ItemStackRequestAction]| {
            let translator = translators.get(container).unwrap();
            let items = vec![GeyserItemStack::new(STONE, 2); translator.window_size() as usize];
            let view = WindowView::new(&session, &*translator, items, GeyserItemStack::EMPTY);
            plan(&view, actions).map(|_| ())
        };
        let own = || slot(Inventory, 9);
        // 31 would be the slot of the result
        for (container, kind, first, refused) in
            [(ContainerType::Crafting, CraftingInput, 32, 30), (ContainerType::BrewingStand, BrewingResult, 1, 0)]
        {
            for (number, expected) in [(first, Ok(())), (refused, Err(Rejected::Invalid))] {
                let there = || slot(kind, number);
                let place = ItemStackRequestAction::Place { count: 2, source: own(), destination: there() };
                let take = ItemStackRequestAction::Take { count: 2, source: there(), destination: own() };
                for action in [place, take] {
                    assert_eq!(planned(container, plan_request, std::slice::from_ref(&action)), expected, "{action:?}");
                }
            }
        }

        // The ingredients and the result of a recipe
        let result = CraftResultItem { item: ItemData { count: 1, ..ItemData::AIR }, identifier: None };
        for (ingredient, destination, expected) in [
            (32, own(), Ok(())),
            (30, own(), Err(Rejected::Invalid)),
            (32, slot(CraftingInput, 30), Err(Rejected::Invalid)),
        ] {
            let actions = [
                ItemStackRequestAction::CraftRecipe { recipe_network_id: 1, number_of_requested_crafts: 1 },
                ItemStackRequestAction::CraftResultsDeprecated { result_items: vec![result.clone()], times_crafted: 1 },
                ItemStackRequestAction::Consume { count: 1, source: slot(CraftingInput, ingredient) },
                ItemStackRequestAction::Take { count: 1, source: slot(CreatedOutput, 50), destination },
            ];
            assert_eq!(planned(ContainerType::Crafting, plan_crafting, &actions), expected, "{actions:?}");
        }

        // The last action counts for a bundle, and the first one stays within it
        let translator = translators.get(ContainerType::Crafting).unwrap();
        for (number, expected) in [(32, Ok(())), (30, Err(Rejected::Invalid))] {
            let mut item = GeyserItemStack::new(STONE, 1);
            item.set_net_id(7);
            let mut contents = BundleData::with_contents(vec![item]);
            contents.set_bundle_id(5);
            let mut bundle = GeyserItemStack::new(2, 1);
            bundle.set_bundle_data(Some(contents));
            let items = vec![GeyserItemStack::EMPTY; translator.window_size() as usize];
            let view = WindowView::new(&session, &*translator, items, bundle);
            let inside = || ItemStackRequestSlotData::with_container_name(bundle_container(5), 0, 7);
            let actions = [inside(), slot(CraftingInput, number)].map(|destination| ItemStackRequestAction::Take {
                count: 1,
                source: inside(),
                destination,
            });
            assert_eq!(plan_request(&view, &actions).map(|_| ()), expected, "{number}");
        }
    }

    /// Two sticks out of two planks above each other, clicked in the recipe book of a crafting table
    #[tokio::test]
    async fn a_recipe_of_the_server_is_placed_by_the_server() {
        use crate::inventory::recipe::GeyserShapedRecipe;
        use crate::inventory::recipe_cache::StoredRecipe;
        use geyserite_protocol_java::packets::clientbound::RecipeDisplayData;
        use ContainerSlotType::{CreatedOutput, Inventory as Main};

        const PLANKS: i32 = 36;
        const STICK: i32 = 900;
        // Network ids
        const OF_SERVER: i32 = 50;
        const LEARNED: i32 = 60;

        let session = session_with(&[]).await;
        let ingredients = || vec![SlotDisplay::Item(PLANKS), SlotDisplay::Item(PLANKS)];
        let display = RecipeDisplayData::Shaped {
            width: 1,
            height: 2,
            ingredients: ingredients(),
            result: SlotDisplay::Item(STICK),
            crafting_station: SlotDisplay::Empty,
        };
        let mut recipes = session.recipe_cache().new_recipes(OF_SERVER);
        recipes.add(777, StoredRecipe::new(&display, 0), 1);
        session.recipe_cache().add_to_book(recipes);
        let learned = GeyserShapedRecipe::new(1, 2, ingredients(), SlotDisplay::Item(STICK));
        session.recipe_cache().learn(LEARNED, RecipeData::Shaped(learned));

        // The first ingredient comes from two stacks
        let craft = |recipe: i32, times: u8, consumed: &[(u8, u8)]| {
            let translator = init_registry().get(ContainerType::Crafting).unwrap();
            let mut inventory = Inventory::new(3, 10, Some(ContainerType::Crafting));
            inventory.state_ids_mut().current = 8;
            let holder = InventoryHolderRef::Container(Arc::new(InventoryHolder::new(inventory, translator)));
            session.player_inventory_mut().set_item(9, GeyserItemStack::new(PLANKS, 1));
            session.player_inventory_mut().set_item(10, GeyserItemStack::new(PLANKS, 5));
            let result = CraftResultItem { item: ItemData { count: 1, ..ItemData::AIR }, identifier: None };
            let mut actions = vec![
                ItemStackRequestAction::CraftRecipeAuto {
                    recipe_network_id: recipe as u32,
                    craft: AutoCraft { number_of_requested_crafts: times, times_crafted: times, ingredients: vec![] },
                },
                ItemStackRequestAction::CraftResultsDeprecated { result_items: vec![result], times_crafted: times },
            ];
            actions.extend(
                consumed
                    .iter()
                    .map(|&(number, count)| ItemStackRequestAction::Consume { count, source: slot(Main, number) }),
            );
            actions.push(ItemStackRequestAction::Take {
                count: times,
                source: slot(CreatedOutput, 50),
                destination: slot(Main, 20),
            });
            let request = ItemStackRequest::new(1, actions);
            session.sent_java_packets.lock().clear();
            let outcome = session.translate_request(&holder, &request);
            let sent = std::mem::take(&mut *session.sent_java_packets.lock());
            let left = [9, 10].map(|slot| session.player_inventory().read().get_item(slot).amount());
            let grid = (0..10).map(|slot| holder.item(&session, slot).amount()).collect::<Vec<_>>();
            let state = holder.with_inventory_mut(&session, |inventory| *inventory.state_ids_mut());
            (outcome, sent, left, grid, state)
        };
        let game = MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap();
        let place_id = game.get_serverbound_id::<ServerboundPlaceRecipePacket>().unwrap();
        let placed = |bytes: &[u8]| {
            ServerboundPlaceRecipePacket::deserialize(&mut bytes::Bytes::copy_from_slice(bytes)).unwrap()
        };

        for (times, consumed, left) in [(1, &[(9, 1), (10, 1)][..], [0, 4]), (2, &[(9, 1), (10, 1), (10, 2)], [0, 2])] {
            let (outcome, sent, now, grid, state) = craft(OF_SERVER, times, consumed);
            // The slots of the grid, and those that the planks came from
            assert_eq!(outcome, Ok([1, 4, 10, 11].into()));
            assert_eq!((now, grid), (left, vec![0; 10]));
            let [(place, bytes), (click, clicked)] = &*sent else { panic!("{sent:?}") };
            assert_eq!((*place, *click), (place_id, ServerboundContainerClickPacket::PACKET_ID));
            let packet = placed(bytes);
            assert_eq!((packet.container_id, packet.recipe, packet.use_max_items), (3, 777, times > 1));
            // Window, state, slot, button and kind of the click, then all slots that were filled without one
            assert_eq!(clicked[..7], [3, 9, 0, 0, 0, 1, 4]);
            assert_eq!(state.next, 9);
        }

        // The server doesn't know this one, so its grid is filled with clicks
        let (outcome, sent, now, grid, _) = craft(LEARNED, 1, &[(9, 1), (10, 1)]);
        assert_eq!(outcome, Ok([1, 4, 10, 11].into()));
        assert_eq!((now, grid), ([0, 4], vec![0; 10]));
        assert!(sent.len() > 3 && sent.iter().all(|(id, _)| *id == ServerboundContainerClickPacket::PACKET_ID));
        let (_, last) = sent.last().unwrap();
        assert_eq!(last[2..7], [0, 0, 0, 1, 2], "only the grid changes: {last:?}");

        // Nothing was crafted
        let nothing = [ItemStackRequestAction::CraftRecipeAuto {
            recipe_network_id: OF_SERVER as u32,
            craft: AutoCraft { number_of_requested_crafts: 1, times_crafted: 1, ingredients: vec![] },
        }];
        assert_eq!(clicks_of(&session, &nothing), (Err(Rejected::Invalid), 0));
    }

    /// What becomes of the actions in the player's own window, and how many packets the server gets
    fn clicks_of(session: &GeyserSession, actions: &[ItemStackRequestAction]) -> (Outcome, usize) {
        session.sent_java_packets.lock().clear();
        let outcome =
            session.translate_request(&InventoryHolderRef::Player, &ItemStackRequest::new(1, actions.to_vec()));
        (outcome, session.sent_java_packets.lock().len())
    }

    #[tokio::test]
    async fn a_tick_has_a_limited_number_of_clicks() {
        let session = session_with(&[(9, 64)]).await;
        let drop = |count| ItemStackRequestAction::Drop {
            count,
            source: slot(ContainerSlotType::Inventory, 9),
            randomly: false,
        };
        session.inventory_state().clicks_left.store(4, Ordering::Release);
        assert_eq!(clicks(&session, drop(3)), Ok(3));
        assert_eq!(clicks(&session, drop(3)), Err(Rejected::Invalid));
        assert_eq!(session.player_inventory().read().get_item(9).amount(), 61);
        session.inventory_state().refill_clicks();
        assert_eq!(clicks(&session, drop(3)), Ok(3));
    }

    /// Brittle ice is air for clients before 26.70. Java counts it all the same, and refers to it by its net id.
    #[tokio::test]
    async fn an_item_that_is_air_for_the_client_has_a_net_id() {
        for (protocol, is_air) in [(2225, true), (2259, false)] {
            let session = GeyserSession::for_test().await;
            session.upstream().write().set_protocol_version(protocol);
            let id = session.item_mappings().get_by_identifier("minecraft:brittle_ice").unwrap().java_id;
            let mut ice = GeyserItemStack::new(id, 3);
            ice.set_net_id(7);
            let shown = session.item_data(&ice);
            assert_eq!(shown.is_air(), is_air, "{protocol}");
            assert_eq!((shown.count, shown.using_net_id, shown.net_id), (3, true, 7), "{protocol}");
            if is_air {
                assert_eq!(shown, ItemData { using_net_id: true, net_id: 7, ..ItemData::new(0, 3, 0) });
            }
            // Nothing at all still has none
            assert_eq!(session.item_data(&GeyserItemStack::EMPTY), ItemData::AIR);
        }
    }

    #[tokio::test]
    async fn a_loaded_crossbow_ends_its_use() {
        use geyserite_protocol_java::packets::serverbound::ServerboundPlayerActionPacket;
        let session = session_with(&[]).await;
        let id = |name| session.item_mappings().get_by_identifier(name).unwrap().java_id;
        let crossbow = |loaded| {
            let mut item = GeyserItemStack::new(id("minecraft:crossbow"), 1);
            if loaded {
                let arrow = geyserite_protocol_java::data::ItemStackTemplate {
                    item_id: id("minecraft:arrow"),
                    count: 1,
                    data_components: Default::default(),
                };
                item.components_mut()
                    .put(DataComponentType::ChargedProjectiles, DataComponentValue::ItemStackList(vec![arrow]));
            }
            item
        };
        let is_used = || session.player_entity().base().get_flag(EntityFlag::UsingItem);
        let released = || {
            let packets = std::mem::take(&mut *session.sent_java_packets.lock());
            packets.iter().filter(|(id, _)| *id == ServerboundPlayerActionPacket::PACKET_ID).count()
        };

        session.player_entity().base().set_flag(EntityFlag::UsingItem, true);
        session.set_player_inventory_item(36, crossbow(false));
        assert!(is_used());
        // Another slot than the held one
        session.set_player_inventory_item(37, crossbow(true));
        assert!(is_used());
        assert_eq!(released(), 0);
        session.set_player_inventory_item(36, crossbow(true));
        assert!(!is_used());
        assert_eq!(released(), 1);
    }

    #[test]
    fn a_bundle_id_is_added_to_the_other_tags() {
        let name = nbtx::Value::String("a".to_string());
        let nbt =
            crate::translator::item::item_nbt_bytes(nbtx::Value::Compound(HashMap::from([("Name".to_string(), name)])));
        for (before, tags) in [(nbt.as_slice(), 2), (&[], 1)] {
            let after = with_bundle_id(before, 7);
            let Ok(nbtx::Value::Compound(tag)) = nbtx::from_le_bytes::<nbtx::Value, _>(&mut after.as_slice()) else {
                panic!("not a compound");
            };
            assert_eq!(tag.len(), tags);
            assert_eq!(tag.get("bundle_id"), Some(&nbtx::Value::Int(7)));
        }
    }

    /// A compass that points to a lodestone
    fn compass(session: &GeyserSession, x: i32) -> ItemStackJava {
        let mapping = session.item_mappings().get_by_identifier("minecraft:compass").unwrap();
        let target = GlobalPos { dimension: "minecraft:overworld".to_string(), x, y: 64, z: 0 };
        let tracker = LodestoneTracker { target: Some(target), tracked: true };
        let mut data_components = DataComponents::new();
        let tracker = DataComponentValue::LodestoneTracker(Box::new(tracker));
        data_components.put(DataComponentType::LodestoneTracker, tracker);
        ItemStackJava { item_id: mapping.java_id, count: 1, data_components }
    }

    fn set_content(session: &GeyserSession, container_id: i32, items: Vec<ItemStackJava>) {
        let carried_item = ItemStackJava::empty();
        let packet = ClientboundContainerSetContentPacket { container_id, state_id: 1, items, carried_item };
        JavaContainerSetContentTranslator.translate(session, packet);
    }

    fn lodestones(session: &GeyserSession) -> usize {
        session.lodestone_cache().read().len()
    }

    #[tokio::test]
    async fn lodestones_last_as_long_as_their_compasses() {
        crate::registry::Registries::load();
        let mut session = GeyserSession::for_test().await;
        session.set_inventory_translators(init_registry());
        let session = Arc::new(session);
        session.set_self_ref(&session);
        session.set_upstream_initialized(true);
        // The window needs a place for its chest
        session.chunk_cache().write().add_empty_chunk(0, 0);
        session.player_entity().set_position(&session, Vec3f::new(8.5, 64.0, 8.5));
        let open_chest = |container_id| {
            let title = r#""Menu""#.to_string();
            // Three rows
            let packet = ClientboundOpenScreenPacket { container_id, container_type: 2, title };
            JavaOpenScreenTranslator.translate(&session, packet);
            session.current_inventory().unwrap().bedrock_id()
        };
        let tracking_id = |x| session.lodestone_cache().write().store(x, 64, 0, "minecraft:overworld");

        let window = open_chest(1);
        session.set_player_inventory_item(36, session.item_from_java(&compass(&session, 9)));
        let mut items: Vec<_> = (0..5).map(|x| compass(&session, x)).collect();
        items.resize_with(27 + 27, ItemStackJava::empty);
        items.push(compass(&session, 9));
        set_content(&session, 1, items.clone());
        assert_eq!(lodestones(&session), 6);
        let id = tracking_id(3);

        // The next page of a menu, which has one of them in another slot, is the same window
        assert_eq!(open_chest(2), window);
        assert_eq!(session.current_inventory().unwrap().java_id(), 2);
        let page = vec![ItemStackJava::empty(), compass(&session, 3)];
        set_content(&session, 2, page);
        assert_eq!((lodestones(&session), tracking_id(3)), (2, id));

        // Dead players lose the window without closing it, then get their inventory
        session.set_current_inventory(None);
        let mut items = vec![ItemStackJava::empty(); 36];
        items.push(compass(&session, 9));
        set_content(&session, 0, items);
        assert_eq!(lodestones(&session), 1);
    }

    #[tokio::test]
    async fn a_compass_moved_in_creative_mode_has_one_lodestone() {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        session.set_game_mode(CREATIVE);
        session.set_player_inventory_item(36, session.item_from_java(&compass(&session, 9)));
        let hotbar = |slot: usize| {
            let net_id = session.player_inventory().read().get_item(36 + slot).net_id();
            ItemStackRequestSlotData::new(ContainerSlotType::Hotbar, slot as u8, net_id)
        };
        for slot in 0..4 {
            let (source, destination) = (hotbar(slot), hotbar(slot + 1));
            let action = ItemStackRequestAction::Place { count: 1, source, destination };
            let request = ItemStackRequest::new(1, vec![action]);
            session.translate_requests(&InventoryHolderRef::Player, &[request]);
        }
        assert!(!session.player_inventory().read().get_item(40).is_empty());
        assert_eq!(lodestones(&session), 1);
    }

    #[tokio::test]
    async fn an_item_with_lost_components_stays_in_creative_mode() {
        let session = GeyserSession::for_test().await;
        session.set_game_mode(CREATIVE);
        let lore = |text: &str| DataComponentValue::StringList(vec![format!("\"{}\"", text.repeat(20))]);
        let sword = |text| {
            let id = session.item_mappings().get_by_identifier("minecraft:iron_sword").unwrap().java_id;
            let mut components = DataComponents::new();
            components.put(DataComponentType::Lore, lore(text));
            GeyserItemStack::with_data_components(id, 1, components)
        };
        let hotbar = |slot: usize| {
            let net_id = session.player_inventory().read().get_item(36 + slot).net_id();
            ItemStackRequestSlotData::new(ContainerSlotType::Hotbar, slot as u8, net_id)
        };
        let told_server = |action| {
            session.sent_java_packets.lock().clear();
            session.translate_requests(&InventoryHolderRef::Player, &[ItemStackRequest::new(1, vec![action])]);
            let packets = std::mem::take(&mut *session.sent_java_packets.lock());
            packets.iter().filter(|(id, _)| *id == ServerboundSetCreativeModeSlotPacket::PACKET_ID).count()
        };
        let place =
            |from, to| ItemStackRequestAction::Place { count: 1, source: hotbar(from), destination: hotbar(to) };
        let swap = |from, to| ItemStackRequestAction::Swap { source: hotbar(from), destination: hotbar(to) };
        let drop_first = || ItemStackRequestAction::Drop { count: 1, source: hotbar(0), randomly: false };

        session.set_player_inventory_item(36, sword("a line that is lost").with_lost_components());
        session.set_player_inventory_item(38, sword("another line"));
        for action in [place(0, 1), place(0, 0), swap(0, 2), swap(2, 0), swap(0, 0), drop_first()] {
            assert_eq!(told_server(action), 0);
            assert!(session.player_inventory().read().get_item(36).has_lost_components());
        }
        // Everything else goes on, and it can be thrown away on purpose
        assert_eq!(told_server(place(2, 1)), 2);
        assert_eq!(told_server(ItemStackRequestAction::Destroy { count: 1, source: hotbar(0) }), 1);
        assert!(session.player_inventory().read().get_item(36).is_empty());
    }

    #[tokio::test]
    async fn an_item_without_a_stack_size_does_not_stack() {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let stone = session.item_mappings().get_by_identifier("minecraft:stone").unwrap().java_id;
        assert_eq!(session.max_stack_size(&GeyserItemStack::new(stone, 1)), 64);
        let mut removed = DataComponents::new();
        removed.mark_removed(DataComponentType::MaxStackSize);
        let item = GeyserItemStack::with_data_components(stone, 1, removed);
        assert_eq!(session.max_stack_size(&item), 1);
    }

    /// The client keeps showing the old item of a slot whose net id stays the same
    #[tokio::test]
    async fn another_custom_item_gets_another_net_id() {
        let file = serde_json::json!({
            "format_version": 1,
            "items": {
                "minecraft:stick": [
                    { "name": "wand", "custom_model_data": 1 },
                    { "name": "staff", "custom_model_data": 10 }
                ]
            }
        });
        let mut session = GeyserSession::for_test().await;
        let protocol = crate::registry::DEFAULT_BEDROCK_PROTOCOL;
        session.set_item_mappings(mappings_with(&[file], protocol));
        let stick = session.item_mappings().get_by_identifier("minecraft:stick").unwrap().java_id;
        let put = |amount, model: f32| {
            let mut components = DataComponents::new();
            let data = CustomModelData { floats: vec![model], ..Default::default() };
            let data = DataComponentValue::CustomModelData(Box::new(data));
            components.put(DataComponentType::CustomModelData, data);
            let item = GeyserItemStack::with_data_components(stick, amount, components);
            session.set_player_inventory_item(36, item);
            session.player_inventory().read().get_item(36).net_id()
        };
        let wand = put(1, 1.0);
        assert_eq!(put(2, 5.0), wand);
        assert_ne!(put(2, 10.0), wand);
    }
}
