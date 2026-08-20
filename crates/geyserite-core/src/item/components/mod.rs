//! Orphaned directory - see the module doc comment below before adding `pub mod X;` for any
//! file here to `item/mod.rs`.
//!
//! # History: another instance of the orphaned-directory bug
//!
//! `item/mod.rs` never declared `pub mod components;`. This directory's 2 files have sat here,
//! fully unreferenced by any `pub mod` declaration, since they were written - the same
//! silent-orphan bug documented at `crate::item::r#type`, `crate::level::block::r#type`, and
//! `crate::entity::r#type`.
//!
//! # Why this stays undeclared: the content is fabricated, not a real port
//!
//! Both files claim "Ported from: `org/geysermc/geyser/item/components/Topping.java`" /
//! `.../Base64Topping.java` - **that package does not exist.** The real Java `Topping` and
//! `Base64Topping` live at `common/src/main/java/org/geysermc/floodgate/crypto/`, and are part
//! of **Floodgate's encryption layer**, not `item/` at all:
//!
//! ```java
//! package org.geysermc.floodgate.crypto;
//! public interface Topping {
//!     byte[] encode(byte[] data);
//!     byte[] decode(byte[] data);
//! }
//! ```
//!
//! This directory's `topping.rs` instead invents a completely unrelated `Topping` struct with an
//! `item: Identifier` field and a doc comment literally saying "Pizza topping" - there is no
//! Minecraft "pizza topping" item or component; this has no relationship whatsoever to the real
//! `Topping` interface's `encode`/`decode` byte-array crypto contract. `base64_topping.rs`
//! similarly invents a `{ data: String }` holder bearing no resemblance to a `Base64Topping`
//! crypto implementation. This violates this repo's core porting rule (`CLAUDE.md`: "Always
//! Reference Java, Never Guess") - the content was guessed from the class name, not read from
//! source.
//!
//! Geyserite does not currently port Floodgate at all (it isn't part of the standalone-mode
//! scope this repo targets), so there is no correct replacement port to write here either -
//! doing so would mean porting an unrelated authentication/crypto subsystem, not fixing an
//! orphaned directory.
//!
//! Follow-up: none needed within this fix's scope. These 2 files can be deleted outright since
//! their content is fabricated rather than a real, salvageable port; they are kept here
//! undeclared (not deleted) only to be conservative, matching how this fix handles the same
//! situation elsewhere.

#[cfg(test)]
mod orphan_file_regression_test {
    //! Regression test for the exact bug this module's doc comment describes.
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    const DEFERRED: &[&str] = &["base64_topping", "topping"];

    fn dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/item/components")
    }

    #[test]
    fn every_file_in_dir_is_declared_or_documented_as_deferred() {
        let dir = dir();
        let deferred: HashSet<&str> = DEFERRED.iter().copied().collect();
        let mut undeclared = Vec::new();
        for entry in std::fs::read_dir(&dir).expect("read item/components dir") {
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
            "found .rs file(s) in item/components/ that are neither `pub mod` declared nor \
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
