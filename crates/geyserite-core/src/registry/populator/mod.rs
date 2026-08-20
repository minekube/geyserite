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
//!   file's own doc comment for the reasoning distinguishing it from the four below.
//! - `custom_block_registry_populator`, `custom_skull`, `data_component_registry_populator`,
//!   `tag_registry_populator` - each declared/compiled/exported but never called, and each is a
//!   **real, currently-unfixed functional gap** (not a dead duplicate): custom blocks, custom
//!   skulls, default item data components, and the Bedrock-tag-to-Java-item reverse map are all
//!   genuinely absent from the live registry population path. Each file's own doc comment now
//!   has a corrected, evidence-based assessment of exactly what infrastructure already exists
//!   vs. what's still missing (in each case, more of the *supporting* infra exists than an
//!   earlier pass's doc comments claimed - but the actual populate-time orchestration logic
//!   itself is still real, substantial, unported work in every case except `tag_registry_populator`,
//!   whose one real consumer already has a documented, functionally-equivalent fallback that
//!   doesn't need it). Left declared and uncalled rather than force-wired with no-op call sites,
//!   since - unlike `packet_registry_populator` - calling these into the real path today would
//!   produce zero behavioral change while potentially reading as "audited and wired" when the
//!   actual end-user-visible features are still entirely absent.

pub mod block;
pub mod custom_block_registry_populator;
pub mod custom_skull;
pub mod data_component_registry_populator;
pub mod item;
pub mod packet_registry_populator;
pub mod tag_registry_populator;

pub use block::{BlockRegistryPopulator, Stage};
pub use custom_block_registry_populator::CustomBlockRegistryPopulator;
pub use custom_skull::CustomSkullRegistryPopulator;
pub use data_component_registry_populator::DataComponentRegistryPopulator;
pub use item::{populate_item_mappings, get_bedrock_item_definitions, BedrockItemState, ItemMappingsBuilder};
pub use packet_registry_populator::populate;
pub use tag_registry_populator::TagRegistryPopulator;
