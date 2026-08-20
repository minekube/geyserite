//! Orphaned directory - see the module doc comment below before adding `pub mod r#type;`
//! to `entity/properties/mod.rs`.
//!
//! # History: another instance of the orphaned-directory bug
//!
//! `entity/properties/mod.rs` declares `pub mod types;` (plural) but never `pub mod r#type;`
//! (singular - `type` is a keyword, so referencing this directory as a module always requires
//! the `r#type` raw-identifier spelling, regardless of the directory's literal name). This
//! directory's 2 files have therefore sat here, fully unreferenced by any `pub mod` declaration,
//! since they were written - the same silent-orphan bug documented at `crate::item::r#type` and
//! `crate::level::block::r#type`, and (in the `entity/` case, `pub mod r#type;` truly absent
//! rather than pointing at an empty directory as with those two).
//!
//! # Why this stays undeclared
//!
//! Declaring `pub mod r#type;` in `entity/properties/mod.rs` and running
//! `cargo check -p geyserite-core` **compiles with zero errors** - but compiling is not the same
//! as being correct or useful (the lesson from the `translator/collision` orphan fix,
//! PR #71/#72): these 2 files are dead-on-arrival duplicates that would actively confuse the
//! codebase if declared.
//!
//! - `geyser_boolean_entity_property.rs`'s doc comment claims "Ported from:
//!   `org/geysermc/geyser/entity/properties/type/GeyserBooleanEntityProperty.java`" - **that
//!   Java file does not exist.** The real Java `GeyserBooleanEntityProperty` (and
//!   `GeyserEnumEntityProperty`) live at `api/src/main/java/org/geysermc/geyser/api/entity/
//!   property/type/` - they are public **interfaces** in Geyser's `api` module (plugin-facing
//!   extension points, `@since 2.9.0`), not internal wire-format classes in `core`.
//! - Those real interfaces are **already correctly ported and wired**, as Rust traits, in
//!   `geyserite-api::entity::property` (`geyserite-api/src/entity/property.rs`):
//!   `pub trait GeyserBooleanEntityProperty: GeyserEntityProperty<bool> {}` and
//!   `pub trait GeyserEnumEntityProperty<E>: GeyserEntityProperty<E>`.
//! - This directory instead defines two **structs** with the exact same names
//!   (`GeyserBooleanEntityProperty`, `GeyserEnumEntityProperty`) but with unrelated shapes
//!   (plain `{identifier, value}` / `{identifier, values, default_value}` data holders, no trait
//!   impls, no usage anywhere in the codebase). Declaring them would not restore lost
//!   functionality - it would introduce a second, dead, identically-named type in a different
//!   crate that shadows/conflicts with the real, already-wired API trait, which is strictly
//!   worse than leaving the directory undeclared.
//! - The already-wired `entity::properties::types` module (`entity/properties/types.rs`,
//!   plural) additionally already provides the core-side wire-format equivalents
//!   (`BooleanProperty`, `EnumProperty`, `FloatProperty`) that this directory's structs would
//!   have duplicated even if they weren't misattributed.
//!
//! Follow-up: none needed. These 2 files can be deleted outright once someone confirms nothing
//! external depends on their presence on disk; they are kept here undeclared (not deleted) only
//! to be conservative, per the rule this fix follows elsewhere of not discarding physically
//! present ported work.

#[cfg(test)]
mod orphan_file_regression_test {
    //! Regression test for the exact bug this module's doc comment describes.
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    /// Files in this directory, intentionally never declared as `pub mod` - see the module doc
    /// comment above for why (misattributed Java source, dead duplicate of the real,
    /// already-wired `geyserite_api::entity::property` traits).
    const DEFERRED: &[&str] = &[
        "geyser_boolean_entity_property",
        "geyser_enum_entity_property",
    ];

    fn dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/entity/properties/type")
    }

    #[test]
    fn every_file_in_dir_is_declared_or_documented_as_deferred() {
        let dir = dir();
        let deferred: HashSet<&str> = DEFERRED.iter().copied().collect();
        let mut undeclared = Vec::new();
        for entry in std::fs::read_dir(&dir).expect("read entity/properties/type dir") {
            let path = entry.expect("dir entry").path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let stem = path.file_stem().unwrap().to_string_lossy().to_string();
            if stem == "mod" {
                continue;
            }
            if !deferred.contains(stem.as_str()) {
                undeclared.push(stem);
            }
        }
        assert!(
            undeclared.is_empty(),
            "found .rs file(s) in entity/properties/type/ that are neither `pub mod` declared \
             nor listed in DEFERRED - this is exactly the silent-orphan bug this test guards \
             against: {undeclared:?}"
        );
    }

    #[test]
    fn deferred_list_matches_files_still_on_disk() {
        let dir = dir();
        for name in DEFERRED {
            let path = dir.join(format!("{name}.rs"));
            assert!(
                path.exists(),
                "DEFERRED lists `{name}` but {path:?} does not exist - update the list"
            );
        }
    }
}
