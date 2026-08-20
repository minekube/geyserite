//! Tag registry populator
//!
//! Ported from: org/geysermc/geyser/registry/populator/TagRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/TagRegistryPopulator.java
//!
//! # Implementation Status: declared, compiled, exported - but never called (audited, not fixed)
//!
//! This populator loads Bedrock item tags from `bedrock/item_tags.{version}.json` files
//! and maps them to Java item IDs for recipe/crafting compatibility.
//!
//! ## Purpose
//!
//! Bedrock uses tags (like `minecraft:is_armor`) in recipes and UI to group items.
//! This populator creates a reverse mapping from Java item ID arrays to Bedrock tag names,
//! allowing the translator to substitute appropriate tags when sending recipes.
//!
//! ## Dependencies
//!
//! - Item mappings (`Registries.ITEMS`) must be loaded first - `registry::item::ItemRegistries`
//!   already exists and is loaded, but per-protocol-version lookup (`ITEMS.forVersion(...)`) is
//!   unconfirmed in this port.
//! - `bedrock/item_tags.{version}.json` resource files (`item_tags.1_21_130.json`,
//!   `item_tags.1_26_0.json`, `item_tags.1_26_10.json` upstream) for each supported protocol
//!   version - not present in this repo's `resources/bedrock/` yet.
//! - `Registries.JAVA_ITEM_IDENTIFIERS` for looking up Java items by identifier - a
//!   `java_item_identifiers`-named equivalent does already exist in `registry::item`.
//! - A `Registries.TAGS`-equivalent (`HashMap<sorted Java-ID i32 array, Bedrock tag name>`,
//!   keyed by protocol version) - does not exist anywhere in this port yet; would need to be
//!   created.
//!
//! The Java implementation:
//! 1. Loads tag definitions for each Bedrock protocol version
//! 2. Converts Bedrock identifiers to Java item IDs
//! 3. Creates a map from sorted Java ID arrays to tag names
//! 4. Registers in `Registries.TAGS` keyed by protocol version
//!
//! ## Why this is left uncalled: the real, live consumer already documents this exact gap
//!
//! `Registries.TAGS` has exactly one other consumer in upstream Geyser:
//! `RecipeUtil.lookupBedrockTag()`. Its Rust port, `inventory::recipe_util::translate_to_input()`
//! (see that file's own module doc comment, "Known simplification vs. Java"), already explains
//! that its `SlotDisplay::Composite`/`SlotDisplay::Tag` branches fall back to expanding into
//! multiple concrete `DefaultDescriptor`s "instead of trying to collapse them into a single
//! Bedrock `ItemTagDescriptor` (Java's `RecipeUtil.lookupBedrockTag`, which needs a ported
//! `Registries.TAGS` per-Bedrock-version tag registry Geyserite doesn't have yet)" - and notes
//! this fallback is "Functionally correct, just less compact". In other words: this gap was
//! already found and deliberately worked around by a previous porting pass, at the one real call
//! site that would consume it, with a documented functionally-equivalent alternative already in
//! place. Re-confirmed during this audit (`grep -rn "Registries::TAGS\|TAGS\b" crates/` outside
//! this file and `recipe_util.rs` returns nothing). Wiring `TagRegistryPopulator::populate()`
//! would require building the missing `Registries.TAGS` storage and per-version item-mapping
//! lookups above for a pure compactness optimization with no behavioral difference at the only
//! consumer - out of scope for a `registry/populator` audit pass. `pub fn populate()` below
//! remains a documented, intentional no-op per this repo's stub-documentation convention.

/// Populates tag registries for item tag lookups
///
/// Tags are used in Bedrock for grouping items in recipes and UI.
/// This populator creates mappings from Java item ID sets to their
/// corresponding Bedrock tag names.
pub struct TagRegistryPopulator;

impl TagRegistryPopulator {
    /// Populates the tag registry for all supported protocol versions.
    ///
    /// This is a no-op until the item mappings registry is fully populated.
    /// The implementation requires:
    /// - Registries.ITEMS to be loaded for each protocol version
    /// - item_tags.{version}.json resource files
    /// - Registries.TAGS to store the results
    pub fn populate() {
        // Tag population requires:
        // 1. Item mappings loaded in Registries.ITEMS
        // 2. bedrock/item_tags.{version}.json resource files
        // 3. Registries.JAVA_ITEM_IDENTIFIERS for reverse lookup
        // 4. Registries.TAGS registry to store mappings
        //
        // See Java implementation for the tag loading and mapping logic.
    }
}
