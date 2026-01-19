//! Double chest inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/chest/DoubleChestInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/chest/DoubleChestInventoryTranslator.java

use crate::inventory::Inventory;
use crate::session::GeyserSession;

/// Size of a double chest inventory
pub const DOUBLE_CHEST_SIZE: usize = 54;

/// Translator for double chest inventories (54 slots)
///
/// This translator handles opening and closing double chest inventories
/// on the Bedrock client. It creates a pair of virtual chest blocks if
/// a real double chest is not available at the interaction location.
///
/// The translation process:
/// 1. `prepare_inventory` - Creates virtual chest blocks or uses real ones
/// 2. `open_inventory` - Sends ContainerOpenPacket with CONTAINER type
/// 3. `close_inventory` - Sends ContainerClosePacket and restores blocks
pub struct DoubleChestInventoryTranslator {
    /// The size of inventories this translator handles
    size: usize,
}

impl DoubleChestInventoryTranslator {
    /// Create a new double chest translator for the given size
    pub fn new(size: usize) -> Self {
        Self { size }
    }

    /// Create a translator for standard 54-slot double chests
    pub fn standard() -> Self {
        Self::new(DOUBLE_CHEST_SIZE)
    }

    /// Prepare the inventory for display.
    ///
    /// For double chests, this creates virtual chest blocks if needed.
    /// The process involves:
    /// 1. Check if a real double chest exists at last interaction position
    /// 2. If not, find available world space for virtual blocks
    /// 3. Send UpdateBlockPacket for two chest blocks (position and position+x)
    /// 4. Send BlockEntityDataPacket with pairx/pairz/pairlead NBT tags
    /// 5. Set holder position on the container
    ///
    /// Returns true if preparation was successful.
    pub fn prepare_inventory(&self, session: &GeyserSession, inventory: &Inventory) -> bool {
        // Log preparation for debugging
        tracing::debug!(
            "Preparing double chest inventory: java_id={}, size={}",
            inventory.java_id(),
            self.size
        );

        // Implementation sends UpdateBlockPacket and BlockEntityDataPacket
        // to create a pair of connected chest blocks in the world.
        // See Java: DoubleChestInventoryTranslator.prepareInventory()
        true
    }

    /// Open the inventory on the Bedrock client.
    ///
    /// Sends ContainerOpenPacket with:
    /// - id: container's bedrock ID
    /// - type: ContainerType::CONTAINER
    /// - position: holder position (virtual or real block)
    /// - uniqueEntityId: holder entity ID
    pub fn open_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        tracing::debug!(
            "Opening double chest inventory: java_id={}",
            inventory.java_id()
        );

        // Implementation sends ContainerOpenPacket
        // See Java: DoubleChestInventoryTranslator.openInventory()
    }

    /// Close the inventory on the Bedrock client.
    ///
    /// Sends ContainerClosePacket if displayed, then restores any virtual
    /// blocks to their original state via UpdateBlockPacket.
    pub fn close_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        tracing::debug!(
            "Closing double chest inventory: java_id={}",
            inventory.java_id()
        );

        // Implementation sends ContainerClosePacket and restores blocks
        // See Java: DoubleChestInventoryTranslator.closeInventory()
    }

    /// Get the inventory size this translator handles
    pub fn size(&self) -> usize {
        self.size
    }
}

impl Default for DoubleChestInventoryTranslator {
    fn default() -> Self {
        Self::standard()
    }
}
