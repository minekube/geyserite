//! Registry populator modules
//!
//! Ported from: org/geysermc/geyser/registry/populator/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/populator
//!
//! These modules load registry data from resource files (NBT, JSON).
//!
//! # Registry-audit pass: wiring status of all 7 files here
//!
//! All 7 files in this directory are declared (`pub mod`) and compile - unlike the sibling
//! `registry/loader/` directory, nothing here was silently orphaned at the module-declaration
//! level. But declaration/compilation alone doesn't mean a populator's real functionality is
//! reachable from live code; each was checked for an actual call site outside its own file/tests:
//!
//! - `block` (`BlockRegistryPopulator`) and `item` (`populate_item_mappings`) - **CLEAN**. Both
//!   have real call sites: `BlockRegistryPopulator::load_all()` from `registries.rs::load()`,
//!   `populate_item_mappings()` from `registry::item::ItemRegistries::load()`.
//! - `packet_registry_populator` (`populate`) - was declared/compiled/exported but never called.
//!   Its no-op body is a genuine, permanent architectural equivalent (translators dispatch
//!   statically instead of through a discovered registry), not missing functionality, so wiring
//!   the call site was safe and free of behavioral risk. Now called from
//!   `Registries::populate()`, matching Java's `Registries.populate()` call order. See that
//!   file's own doc comment for the reasoning distinguishing it from the others.
//! - `tag_registry_populator` (`TagRegistryPopulator::populate`) - was declared/compiled/exported
//!   but never called; a follow-up pass to the round-2 audit found this one *was* tractable to
//!   wire for real (unlike the three below). All the infrastructure it needed already existed
//!   under different names in this port (`ItemRegistries::get_mappings()` for the versioned item
//!   tables, `ItemMapping::bedrock_identifier`/`java_identifier` for
//!   the identifier lookups) or was a small, self-contained addition (`Registries::tags()`, a
//!   `VersionedRegistry<Arc<HashMap<Vec<i32>, String>>>` mirroring the existing
//!   `BlockRegistries`/`ItemRegistries` versioned-registry pattern; the `item_tags.26_*.json`
//!   resource files, copied verbatim from upstream). The live registry load path invokes it
//!   and `inventory::recipe_util::translate_to_input`'s `Composite`/`Tag` branches were updated
//!   to actually attempt the Bedrock-tag lookup before falling back to per-item expansion,
//!   matching Java's `RecipeUtil.lookupBedrockTag`. See that file's own doc comment and
//!   `tag_registry_populator`'s doc comment for the full picture, including the one deliberately
//!   *not* ported piece (Java's per-tag `ThreadLocal` memoization cache - a pure performance
//!   optimization with no behavioral effect, skipped as not fitting this port's session model).
//! - `custom_block_registry_populator`, `custom_skull`, `data_component_registry_populator` -
//!   each declared/compiled/exported but never called, and each is a **real, currently-unfixed
//!   functional gap** (not a dead duplicate): custom blocks, custom skulls, and default item data
//!   components are all genuinely absent from the live registry population path. Each file's own
//!   doc comment now has a corrected, evidence-based assessment of exactly what infrastructure
//!   already exists vs. what's still missing (more of the *supporting* infra exists than an
//!   earlier pass's doc comments claimed - but the actual populate-time orchestration logic
//!   itself is still real, substantial, unported work in all three cases). Left declared and
//!   uncalled rather than force-wired with no-op call sites, since - unlike
//!   `packet_registry_populator`/`tag_registry_populator` - calling these into the real path
//!   today would produce zero behavioral change while potentially reading as "audited and wired"
//!   when the actual end-user-visible features are still entirely absent.

pub mod block;
pub mod custom_block_registry_populator;
pub mod custom_skull;
pub mod custom_item;
pub mod data_component_registry_populator;
pub mod item;
pub mod item_id_order;
pub mod packet_registry_populator;
pub mod tag_registry_populator;

pub use block::{BlockRegistryPopulator, Stage};
pub use custom_block_registry_populator::CustomBlockRegistryPopulator;
pub use custom_skull::CustomSkullRegistryPopulator;
pub use data_component_registry_populator::DataComponentRegistryPopulator;
pub use item::{
    get_bedrock_item_definitions, populate_item_mappings, populate_item_mappings_by_protocol,
    BedrockItemState, ItemMappingsBuilder,
};
pub use packet_registry_populator::populate;
pub use tag_registry_populator::TagRegistryPopulator;
