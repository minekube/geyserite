//! Merchant container for villager trading
//!
//! Ported from: org/geysermc/geyser/inventory/MerchantContainer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/MerchantContainer.java

use crate::inventory::{Container, GeyserItemStack};
use crate::session::GeyserSession;

/// Merchant container for villager trading
///
/// Handles villager/wandering trader trading interfaces.
pub struct MerchantContainer {
    /// Base container
    base: Container,

    /// The villager entity
    villager: Option<Entity>,

    /// The available trades
    villager_trades: Option<Vec<VillagerTrade>>,

    /// Pending merchant offers packet
    pending_offers_packet: Option<ClientboundMerchantOffersPacket>,

    /// Total trade experience gained
    trade_experience: i32,
}

impl MerchantContainer {
    /// Creates a new merchant container
    ///
    /// # Arguments
    /// * `session` - The Geyser session
    /// * `title` - The container title
    /// * `id` - The container ID
    /// * `size` - The container size
    /// * `container_type` - The container type
    pub fn new(
        session: &GeyserSession,
        title: String,
        id: i32,
        size: i32,
        container_type: ContainerType,
    ) -> Self {
        Self {
            base: Container::new(session, title, id, size, container_type),
            villager: None,
            villager_trades: None,
            pending_offers_packet: None,
            trade_experience: 0,
        }
    }

    /// Gets the villager entity
    pub fn villager(&self) -> Option<&Entity> {
        self.villager.as_ref()
    }

    /// Sets the villager entity
    pub fn set_villager(&mut self, villager: Entity) {
        self.villager = Some(villager);
    }

    /// Sets the villager trades
    pub fn set_villager_trades(&mut self, trades: Vec<VillagerTrade>) {
        self.villager_trades = Some(trades);
    }

    /// Gets the pending offers packet
    pub fn pending_offers_packet(&self) -> Option<&ClientboundMerchantOffersPacket> {
        self.pending_offers_packet.as_ref()
    }

    /// Sets the pending offers packet
    pub fn set_pending_offers_packet(&mut self, packet: ClientboundMerchantOffersPacket) {
        self.pending_offers_packet = Some(packet);
    }

    /// Gets the trade experience
    pub fn trade_experience(&self) -> i32 {
        self.trade_experience
    }

    /// Sets the trade experience
    pub fn set_trade_experience(&mut self, experience: i32) {
        self.trade_experience = experience;
    }

    /// Handles trade selection
    ///
    /// Called when a player selects a trade from the merchant interface.
    /// Updates the result slot and increments trade experience.
    ///
    /// # Arguments
    /// * `session` - The Geyser session
    /// * `slot` - The trade slot selected
    pub fn on_trade_selected(&mut self, session: &mut GeyserSession, slot: i32) {
        if let Some(trades) = &self.villager_trades {
            if slot >= 0 && (slot as usize) < trades.len() {
                let trade = &trades[slot as usize];

                // Set the result item in slot 2
                let result_item = GeyserItemStack::from_item(trade.result());
                self.base.set_item(2, result_item, session);

                // Update trade experience
                self.trade_experience += trade.xp();

                // Update villager metadata with new experience
                if let Some(villager) = &mut self.villager {
                    // TODO: Implement metadata update
                    // villager.getDirtyMetadata().put(EntityDataTypes.TRADE_EXPERIENCE, tradeExperience);
                    // villager.updateBedrockMetadata();
                }
            }
        }
    }

    /// Gets the base container
    pub fn base(&self) -> &Container {
        &self.base
    }

    /// Gets the base container mutably
    pub fn base_mut(&mut self) -> &mut Container {
        &mut self.base
    }
}

/// Placeholder for Entity
pub struct Entity;

/// Placeholder for VillagerTrade
pub struct VillagerTrade;

impl VillagerTrade {
    pub fn result(&self) -> &Item {
        todo!("Blocked on proper VillagerTrade from geyserite-protocol-java")
    }

    pub fn xp(&self) -> i32 {
        0
    }
}

/// Placeholder for Item
pub struct Item;

/// Placeholder for ClientboundMerchantOffersPacket
pub struct ClientboundMerchantOffersPacket;

/// Placeholder for ContainerType
pub struct ContainerType;

/// Placeholder for Container
pub struct Container;

impl Container {
    pub fn new(
        _session: &GeyserSession,
        _title: String,
        _id: i32,
        _size: i32,
        _container_type: ContainerType,
    ) -> Self {
        Self
    }

    pub fn set_item(&mut self, _slot: i32, _item: GeyserItemStack, _session: &GeyserSession) {}
}
