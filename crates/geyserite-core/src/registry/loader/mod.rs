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
//! # Follow-up: the five files flagged above have now been triaged and removed
//!
//! `biome.rs`, `collision.rs`, `multi_resource_registry_loader.rs`,
//! `sound_translator_registry_loader.rs`, and `sound.rs` were all confirmed dead - either a
//! duplicate of an already-wired real implementation, or dead scaffolding for a Java
//! reflection/annotation pattern this Rust port doesn't use. All five are now deleted:
//!
//! - `biome.rs` (`load_biome_identifiers`/`load_default_biome_identifiers`) duplicated the
//!   already-wired `registry::biome::BiomeIdentifiers::load()` (called from
//!   `registries.rs::load()`), which parses the same `resources/mappings/biomes.json` into the
//!   same `HashMap<String, i32>` shape. `load_default_biome_identifiers()` was additionally a
//!   `CLAUDE.md`-violating placeholder ("In a real implementation, this would load from
//!   resources/mappings/biomes.json. For now, return common biome mappings") hardcoding ~70
//!   biome IDs - moot since dead, but confirms this file was never a real port. Its own header
//!   also claimed `BiomeIdentifierRegistryLoader.java`, which does not exist anywhere in
//!   upstream Geyser (confirmed: `registry/loader/` isn't even a directory that exists in
//!   current upstream `core/src/main/java/org/geysermc/geyser/registry/`, aside from the handful
//!   of real loader classes covered elsewhere in this file). Coverage already exists on the real
//!   implementation (`registry::biome::tests`: `test_load_biomes`, `test_get_plains`,
//!   `test_unknown_biome`); nothing further to port.
//! - `collision.rs` (`BoundingBox`/`BlockCollision`/`load_default_collisions`) duplicated the
//!   already-wired, far more complete `level::physics::BoundingBox` +
//!   `translator::collision::block_collision::BlockCollision` +
//!   `level::physics::CollisionManager` (all reachable from real session movement-correction
//!   code). `load_default_collisions()` was the same kind of placeholder as above ("In a real
//!   implementation, this would load from embedded NBT resource" - returned an empty `Vec`).
//!   `contains()` coverage that the real `BoundingBox` lacked was ported onto
//!   `level::physics::bounding_box::tests` as `test_contains`; `intersects()` coverage already
//!   existed there (`test_intersects`) and the enum-shaped `BlockCollision::is_solid`/
//!   `is_empty()` tests didn't translate meaningfully onto the real, geometry-based
//!   `BlockCollision` API.
//! - `multi_resource_registry_loader.rs` (`trait MultiResourceRegistryLoader<I, V>`) is a direct
//!   port of Java's `MultiResourceRegistryLoader<I, V>` - but in upstream Geyser that abstract
//!   base class has exactly one subclass, `CollisionRegistryLoader`, which is the same dead
//!   duplicate deleted above. With `CollisionRegistryLoader`/`collision.rs` gone and zero other
//!   Rust implementors of this trait anywhere in the workspace, it has no remaining reason to
//!   exist either. Deleted rather than left as a now-purposeless trait.
//! - `sound_translator_registry_loader.rs` (`SoundTranslatorRegistryLoader::load() -> Vec<Box<dyn
//!   Any>>`, always empty) ported Java's reflection-based `@SoundTranslator`-annotation scanner
//!   (`AnnotatedRegistryLoader<SoundTranslator, SoundTranslator, SoundInteractionTranslator<?>>`)
//!   - a discovery mechanism with no Rust equivalent (no reflection). The real, live port of the
//!   underlying Java sound-interaction logic (`BlockSoundInteractionTranslator` and its
//!   `Openable`/`Lever`/`Button` subclasses) is inline pattern-matching in
//!   `translator::protocol::java::block_update::get_interaction_sound()`/`check_interact_sound()`
//!   - already wired into real block-update handling, and does not use the
//!   `crate::translator::sound::SoundInteractionTranslator` trait this file imported. That trait
//!   itself has zero implementations anywhere in the workspace (confirmed via
//!   `grep -rn "impl.*SoundInteractionTranslator"`) and is a second, related but distinct orphan
//!   - out of scope for this pass (outside `registry/loader/`), left untouched.
//! - `sound.rs` (`load_sounds`/`load_default_sounds`) duplicated the already-wired
//!   `registry::sound::SoundRegistries::load()` - but comparing the two surfaced a real bug in
//!   the wired version, not just a duplicate: `SoundRegistries`'s `SoundMappingJson::extra_data`
//!   was a plain `#[serde(default)] i32`, defaulting a missing `extra_data` JSON key to `0`.
//!   Java's `SoundRegistryLoader.load()` (and this now-deleted file's `Option<i32>` +
//!   `.unwrap_or(-1)`) default it to `-1` instead. That distinction is load-bearing:
//!   `SoundUtils.playSound()` explicitly branches on `soundMapping.extraData() == -1` for
//!   `PLACE` sounds to look up a block-specific extra-data value; with the `0` default that
//!   branch could never fire for the 122 `*.place` sounds in `sounds.json` (all of which omit
//!   `extra_data`). Fixed in `registry::sound::SoundMappingJson` directly (now `Option<i32>` +
//!   `.unwrap_or(-1)`, matching Java exactly), with regression tests added to
//!   `registry::sound::tests` (which previously had none at all). Note: this fix only corrects
//!   the *mapping default*; the `PLACE`-sound block-ID lookup branch itself
//!   (`util::sound::send_level_sound_event_packet`) still doesn't implement the
//!   `BlockRegistries.JAVA_BLOCK_STATE_IDENTIFIER_TO_ID` lookup Java performs when
//!   `extraData() == -1` - that is a separate, real gap in `util/sound.rs` (outside
//!   `registry/loader/` and `registry/populator/`), left unfixed and undocumented in code (per
//!   this repo's TODO policy: it's unstarted work, not a blocking dependency, so no `TODO`
//!   comment was added) - noted here for whoever picks it up next.

pub mod potion_mix_registry_loader;
pub mod provider_registry_loader;
pub mod registry_loader;
pub mod registry_loaders;
pub mod resource_pack_loader;
pub mod waypoint_style_loader;

pub use potion_mix_registry_loader::PotionMixRegistryLoader;
pub use provider_registry_loader::ProviderRegistryLoader;
pub use registry_loader::{load_registry, RegistryLoader};
pub use registry_loaders::RegistryLoaders;
pub use resource_pack_loader::ResourcePackLoader;
pub use waypoint_style_loader::WaypointStyleLoader;
