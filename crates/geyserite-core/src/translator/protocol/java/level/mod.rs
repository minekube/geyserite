//! Orphaned directory - see the module doc comment below before adding `pub mod X;` for any
//! file here to `translator/protocol/java/mod.rs`.
//!
//! # History: another instance of the orphaned-directory bug
//!
//! `translator/protocol/java/mod.rs` never declared `pub mod level;`. This directory (just the
//! `border/` subdirectory, 2 files) has sat here, fully unreferenced by any `pub mod`
//! declaration, since it was written - the same silent-orphan bug documented at
//! `crate::item::r#type`, `crate::level::block::r#type`, and `crate::entity::r#type`.
//!
//! # Why this stays undeclared: both files are stale, superseded duplicates
//!
//! Declaring `pub mod level;` and running `cargo check -p geyserite-core` compiles cleanly, but
//! both files duplicate a translator that already exists, already compiles, and is already
//! declared and wired at the top level of `translator/protocol/java/`, written against an older
//! API convention (`JavaX...Packet` by reference, `&mut GeyserSession`) that the live versions
//! have since moved past (`ClientboundX...Packet` by value, `&GeyserSession`) - see
//! `translator/protocol/java/entity/mod.rs`'s doc comment for the general explanation of this
//! same pattern, repeated here:
//!
//! - `level/border/java_set_border_warning_distance_translator.rs` duplicates the live, wired
//!   `set_border_warning_distance.rs`.
//! - `level/border/java_set_border_warning_delay_translator.rs` duplicates the live, wired
//!   `set_border_warning_delay.rs`.
//!
//! Follow-up: none needed. These 2 files can be deleted outright once someone confirms nothing
//! external depends on their presence on disk; they are kept here undeclared (not deleted) only
//! to be conservative, matching how this fix handles the same situation elsewhere.

#[cfg(test)]
mod orphan_file_regression_test {
    //! Regression test for the exact bug this module's doc comment describes.
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    const DEFERRED: &[&str] = &[
        "border/java_set_border_warning_delay_translator.rs",
        "border/java_set_border_warning_distance_translator.rs",
    ];

    fn dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/translator/protocol/java/level")
    }

    fn collect_rs_files(dir: &Path, base: &Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).expect("read dir") {
            let entry = entry.expect("dir entry");
            let path = entry.path();
            if path.is_dir() {
                collect_rs_files(&path, base, out);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                let rel = path.strip_prefix(base).expect("strip prefix");
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }

    #[test]
    fn every_file_under_dir_is_deferred_or_this_file() {
        let dir = dir();
        let mut all = Vec::new();
        collect_rs_files(&dir, &dir, &mut all);

        let deferred: HashSet<&str> = DEFERRED.iter().copied().collect();
        let mut unaccounted = Vec::new();
        for rel in &all {
            if rel == "mod.rs" {
                continue;
            }
            if !deferred.contains(rel.as_str()) {
                unaccounted.push(rel.clone());
            }
        }
        assert!(
            unaccounted.is_empty(),
            "found .rs file(s) that are neither declared as `pub mod` nor listed in DEFERRED - \
             this is exactly the silent-orphan bug this test guards against: {unaccounted:?}"
        );
    }

    #[test]
    fn deferred_list_matches_files_still_on_disk() {
        let dir = dir();
        for rel in DEFERRED {
            let path = dir.join(rel);
            assert!(
                path.exists(),
                "DEFERRED lists `{rel}` but {path:?} does not exist - update the list"
            );
        }
    }
}
