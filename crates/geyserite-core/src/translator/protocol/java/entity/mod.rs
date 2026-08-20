//! Orphaned directory - see the module doc comment below before adding `pub mod X;` for any
//! file here to `translator/protocol/java/mod.rs`.
//!
//! # History: another instance of the orphaned-directory bug
//!
//! `translator/protocol/java/mod.rs` never declared `pub mod entity;`. This directory's 5 files
//! (plus 2 more in the `player/` subdirectory) have sat here, fully unreferenced by any
//! `pub mod` declaration, since they were written - the same silent-orphan bug documented at
//! `crate::item::r#type`, `crate::level::block::r#type`, and `crate::entity::r#type`.
//!
//! # Why this stays undeclared: every file here is a stale, superseded duplicate
//!
//! Declaring `pub mod entity;` and running `cargo check -p geyserite-core` compiles cleanly, but
//! every file in this directory duplicates a translator that already exists, already compiles,
//! and is already declared and wired at the top level of `translator/protocol/java/` under a
//! different (non-nested) module name - written against an **older API convention** that the
//! live versions have since moved past:
//!
//! | This directory (dead)                              | Live equivalent (wired)     | Old signature (dead)                                    | Current signature (live)                       |
//! |-----------------------------------------------------|------------------------------|----------------------------------------------------------|-------------------------------------------------|
//! | `entity/java_move_entity_pos_translator.rs`          | `move_entity_pos.rs`         | `fn translate(&self, session: &mut GeyserSession, packet: &JavaMoveEntityPosPacket)` | `fn translate(&self, session: &GeyserSession, packet: ClientboundMoveEntityPosPacket)`, with lerping |
//! | `entity/java_move_entity_pos_rot_translator.rs`      | `move_entity_pos_rot.rs`     | same old convention                                       | same new convention                             |
//! | `entity/java_move_entity_rot_translator.rs`          | `move_entity_rot.rs`         | same old convention                                       | same new convention                             |
//! | `entity/java_rotate_head_translator.rs`              | `rotate_head.rs`             | same old convention                                       | same new convention                             |
//! | `entity/java_teleport_entity_translator.rs`          | `teleport_entity.rs`         | same old convention                                       | same new convention                             |
//! | `entity/player/java_player_rotation_translator.rs`   | `player_rotation.rs`         | sets raw yaw/pitch only                                   | updates rotation, computes position, sends `MovePlayerPacket` |
//! | `entity/player/java_block_changed_ack_translator.rs` | `block_changed_ack.rs`       | ends block predictions via `world_cache()`                 | tracks `pending_confirmed_teleport` counter     |
//!
//! The live versions in every case use `ClientboundX...Packet` protocol types (the packet type
//! naming convention this codebase settled on) where these dead files use `JavaX...Packet`
//! (an earlier naming convention), take the packet by value instead of by reference, and take
//! `&GeyserSession` instead of `&mut GeyserSession`. Declaring these dead files would not restore
//! any lost functionality - the corresponding Java classes were already ported, correctly, at
//! the live paths above - and could even introduce duplicate-symbol / import-ambiguity problems
//! if anything tried to `pub use` both by the same struct name.
//!
//! Follow-up: none needed. These 7 files can be deleted outright once someone confirms nothing
//! external depends on their presence on disk; they are kept here undeclared (not deleted) only
//! to be conservative, matching how this fix handles the same situation elsewhere.

#[cfg(test)]
mod orphan_file_regression_test {
    //! Regression test for the exact bug this module's doc comment describes: a `.rs` file (at
    //! any depth under this directory) can sit physically on disk while never being declared via
    //! `pub mod` anywhere in its ancestor chain, and `cargo check` will not warn about it.
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    /// Every `.rs` file under this directory, relative to this directory, other than `mod.rs`
    /// itself - see the module doc comment above for why each is a dead duplicate of an
    /// already-wired translator.
    const DEFERRED: &[&str] = &[
        "java_move_entity_pos_rot_translator.rs",
        "java_move_entity_pos_translator.rs",
        "java_move_entity_rot_translator.rs",
        "java_rotate_head_translator.rs",
        "java_teleport_entity_translator.rs",
        "player/java_block_changed_ack_translator.rs",
        "player/java_player_rotation_translator.rs",
    ];

    fn dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/translator/protocol/java/entity")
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
