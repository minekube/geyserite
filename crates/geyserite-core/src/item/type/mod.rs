//! Item type traits and markers
//!
//! Ported from: org/geysermc/geyser/item/type/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item/type
//!
//! # History: the raw-identifier module resolution bug
//!
//! `item/mod.rs` declares `pub mod r#type;`. Rust strips the `r#` prefix when resolving a raw
//! identifier module to a file/directory, so `mod r#type;` resolves to this directory
//! (`item/type/`) - never to a directory literally named `item/r#type/`, even though such a
//! directory can exist right next to this one on disk and `cargo check` will not warn about it.
//!
//! A previous session wrote 21 item-type files (see below) into `item/r#type/` assuming that
//! path would be compiled. It never was - the files sat on disk, fully unreferenced by any
//! `pub mod` declaration, invisible to the compiler. They have since been moved into this
//! directory (the one that actually compiles) so they are no longer lost to a filesystem-level
//! footgun. They are intentionally *not* declared as `pub mod` below yet - see "Deferred types"
//! for why.

pub mod bedrock_requires_tag_item;
pub mod fishing_rod_item;
pub mod goat_horn_item;

pub use bedrock_requires_tag_item::BedrockRequiresTagItem;
pub use fishing_rod_item::FishingRodItem;
pub use goat_horn_item::GoatHornItem;

// ============================================================================
// Deferred types: compile-verified NOT reachable in this pass, follow-up needed
// ============================================================================
//
// The following 20 files live in this directory (moved from the orphaned `item/r#type/`) but
// are deliberately left undeclared. Adding all 20 as `pub mod` and running `cargo check
// -p geyserite-core` produces compile errors spanning every one of them. This is not a handful
// of missing imports - they were written against infrastructure that does not exist anywhere in
// this codebase:
//
// 1. A much richer `Item`/`BlockItem`/`ArmorItem`/`ArrowItem` base API than `super::types`
//    provides. Every one of these files calls an `X::Builder` associated type and instance
//    methods (`translate_to_bedrock`, `translate_components_to_bedrock`, `to_bedrock_definition`,
//    `translate_to_java`, `translate_nbt_to_java`) that do not exist on `types::Item` /
//    `types::BlockItem` / `types::ArmorItem` / `types::ArrowItem` today. Porting these properly
//    (matching Java's `Item.java`, `BlockItem.java`, `ArmorItem.java`, `ArrowItem.java`, each of
//    which is a large class deeply integrated with `ItemMapping`/`GeyserSession`/registries) is
//    itself a major, separate porting task, not a byproduct of a directory-merge bug fix.
//    (`goat_horn_item` originally needed this too, but was fixed differently - see below.)
// 2. Several files (`banner_item`, `firework_rocket_item`, `firework_star_item`,
//    `enchanted_book_item`) reference a crate `bedrockrs_nbt` that does not exist in this
//    workspace - the actual NBT crates used elsewhere are `valence_nbt` and `nbtx`.
// 3. Five files (`banner_item`, `enchanted_book_item`, `firework_rocket_item`,
//    `wolf_armor_item`, `dyeable_armor_item`) import from
//    `geyserite_protocol_java::data::game::item::component::*`, which does not exist. The real
//    module is `geyserite_protocol_java::data::component`, and it lacks `DataComponentTypes`,
//    `Holder`, `BannerPatternLayer`, and `TooltipDisplay`. Fixing this means editing the
//    `geyserite-protocol-java` crate, which is out of scope for this fix.
// 4. Five files (`banner_item`, `shulker_box_item`, `light_item`, `player_head_item`,
//    `decorated_pot_item`) need `crate::level::block::r#type::Block`. `level/block/mod.rs`
//    exports no `Block` type at all, and `level/block/type/` is *another* orphaned directory
//    with the exact same disease as this one (never referenced by any `pub mod` declaration) -
//    fixing that is out of scope here (scope is `crates/geyserite-core/src/item/` only).
// 5. `tropical_fish_bucket_item` needs `crate::entity::r#type::living::animal::TropicalFishEntity`,
//    but `entity/mod.rs` declares no `r#type` module - also out of scope here.
//
// `goat_horn_item` (was file #6 in this list, sharing blocker 1 and 3 above) has since been
// fixed and declared as `pub mod` above - not by building the missing `Item`/`Builder` base API,
// but by rewriting it as free functions on `GoatHornItem` taking exactly the values Java's
// methods need (a resolved `Holder<Instrument>`, a `GeyserSession`/`RegistryCache`+locale, a
// `BedrockItemBuilder`) instead of assuming a polymorphic `Item` vtable dispatch - see that
// file's own module doc comment for its wiring status (real logic, not yet threaded through
// `translator::item::item_translator`'s live `ItemComponents`, which has no `instrument` field
// yet - a separate, out-of-scope gap, same shape as `ArmorItem`'s already-accepted `Trim` one).
//
// Follow-up: port a real `Item`/`BlockItem`/`ArmorItem`/`ArrowItem` translation API into
// `super::types` (referencing the Java classes above), fix `level/block/`'s equivalent orphaned
// directory and export a `Block` type, wire an `entity::r#type` path with `TropicalFishEntity`,
// and correct the `geyserite-protocol-java` component module - then revisit these 20 files
// (`banner_item`, `compass_item`, `crossbow_item`, `decorated_pot_item`, `dyeable_armor_item`,
// `enchanted_book_item`, `filled_map_item`, `firework_rocket_item`, `firework_star_item`,
// `light_item`, `map_item`, `ominous_bottle_item`, `player_head_item`,
// `shield_item`, `shulker_box_item`, `tipped_arrow_item`, `tropical_fish_bucket_item`,
// `wolf_armor_item`, `writable_book_item`, `written_book_item`) file by file, fixing their real
// bugs against the completed base API, and declaring each `pub mod` here as it compiles.

#[cfg(test)]
mod public_path_reachability_tests {
    //! Confirms the currently-complete item types are reachable through the exact public
    //! path callers use (`crate::item::r#type::X`) - the path that the raw-identifier
    //! resolution bug this module documents would otherwise have silently broken.
    use crate::item::r#type::{BedrockRequiresTagItem, FishingRodItem, GoatHornItem};

    struct DummyTaggedItem;
    impl BedrockRequiresTagItem for DummyTaggedItem {}

    #[test]
    fn bedrock_requires_tag_item_trait_is_reachable_and_implementable() {
        // If `crate::item::r#type::BedrockRequiresTagItem` resolved to the wrong (or an empty)
        // module, this impl would fail to compile.
        fn assert_impl<T: BedrockRequiresTagItem>() {}
        assert_impl::<DummyTaggedItem>();
    }

    #[test]
    fn fishing_rod_item_reachable_and_dispatched_via_public_path() {
        // Mirrors `ItemUtils::get_correct_bedrock_durability`'s real call site
        // (`crate::util::item_utils`), which is the actual dispatch path that consumes this
        // type today.
        assert_eq!(FishingRodItem::get_bedrock_damage(10), 60);
        assert_eq!(FishingRodItem::get_bedrock_damage(64), 384);
    }

    #[test]
    fn goat_horn_item_reachable_via_public_path() {
        // If `crate::item::r#type::GoatHornItem` resolved to the wrong (or an empty) module,
        // this call would fail to compile.
        assert!(GoatHornItem::ignore_damage());
    }
}

#[cfg(test)]
mod orphan_file_regression_test {
    //! Regression test for the exact bug this module's doc comment describes: a `.rs` file can
    //! sit physically inside this directory while never being declared via `pub mod`, and
    //! `cargo check` will not warn about it - the file is simply invisible dead code. This test
    //! makes that class of bug fail loudly instead of silently: every `.rs` file in this
    //! directory must either be declared as `pub mod` in this file, or be explicitly listed in
    //! `DEFERRED` with a reason (see the module doc comment above).
    use std::collections::HashSet;
    use std::path::Path;

    /// Files present in `item/type/` that are intentionally not yet declared as `pub mod`.
    /// See the module doc comment above for exactly why each one is blocked. Remove an entry
    /// here (and add `pub mod <name>;` above) once its file has been fixed and compiles.
    const DEFERRED: &[&str] = &[
        "banner_item",
        "compass_item",
        "crossbow_item",
        "decorated_pot_item",
        "dyeable_armor_item",
        "enchanted_book_item",
        "filled_map_item",
        "firework_rocket_item",
        "firework_star_item",
        "light_item",
        "map_item",
        "ominous_bottle_item",
        "player_head_item",
        "shield_item",
        "shulker_box_item",
        "tipped_arrow_item",
        "tropical_fish_bucket_item",
        "wolf_armor_item",
        "writable_book_item",
        "written_book_item",
    ];

    fn type_dir() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/item/type")
    }

    #[test]
    fn every_file_in_type_dir_is_declared_or_documented_as_deferred() {
        let dir = type_dir();
        let mod_rs = std::fs::read_to_string(dir.join("mod.rs")).expect("read item/type/mod.rs");

        let declared: HashSet<String> = mod_rs
            .lines()
            .filter_map(|line| {
                let line = line.trim();
                line.strip_prefix("pub mod ")
                    .and_then(|rest| rest.strip_suffix(';'))
                    .map(|name| name.trim().to_string())
            })
            .collect();

        let deferred: HashSet<&str> = DEFERRED.iter().copied().collect();

        let mut undeclared = Vec::new();
        for entry in std::fs::read_dir(&dir).expect("read item/type dir") {
            let path = entry.expect("dir entry").path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let stem = path.file_stem().unwrap().to_string_lossy().to_string();
            if stem == "mod" {
                continue;
            }
            if !declared.contains(&stem) && !deferred.contains(stem.as_str()) {
                undeclared.push(stem);
            }
        }

        assert!(
            undeclared.is_empty(),
            "found .rs file(s) in item/type/ that are neither `pub mod` declared nor listed in \
             DEFERRED - this is exactly the silent-orphan bug this test guards against: {undeclared:?}"
        );
    }

    #[test]
    fn deferred_list_matches_files_still_on_disk() {
        let dir = type_dir();
        for name in DEFERRED {
            let path = dir.join(format!("{name}.rs"));
            assert!(
                path.exists(),
                "DEFERRED lists `{name}` but {path:?} does not exist - update the list"
            );
        }
    }

    #[test]
    fn no_sibling_r_hash_type_directory_exists() {
        // The original bug: a directory literally named `r#type` sitting next to this one,
        // which `pub mod r#type;` in item/mod.rs never actually resolves to (Rust strips the
        // `r#` prefix when resolving raw-identifier module paths). Guard against it coming back.
        let sibling = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/item/r#type");
        assert!(
            !sibling.exists(),
            "found crates/geyserite-core/src/item/r#type/ - this directory is NEVER compiled \
             (mod r#type; in item/mod.rs resolves to item/type/, not item/r#type/). Move its \
             contents into item/type/ instead."
        );
    }
}
