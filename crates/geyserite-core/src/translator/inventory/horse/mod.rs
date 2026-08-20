//! Orphaned directory - see the module doc comment below before adding `pub mod X;` for any
//! file here to `translator/inventory/mod.rs`.
//!
//! # History: another instance of the orphaned-directory bug
//!
//! `translator/inventory/mod.rs` never declared `pub mod horse;`. This directory's 2 files have
//! sat here, fully unreferenced by any `pub mod` declaration, since they were written - the same
//! silent-orphan bug documented at `crate::item::r#type`, `crate::level::block::r#type`, and
//! `crate::entity::r#type`.
//!
//! # Why this stays undeclared: both are dead duplicates, and one doesn't even compile
//!
//! - `donkey_inventory_translator.rs` and `llama_inventory_translator.rs` both
//!   `use super::abstract_horse_inventory_translator::AbstractHorseInventoryTranslator;` - no
//!   such file exists in this directory or anywhere else, so declaring `pub mod horse;` fails to
//!   compile (`unresolved import`).
//! - Even if that base class existed, both would be dead duplicates: the already-wired
//!   `translator/inventory/mount.rs` already provides `DonkeyInventoryTranslator` and
//!   `LlamaInventoryTranslator` (as `pub type DonkeyInventoryTranslator =
//!   ChestedHorseInventoryTranslator;` / `pub type LlamaInventoryTranslator =
//!   ChestedHorseInventoryTranslator;`), fully implemented, tested, and reachable through the
//!   real inventory-translation dispatch path.
//!
//! Follow-up: none needed. These 2 files can be deleted outright once someone confirms nothing
//! external depends on their presence on disk; they are kept here undeclared (not deleted) only
//! to be conservative, matching how this fix handles the same situation elsewhere.

#[cfg(test)]
mod orphan_file_regression_test {
    //! Regression test for the exact bug this module's doc comment describes.
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    const DEFERRED: &[&str] = &["donkey_inventory_translator", "llama_inventory_translator"];

    fn dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/translator/inventory/horse")
    }

    #[test]
    fn every_file_in_dir_is_declared_or_documented_as_deferred() {
        let dir = dir();
        let deferred: HashSet<&str> = DEFERRED.iter().copied().collect();
        let mut undeclared = Vec::new();
        for entry in std::fs::read_dir(&dir).expect("read translator/inventory/horse dir") {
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
            "found .rs file(s) in translator/inventory/horse/ that are neither `pub mod` \
             declared nor listed in DEFERRED - this is exactly the silent-orphan bug this test \
             guards against: {undeclared:?}"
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
