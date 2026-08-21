//! Resource pack holder
//!
//! Ported from: org/geysermc/geyser/pack/ResourcePackHolder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/ResourcePackHolder.java

use crate::pack::option::OptionHolder;
use crate::pack::GeyserResourcePack;
use geyserite_api::pack::option::PriorityOption;
use geyserite_api::pack::ResourcePackOptionType;
use uuid::Uuid;

/// Holds a resource pack along with its options
///
/// This record-like struct holds a resource pack together with its option holder,
/// which contains pack-specific configuration like priority and subpack settings.
#[derive(Clone)]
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
    ///
    /// This matches Java's `ResourcePackHolder.of(GeyserResourcePack pack)` which
    /// creates a holder with `new OptionHolder(PriorityOption.NORMAL)`.
    pub fn of(pack: GeyserResourcePack) -> Self {
        let priority =
            PriorityOption::new(PriorityOption::NORMAL).expect("NORMAL priority is always valid");
        let option_holder = OptionHolder::with_priority(priority, ResourcePackOptionType::Priority);
        Self::new(pack, option_holder)
    }

    /// Creates a new ResourcePackHolder with a different pack, keeping the same option holder.
    ///
    /// This is equivalent to Java's Lombok `@With` generated `withPack` method.
    /// Note: Consumes self since OptionHolder cannot be cloned.
    pub fn with_pack(self, pack: GeyserResourcePack) -> Self {
        Self {
            pack,
            option_holder: self.option_holder,
        }
    }

    /// Creates a new ResourcePackHolder with a different option holder, keeping the same pack.
    ///
    /// This is equivalent to Java's Lombok `@With` generated `withOptionHolder` method.
    /// Note: Consumes self since OptionHolder cannot be cloned.
    pub fn with_option_holder(self, option_holder: OptionHolder) -> Self {
        Self {
            pack: self.pack,
            option_holder,
        }
    }

    /// Returns the pack's UUID
    pub fn uuid(&self) -> Uuid {
        self.pack.uuid()
    }

    /// Returns the resource pack (matches Java's resourcePack() method)
    pub fn resource_pack(&self) -> &GeyserResourcePack {
        &self.pack
    }

    /// Returns the pack (alias for resource_pack)
    pub fn pack(&self) -> &GeyserResourcePack {
        &self.pack
    }

    /// Returns the pack codec
    pub fn codec(&self) -> &std::sync::Arc<dyn geyserite_api::pack::PackCodec> {
        self.pack.codec()
    }

    /// Returns the pack version from the manifest header
    ///
    /// Note: Returns the internal Version type from the manifest.
    /// For API compatibility, consider using the manifest's header methods directly.
    pub fn version(&self) -> &crate::pack::geyser_resource_pack_manifest::Version {
        &self.pack.manifest().header.version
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
