//! Registry loaders - load registries from various sources
//!
//! Ported from: org/geysermc/geyser/registry/loader/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/loader
//!
//! # Removed: `block_entity_registry_loader`, `particle_types_registry_loader`,
//! # `sound_events_registry_loader`
//!
//! These three files (`BlockEntityRegistryLoader`, `ParticleTypesRegistryLoader`,
//! `SoundEventsRegistryLoader`) were confirmed dead duplicates during a registry-wiring audit
//! and deleted rather than left unwired, since each one had a real, already-correctly-wired
//! equivalent doing the identical job with no functional gap:
//!
//! - `ParticleTypesRegistryLoader` parsed `resources/mappings/particles.json` into a
//!   `HashMap<String, ParticleMapping>` that nothing ever consumed. `ParticleRegistries::load()`
//!   (`crate::registry::particle`) parses the same JSON into the real, `Lazy`-static
//!   `ParticleRegistries::particles()` registry and is called from
//!   `Registries::load_all()`/`registries.rs`.
//! - `SoundEventsRegistryLoader` parsed `resources/mappings/effects.json` into a
//!   `HashMap<String, LevelEventTranslator>` that nothing ever consumed.
//!   `EffectRegistries::load()` (`crate::registry::effect`) parses the same JSON into the real
//!   `EffectRegistries::sound_level_events()` registry and is likewise called from
//!   `registries.rs`.
//! - `BlockEntityRegistryLoader` built a `HashMap<BlockEntityType, &'static dyn
//!   BlockEntityTranslator>` from a hardcoded type list, by calling
//!   `get_block_entity_translator()` for each - but every real call site
//!   (`translator/protocol/java/block_entity_data.rs`,
//!   `translator/protocol/java/level_chunk_with_light.rs`) already calls
//!   `get_block_entity_translator()` directly, so the `HashMap` wrapper was never read by
//!   anything.
//!
//! The JSON-driven regression tests these loaders carried (specific key -> mapping assertions)
//! were ported onto the real, wired implementations (`registry::particle::tests`,
//! `registry::effect::tests`) rather than lost. `BlockEntityRegistryLoader`'s own tests only
//! re-verified `get_block_entity_translator()` doesn't panic for a hardcoded subset of types,
//! which is already implicitly covered by every call site that uses it, so nothing further was
//! ported there.
//!
//! `RegistryLoader`/`RegistryLoaders`/`load_registry` (below) remain: they are a distinct,
//! general-purpose trait (mirroring Java's `Registry`/`ListRegistry`/`RegistryLoader` base
//! classes) used as a type bound by the generic `Registry<M>`/`ListRegistry<M>` wrapper types
//! in `crate::registry::registry`/`crate::registry::list_registry`. Those generic wrappers are
//! themselves currently unused in favor of the direct `Lazy`-static pattern every concrete
//! registry in this port actually uses (see `Registry::new` in `registry.rs`, already marked
//! `#[allow(dead_code)]`) - but that is a distinct, pre-existing architectural question, not a
//! duplicate-of-already-correct-code situation like the three files above, and is out of scope
//! for this pass (not one of the three files this audit named).
//!
//! # Also noticed, also out of scope: five further undeclared files in this directory
//!
//! `biome.rs`, `collision.rs`, `multi_resource_registry_loader.rs`,
//! `sound_translator_registry_loader.rs`, and `sound.rs` exist on disk in this directory but are
//! not declared with `pub mod` anywhere (not here, not in any other `mod.rs`) - the same
//! silent-orphan pattern documented at `crate::item::r#type`, `crate::level::block::r#type`,
//! `crate::entity::r#type`, and `crate::level::block::entity`. This was noticed while
//! investigating the three files removed above but was not part of this audit's named scope, so
//! it was left as-is rather than triaged here; a follow-up pass should read each of those five
//! files in full (the way this doc comment's history section did for the three above) to
//! determine whether each is a real missing port or another dead duplicate before deciding
//! whether to wire it in, document it as intentionally unwired, or delete it.

pub mod potion_mix_registry_loader;
pub mod provider_registry_loader;
pub mod registry_loader;
pub mod registry_loaders;
pub mod resource_pack_loader;

pub use potion_mix_registry_loader::PotionMixRegistryLoader;
pub use provider_registry_loader::ProviderRegistryLoader;
pub use registry_loader::{load_registry, RegistryLoader};
pub use registry_loaders::RegistryLoaders;
pub use resource_pack_loader::ResourcePackLoader;
