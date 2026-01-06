//! Java inventory packet translators
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory
//!
//! These translators handle inventory-related packets from the Java server:
//! - Opening container screens
//! - Setting container contents
//! - Updating individual slots
//! - Closing containers

pub mod container_close;
pub mod container_set_content;
pub mod container_set_data;
pub mod container_set_slot;
pub mod merchant_offers;
pub mod mount_screen_open;
pub mod open_book;
pub mod open_screen;
pub mod set_cursor_item;
pub mod set_player_inventory;

// Re-exports
pub use container_close::{ClientboundContainerClosePacket, JavaContainerCloseTranslator};
pub use container_set_content::{
    ClientboundContainerSetContentPacket, JavaContainerSetContentTranslator, JavaItemStack,
};
pub use container_set_data::{
    container_properties, ClientboundContainerSetDataPacket, JavaContainerSetDataTranslator,
};
pub use container_set_slot::{ClientboundContainerSetSlotPacket, JavaContainerSetSlotTranslator};
pub use merchant_offers::{
    ClientboundMerchantOffersPacket, JavaMerchantOffersTranslator, TradeItemStack, VillagerItemCost,
    VillagerTrade,
};
pub use open_book::{ClientboundOpenBookPacket, Hand, JavaOpenBookTranslator};
pub use open_screen::{ClientboundOpenScreenPacket, JavaOpenScreenTranslator};
pub use set_cursor_item::{
    ClientboundSetCursorItemPacket, CursorItemStack, JavaSetCursorItemTranslator,
};
pub use set_player_inventory::{
    ClientboundSetPlayerInventoryPacket, InventoryItemStack, JavaSetPlayerInventoryTranslator,
};
pub use mount_screen_open::{
    ClientboundMountScreenOpenPacket, JavaMountScreenOpenTranslator, HORSE_ARMORS, NAUTILUS_ARMORS,
};
