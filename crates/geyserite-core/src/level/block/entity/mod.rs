//! Orphaned directory - see the module doc comment below before adding `pub mod X;` for any
//! file here to `level/block/mod.rs`.
//!
//! # History: another instance of the orphaned-directory bug
//!
//! `level/block/mod.rs` never declared `pub mod entity;`. This directory's 1 file has sat here,
//! fully unreferenced by any `pub mod` declaration, since it was written - the same silent-orphan
//! bug documented at `crate::item::r#type`, `crate::level::block::r#type`, and
//! `crate::entity::r#type`.
//!
//! # Why this stays undeclared: the content is fabricated, not a real port
//!
//! `block_entity.rs` claims "Ported from: `org/geysermc/geyser/level/block/entity/
//! BlockEntity.java`" - **that package does not exist.** The real Java `BlockEntity` lives at
//! `core/src/main/java/org/geysermc/geyser/translator/level/block/entity/BlockEntity.java`
//! (under `translator/level/block/entity/`, not `level/block/entity/`), and it is not even a
//! data class - it is a Java **annotation** used to tag block-entity translator classes with the
//! Java block entity type(s) they handle:
//!
//! ```java
//! @Retention(value = RetentionPolicy.RUNTIME)
//! public @interface BlockEntity {
//!     BlockEntityType[] type();
//! }
//! ```
//!
//! This directory's `block_entity.rs` instead invents an unrelated `trait BlockEntity { fn
//! position(&self) -> Vector3<i32>; fn nbt(&self) -> &HashMap<String, nbtx::Value>; }` - a
//! plausible-looking but fabricated shape bearing no relationship to the real Java
//! `@BlockEntity` annotation's single `type()` element. This violates this repo's core porting
//! rule (`CLAUDE.md`: "Always Reference Java, Never Guess") - the content was guessed from the
//! class name, not read from source. It also fails to compile as-is: it imports
//! `bedrockrs_shared::world::vector::Vector3`, which does not exist in this workspace.
//!
//! Follow-up: if block-entity-type tagging is ever needed, port the real annotation's actual
//! purpose (a marker associating a translator with one or more `BlockEntityType`s, likely as a
//! Rust trait method or const rather than an annotation-processor artifact - see
//! `util/processor/mod.rs` for the general Java-annotation-processor-has-no-Rust-equivalent
//! note) against the real Java file at `translator/level/block/entity/BlockEntity.java`, not
//! this one.

#[cfg(test)]
mod orphan_file_regression_test {
    //! Regression test for the exact bug this module's doc comment describes.
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    const DEFERRED: &[&str] = &["block_entity"];

    fn dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/level/block/entity")
    }

    #[test]
    fn every_file_in_dir_is_declared_or_documented_as_deferred() {
        let dir = dir();
        let deferred: HashSet<&str> = DEFERRED.iter().copied().collect();
        let mut undeclared = Vec::new();
        for entry in std::fs::read_dir(&dir).expect("read level/block/entity dir") {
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
            "found .rs file(s) in level/block/entity/ that are neither `pub mod` declared nor \
             listed in DEFERRED - this is exactly the silent-orphan bug this test guards \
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
