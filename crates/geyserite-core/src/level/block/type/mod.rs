//! Block type definitions (per-file, one Java `Block` subclass per file)
//!
//! Ported from: org/geysermc/geyser/level/block/type/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/level/block/type
//!
//! # History: a third instance of the orphaned-directory bug
//!
//! `level/block/mod.rs` declares `pub mod types;` (plural), which resolves to the sibling file
//! `level/block/types.rs` - a single-file, working, tested reimplementation of `Block`,
//! `BannerBlock`, `BedBlock`, `ButtonBlock`, `WaterBlock`, `WallSkullBlock`, etc. That
//! declaration is correct and unrelated to this directory.
//!
//! This directory (`level/block/type/`, singular) is a *second*, entirely separate attempt at
//! the same block types, one file per Java class (matching Java's actual file layout). Until
//! this fix it was referenced by no `pub mod` declaration anywhere - not `types` (wrong name),
//! not `r#type` (never declared) - so `cargo check` silently compiled the crate without ever
//! looking at these 7 files. Same disease as `crates/geyserite-core/src/item/type/`'s
//! `item/r#type/` history (see that module's doc comment) and
//! `crates/geyserite-core/src/translator/collision/` before it: a directory that looks ported,
//! isn't wired to any module tree, and the compiler gives no warning.
//!
//! Declaring `pub mod r#type;` in `level/block/mod.rs` and running `cargo check -p
//! geyserite-core` (temporarily, to test) produces 37 compile errors across all 7 files. This is
//! not a handful of missing imports - like the `item/r#type/` files, these were written against
//! infrastructure that does not exist in this codebase, and in some cases against a constructor
//! signature that doesn't even match the Java source they claim to port:
//!
//! 1. **`banner_block.rs`, `bed_block.rs`, `button_block.rs`, `trap_door_block.rs`,
//!    `water_block.rs`** all do `use super::block::Block;` - a `block.rs` submodule of this
//!    directory that was never created. Even if it existed, their `Block::new(java_identifier,
//!    java_id: i32)` call doesn't match either candidate `Block` type: `super::types::Block`
//!    (this crate's real, working, tested base type) takes only a Java identifier, and Java's
//!    own `Block(String javaIdentifier, Builder builder)` (see
//!    `upstream/GeyserMC/Geyser/core/.../level/block/type/Block.java:202-206`) takes a nested
//!    `Builder`, not an `i32` state ID. `BannerBlock`/`BedBlock` in Java also each take a
//!    `dyeColor` int - present in `super::types::BannerBlock`/`BedBlock` already, absent here.
//! 2. **`lectern_block.rs`, `moving_piston_block.rs`** import `crate::level::block::r#type::
//!    {Block, BlockState}` (i.e. from *this* module - circular, and nothing here defines
//!    either), plus `builder: Block::Builder` as a nested-associated-type parameter, mirroring
//!    Java's `Block.Builder` static nested class (`Block.java:206`) - a builder pattern that
//!    doesn't exist on this crate's `types::Block`/`types::BlockBuilder` (they're separate,
//!    non-nested types).
//! 3. **`lectern_block.rs`** additionally references a crate `bedrockrs_nbt` that does not exist
//!    in this workspace (the real NBT crates used elsewhere are `nbtx` and `valence_nbt`), calls
//!    `crate::util::BlockEntityUtils` (the real path is the lowercase module
//!    `crate::util::block_entity_utils`), and implements
//!    `crate::translator::level::block::entity::BlockEntityTranslator` with a `create_tag`
//!    method whose signature (`&self, session, position, block_state: &BlockState) -> NbtMap`)
//!    doesn't match that trait's real `fn translate_tag(&self, java_nbt: Option<&nbtx::Value>,
//!    block_state: i32, builder: &mut BlockEntityNbtBuilder)` (see
//!    `translator/level/block/entity/mod.rs:294-305`).
//! 4. **`moving_piston_block.rs`** references `bedrock_protocol_rs::types::block::BlockDefinition`,
//!    which does not exist anywhere in `bedrock-protocol-rs` (mirroring Java's
//!    `org.cloudburstmc.protocol.bedrock.data.definitions.BlockDefinition`, which this port has
//!    no equivalent of yet), and uses `Vec3<i32>` as a generic type, but
//!    `bedrock_protocol_rs::types::Vec3` is a non-generic alias for `Vector3f`
//!    (`bedrock-protocol-rs/src/types/vector.rs:299`).
//! 5. There is no `WaterBlock.java` in the current upstream Java source at all (checked
//!    `upstream/GeyserMC/Geyser/core/.../level/block/type/` - only `Block`, `BannerBlock`,
//!    `BedBlock`, `ButtonBlock`, `CauldronBlock`, `ChestBlock`, `DoorBlock`, `FlowerPotBlock`,
//!    `FurnaceBlock`, `LecternBlock`, `MovingPistonBlock`, `PistonBlock`, `SkullBlock`,
//!    `TrapDoorBlock`, `WallSkullBlock` exist); `water_block.rs`'s "Ported from" header (and
//!    `super::types::WaterBlock`'s identical header) cite a Java file that isn't there. Water is
//!    presumably handled directly by `Block` / `level::block::fluid::Fluid` upstream now. Left
//!    as-is here since fixing that citation is not this fix's concern.
//!
//! **`lectern_block.rs` is also fully redundant with already-working code.** Its tag-building
//! logic (`get_base_lectern_tag`, `create_lectern_tag`, the has-book NBT shape) was separately,
//! correctly ported - with real tests - into
//! `crate::translator::inventory::lectern::{get_base_lectern_tag, create_lectern_tag}`, and its
//! `updateBlock` early-return guard into
//! `crate::translator::protocol::java::block_update::lectern_update_guard`. See that module's
//! doc comment: "Also incorporates the supporting parts of: ...
//! `org/geysermc/geyser/level/block/type/LecternBlock.java` (tag building)". Even if this file's
//! infrastructure gaps were fixed, wiring it in would create a second, competing implementation
//! of the same behavior.
//!
//! None of the 7 files are declared as `pub mod` below. Fixing them requires porting a real
//! `Block`/`Block::Builder` OOP-style base (matching `Block.java`, with virtual
//! `update_block`/`send_block_update_packet` dispatch) into `super::types` first - a
//! significant, separate infrastructure task, not a byproduct of this directory-wiring fix.

// ============================================================================
// Deferred types: compile-verified NOT reachable, follow-up needed
// ============================================================================
//
// Adding all 7 of these as `pub mod` and running `cargo check -p geyserite-core` produces 37
// compile errors, spanning every file (see the module doc comment above for exactly why each
// one is blocked).
//
// Follow-up: port a real `Block`/`Block::Builder` base (matching Java's `Block.java`) into
// `super::types`, port `BlockDefinition` into `bedrock-protocol-rs`, then revisit
// `banner_block.rs`, `bed_block.rs`, `button_block.rs`, `moving_piston_block.rs`,
// `trap_door_block.rs`, `water_block.rs` file by file, fixing their real bugs against the
// completed base API, and declaring each `pub mod` here as it compiles. `lectern_block.rs`
// should simply be deleted once the others are resolved - its behavior already lives in
// `crate::translator::inventory::lectern` and `crate::translator::protocol::java::block_update`.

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

    /// Files present in `level/block/type/` that are intentionally not yet declared as
    /// `pub mod`. See the module doc comment above for exactly why each one is blocked. Remove
    /// an entry here (and add `pub mod <name>;` above) once its file has been fixed and
    /// compiles.
    const DEFERRED: &[&str] = &[
        "banner_block",
        "bed_block",
        "button_block",
        "lectern_block",
        "moving_piston_block",
        "trap_door_block",
        "water_block",
    ];

    fn type_dir() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/level/block/type")
    }

    #[test]
    fn every_file_in_type_dir_is_declared_or_documented_as_deferred() {
        let dir = type_dir();
        let mod_rs =
            std::fs::read_to_string(dir.join("mod.rs")).expect("read level/block/type/mod.rs");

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
        for entry in std::fs::read_dir(&dir).expect("read level/block/type dir") {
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
            "found .rs file(s) in level/block/type/ that are neither `pub mod` declared nor \
             listed in DEFERRED - this is exactly the silent-orphan bug this test guards \
             against: {undeclared:?}"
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
    fn no_orphaned_types_module_path_collision() {
        // Confirms `level/block/mod.rs`'s `pub mod types;` resolves to the sibling file
        // `level/block/types.rs`, not to this directory - the two module names (`types` vs
        // `type`/`r#type`) are deliberately distinct so both can coexist without one shadowing
        // the other.
        let types_rs = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/level/block/types.rs");
        assert!(
            types_rs.exists(),
            "expected src/level/block/types.rs (the working, declared module) to exist \
             alongside this directory"
        );
    }
}
