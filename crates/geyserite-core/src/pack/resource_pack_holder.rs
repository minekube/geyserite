//! Resource pack holder
//!
//! Ported from: org/geysermc/geyser/pack/ResourcePackHolder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/ResourcePackHolder.java

use crate::pack::option::OptionHolder;
use crate::pack::GeyserResourcePack;
use uuid::Uuid;

/// Holds a resource pack along with its options
pub struct ResourcePackHolder {
    pack: GeyserResourcePack,
    option_holder: OptionHolder,
}

impl ResourcePackHolder {
    /// Creates a new ResourcePackHolder with the given pack and options
    pub fn new(pack: GeyserResourcePack, option_holder: OptionHolder) -> Self {
        Self {
            pack,
            option_holder,
        }
    }

    /// Creates a ResourcePackHolder with normal priority
    pub fn of(pack: GeyserResourcePack) -> Self {
        // TODO: Use PriorityOption::NORMAL when available
        Self::new(pack, OptionHolder::new())
    }

    // TODO: Implement with_pack and with_option_holder when Clone is available for both types

    /// Returns the pack's UUID
    pub fn uuid(&self) -> Uuid {
        self.pack.uuid()
    }

    /// Returns the pack
    pub fn pack(&self) -> &GeyserResourcePack {
        &self.pack
    }

    /// Returns the option holder
    pub fn option_holder(&self) -> &OptionHolder {
        &self.option_holder
    }

    /// Returns a mutable reference to the option holder
    pub fn option_holder_mut(&mut self) -> &mut OptionHolder {
        &mut self.option_holder
    }
}
