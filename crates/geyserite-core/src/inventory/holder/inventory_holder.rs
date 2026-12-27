//! An inventory together with how it is shown
//!
//! Ported from: org/geysermc/geyser/inventory/InventoryHolder.java
//! Ported from: org/geysermc/geyser/inventory/Container.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/InventoryHolder.java

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;

use parking_lot::{RwLock, RwLockReadGuard, RwLockWriteGuard};

use crate::inventory::{BedrockContainerSlot, ContainerSlotType, GeyserItemStack, Inventory};
use crate::session::GeyserSession;
use crate::translator::inventory::{
    InventoryTranslator, PlayerInventoryTranslator, SlotTranslator, WindowSlot,
};

/// A container that the server opened.
///
/// Its lock is only held for as long as it takes to look something up: translators and the
/// session are free to call back into it.
pub struct InventoryHolder {
    inventory: RwLock<Inventory>,
    translator: Arc<dyn InventoryTranslator>,
    /// Set while another inventory has to close first, or until the client is ready for the
    /// block of a virtual inventory
    pending: AtomicBool,
    /// How often a virtual inventory was tried to be opened
    /// (https://github.com/GeyserMC/Geyser/issues/5426)
    container_open_attempts: AtomicI32,
}

impl InventoryHolder {
    pub fn new(inventory: Inventory, translator: Arc<dyn InventoryTranslator>) -> Self {
        Self {
            inventory: RwLock::new(inventory),
            translator,
            pending: AtomicBool::new(false),
            container_open_attempts: AtomicI32::new(0),
        }
    }

    pub fn inventory(&self) -> RwLockReadGuard<'_, Inventory> {
        self.inventory.read()
    }

    pub fn inventory_mut(&self) -> RwLockWriteGuard<'_, Inventory> {
        self.inventory.write()
    }

    pub fn translator(&self) -> &Arc<dyn InventoryTranslator> {
        &self.translator
    }

    pub fn java_id(&self) -> i32 {
        self.inventory().java_id()
    }

    pub fn bedrock_id(&self) -> i32 {
        self.inventory().bedrock_id()
    }

    /// The item in a slot of the window, which includes those of the player
    pub fn item(&self, session: &GeyserSession, slot: i32) -> GeyserItemStack {
        match self.translator.window_slot(slot) {
            Some(WindowSlot::Own(slot)) => self.inventory().get_item(slot).clone(),
            Some(WindowSlot::Player(slot)) => {
                session.player_inventory().read().get_item(slot).clone()
            }
            None => GeyserItemStack::EMPTY,
        }
    }

    pub fn set_item(&self, session: &GeyserSession, window_slot: i32, mut item: GeyserItemStack) {
        match self.translator.window_slot(window_slot) {
            Some(WindowSlot::Own(slot)) => {
                if self.translator.has_net_ids(window_slot) {
                    let old = self.inventory().get_item(slot).clone();
                    session.track_item(&old, &mut item);
                }
                self.inventory_mut().set_item(slot, item);
            }
            Some(WindowSlot::Player(slot)) => session.set_player_inventory_item(slot, item),
            None => tracing::debug!("Tried to set an item out of bounds (slot was {window_slot})"),
        }
    }

    pub fn update_property(&self, session: &GeyserSession, property: i32, value: i32) {
        self.translator.update_property(session, self, property, value);
    }

    pub fn is_pending(&self) -> bool {
        self.pending.load(Ordering::Acquire)
    }

    /// Counts an attempt to open the inventory again, unless there were too many
    pub fn try_open_again(&self) -> bool {
        const MAX_ATTEMPTS: i32 = 7;
        self.container_open_attempts.fetch_add(1, Ordering::AcqRel) < MAX_ATTEMPTS
    }

    /// Takes the place of an inventory of the same kind that is shown already
    pub fn inherit_from(&self, existing: &InventoryHolder) {
        self.pending.store(existing.is_pending(), Ordering::Release);
        let existing = existing.inventory();
        let mut inventory = self.inventory_mut();
        inventory.set_bedrock_id(existing.bedrock_id());
        inventory.set_displayed(existing.is_displayed());
        inventory.set_holder_position(existing.holder_position());
        inventory.set_holder_id(existing.holder_id());
    }
}

/// The inventory a packet is about: the player's own, or the container that is open
#[derive(Clone)]
pub enum InventoryHolderRef {
    Player,
    Container(Arc<InventoryHolder>),
}

impl InventoryHolderRef {
    pub fn slots(&self) -> &dyn SlotTranslator {
        match self {
            Self::Player => &PlayerInventoryTranslator,
            Self::Container(holder) => &**holder.translator(),
        }
    }

    pub fn container(&self) -> Option<&Arc<InventoryHolder>> {
        match self {
            Self::Player => None,
            Self::Container(holder) => Some(holder),
        }
    }

    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Player, Self::Player) => true,
            (Self::Container(a), Self::Container(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// Looks something up in the inventory itself, which lacks the player's slots of a window
    pub fn with_inventory<R>(&self, session: &GeyserSession, look: impl FnOnce(&Inventory) -> R) -> R {
        match self {
            Self::Player => look(session.player_inventory().read().inventory()),
            Self::Container(holder) => look(&holder.inventory()),
        }
    }

    pub fn with_inventory_mut<R>(
        &self,
        session: &GeyserSession,
        change: impl FnOnce(&mut Inventory) -> R,
    ) -> R {
        match self {
            Self::Player => change(session.player_inventory_mut().inventory_mut()),
            Self::Container(holder) => change(&mut holder.inventory_mut()),
        }
    }

    pub fn java_id(&self) -> i32 {
        self.container().map_or(0, |holder| holder.java_id())
    }

    pub fn bedrock_id(&self) -> i32 {
        self.container().map_or(0, |holder| holder.bedrock_id())
    }

    /// All slots, including those of the player
    pub fn size(&self) -> i32 {
        self.slots().window_size()
    }

    pub fn item(&self, session: &GeyserSession, slot: i32) -> GeyserItemStack {
        match self {
            Self::Player => session.player_inventory().read().get_item(slot as usize).clone(),
            Self::Container(holder) => holder.item(session, slot),
        }
    }

    pub fn items(&self, session: &GeyserSession) -> Vec<GeyserItemStack> {
        (0..self.size()).map(|slot| self.item(session, slot)).collect()
    }

    pub fn set_item(&self, session: &GeyserSession, slot: i32, item: GeyserItemStack) {
        match self {
            Self::Player => session.set_player_inventory_item(slot as usize, item),
            Self::Container(holder) => holder.set_item(session, slot, item),
        }
    }

    pub fn update_slot(&self, session: &GeyserSession, slot: i32) {
        match self {
            Self::Player => PlayerInventoryTranslator.update_slot(session, slot),
            Self::Container(holder) => holder.translator().update_slot(session, holder, slot),
        }
    }

    pub fn update_inventory(&self, session: &GeyserSession) {
        match self {
            Self::Player => PlayerInventoryTranslator.update_inventory(session),
            Self::Container(holder) => holder.translator().update_inventory(session, holder),
        }
    }

    /// Where the client sees a slot
    pub fn bedrock_container_slot(&self, slot: i32) -> BedrockContainerSlot {
        let mut shown = self.slots().java_slot_to_bedrock_container(slot);
        if shown.container == ContainerSlotType::LevelEntity
            && self.container().is_some_and(|holder| holder.inventory().is_barrel())
        {
            // The only difference between a chest and a barrel
            shown.container = ContainerSlotType::Barrel;
        }
        shown
    }

    pub fn is_smithing(&self) -> bool {
        self.container().is_some_and(|holder| holder.translator().is_smithing())
    }

    // Opening and closing

    pub fn is_pending(&self, session: &GeyserSession) -> bool {
        match self {
            Self::Player => session.player_inventory().read().is_pending(),
            Self::Container(holder) => holder.is_pending(),
        }
    }

    pub fn set_pending(&self, session: &GeyserSession, pending: bool) {
        match self {
            Self::Player => session.player_inventory_mut().set_pending(pending),
            Self::Container(holder) => holder.pending.store(pending, Ordering::Release),
        }
    }

    pub fn is_displayed(&self, session: &GeyserSession) -> bool {
        self.with_inventory(session, Inventory::is_displayed)
    }

    /// Shows what the inventory needs before it can be opened. Returns false if that failed.
    pub fn prepare(&self, session: &GeyserSession) -> bool {
        self.container().is_none_or(|holder| holder.translator().prepare_inventory(session, holder))
    }

    pub fn requires_opening_delay(&self) -> bool {
        self.container()
            .is_some_and(|holder| holder.translator().requires_opening_delay(&holder.inventory()))
    }

    pub fn open(&self, session: &GeyserSession) {
        match self {
            Self::Player => PlayerInventoryTranslator.open(session),
            Self::Container(holder) => holder.translator().open_inventory(session, holder),
        }
        self.set_pending(session, false);
        self.with_inventory_mut(session, |inventory| inventory.set_displayed(true));
    }

    pub fn close(&self, session: &GeyserSession, force: bool) {
        match self {
            Self::Player => {
                PlayerInventoryTranslator.close(session, force);
                self.with_inventory_mut(session, |inventory| inventory.set_displayed(false));
            }
            Self::Container(holder) => holder.translator().close_inventory(session, holder, force),
        }
        session.cancel_container_output_check();
    }
}
