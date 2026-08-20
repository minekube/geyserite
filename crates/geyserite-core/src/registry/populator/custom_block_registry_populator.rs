//! Custom block registry populator
//!
//! Ported from: org/geysermc/geyser/registry/populator/CustomBlockRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/CustomBlockRegistryPopulator.java
//!
//! # Implementation Status: declared, compiled, exported - but never called (audited, not fixed)
//!
//! This populator handles custom block registration through multiple stages:
//!
//! 1. **DEFINITION** - Fires `GeyserDefineCustomBlocksEvent` for extensions to register blocks
//! 2. **VANILLA_REGISTRATION** - Registers custom skull blocks and mappings-defined overrides
//! 3. **NON_VANILLA_REGISTRATION** - Registers non-vanilla block state overrides (modded blocks)
//! 4. **CUSTOM_REGISTRATION** - Finalizes registration in `BlockRegistries.CUSTOM_BLOCKS`
//!
//! In real Java Geyser, `BlockRegistries.populate()` (`BlockRegistries.java:139-152`) calls
//! `CustomSkullRegistryPopulator.populate()`, then interleaves
//! `CustomBlockRegistryPopulator.populate(stage)` between the `BlockRegistryPopulator` stages for
//! all four `Stage`s above. In this Rust port, `BlockRegistryPopulator::load_all()`
//! (`registry::populator::block`, called from `registries.rs::load()`) only runs its own 4
//! stages (`PreInit`/`InitJava`/`InitBedrock`/`PostInit`) and never calls
//! `CustomBlockRegistryPopulator::populate()` at any point - this is a real, currently-unfixed
//! gap (custom blocks defined by extensions are never sent to Bedrock clients), not a duplicate.
//!
//! ## Corrected dependency assessment
//!
//! An earlier version of this doc comment claimed this "requires the full custom block API and
//! extension system to be ported first" - that's now stale. Re-checked while auditing this file:
//! most of the named dependencies already exist and are wired elsewhere in this workspace:
//! - `CustomBlockData`/`CustomBlockState` types: `block::custom::data`,
//!   `registry::mappings::custom_block_state`, `registry::mappings::custom_block_state_builder`.
//! - `GeyserDefineCustomBlocksEvent`: `event::lifecycle::define_custom_blocks`, wired into the
//!   real event bus (`event::mod`, `event::lifecycle::mod`).
//! - Block registries (`CustomBlockRegistries`-equivalent storage) and NBT types both exist
//!   generally in this workspace (used extensively elsewhere for vanilla block registration).
//!
//! What's still genuinely missing, and is the real blocker, is the ~600-line
//! `CustomBlockRegistryPopulator.populate(Stage)` orchestration logic itself: converting
//! extension-registered `CustomBlockData` into Bedrock block-palette NBT entries per stage,
//! handling non-vanilla Java blockstate overrides, and the vanilla-mapping-driven custom skull
//! wiring. That is real, substantial, not-yet-ported logic - not a wiring gap this pass could
//! close safely. Left declared and uncalled rather than force-wired with a stub call site (which
//! would produce zero behavioral difference right now and could misleadingly read as "audited,
//! wired, done" when the actual feature - custom blocks reaching Bedrock clients - is still
//! entirely absent). `pub fn populate(_: Stage)` below remains a documented, intentional no-op
//! per this repo's stub-documentation convention.

/// Populates the custom block registry with custom block definitions
///
/// This populator is called during registry initialization to set up custom blocks
/// that can be sent to Bedrock clients. Custom blocks allow Java servers to define
/// blocks that don't exist in vanilla Bedrock.
pub struct CustomBlockRegistryPopulator;

/// Population stages for custom block registration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Initial block definition from extensions
    Definition,
    /// Registration of vanilla custom blocks (skulls, mapping overrides)
    VanillaRegistration,
    /// Registration of non-vanilla block state overrides
    NonVanillaRegistration,
    /// Final registration to block registries
    CustomRegistration,
}

impl CustomBlockRegistryPopulator {
    /// Populates the custom block registry for the given stage.
    ///
    /// This is a no-op until the custom block API and extension system are ported.
    /// The Java implementation fires events, processes mappings, and generates
    /// NBT data for Bedrock block definitions.
    pub fn populate(_: Stage) {
        // Custom block population requires:
        // 1. CustomBlockData/CustomBlockState API types
        // 2. GeyserDefineCustomBlocksEvent and event firing
        // 3. MappingsConfigReader for JSON block mappings
        // 4. NBT generation for Bedrock block components
        // 5. BlockRegistries for storing custom block data
        //
        // See Java implementation for the full NBT component conversion logic.
    }
}
