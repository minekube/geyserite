//! Entity type traits and specialized entity classes
//!
//! Ported from: org/geysermc/geyser/entity/type/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type
//!
//! # History: another instance of the orphaned-directory bug
//!
//! `entity/mod.rs` never declared `pub mod r#type;` (nor `pub mod type;`, which isn't valid
//! syntax - `type` is a keyword). As a result this whole directory, and a sibling directory
//! literally named `entity/r#type/` containing 4 more files, sat on disk fully unreferenced by
//! any `pub mod` declaration - the exact same silent-orphan bug documented at
//! `crate::item::r#type` (`item/type/mod.rs`) and `crate::level::block::r#type`
//! (`level/block/type/mod.rs`), just never caught for `entity/`. `item/type/mod.rs`'s deferred
//! list even called this out by name: "`tropical_fish_bucket_item` needs
//! `crate::entity::r#type::living::animal::TropicalFishEntity`, but `entity/mod.rs` declares no
//! `r#type` module - also out of scope here." That blocker is this directory.
//!
//! The `entity/r#type/` sibling directory (`leashable.rs`, and `player/` with `avatar_entity.rs`
//! and `player_entity.rs`) has been merged into this directory (the one `pub mod r#type;` in
//! `entity/mod.rs` actually resolves to, since Rust strips the `r#` prefix when resolving a raw
//! identifier module to a directory) so nothing is lost to a filesystem-level footgun. See
//! `item/type/mod.rs`'s doc comment for the general explanation of that resolution rule.
//!
//! # Why none of this is declared as `pub mod` below
//!
//! Two independent reasons, both confirmed by actually declaring every file here and running
//! `cargo check -p geyserite-core`:
//!
//! 1. **Duplicates functionality that already exists, already compiles, and is already wired in**
//!    under the flat `entity/*.rs` files that predate this nested `entity/type/` tree:
//!    - `leashable::Leashable` duplicates `crate::entity::mob::Leashable`, which is the trait
//!      actually implemented by and used across ~30 already-wired entity files (`entity/mob.rs`,
//!      `entity/horse.rs`, `entity/zombie.rs`, `entity/villager.rs`, etc.).
//!    - `player::player_entity::PlayerEntity` duplicates `crate::entity::player::PlayerEntity`,
//!      the real, substantially larger (600+ line), already-wired player entity implementation.
//!    Declaring these would not add functionality - it would add a second, unused, confusingly
//!    identically-named `Leashable`/`PlayerEntity` that nothing calls, which fails the
//!    reachability bar from the `translator/collision` orphan fix (PR #71/#72): compiling is not
//!    enough, the code must actually be reachable from a real call site.
//! 2. **Needs infrastructure that does not exist anywhere in this codebase.** Declaring the
//!    remaining ~20 files (everything under `living/`, `player/avatar_entity.rs`,
//!    `player/mannequin_entity.rs`, `exp_orb_entity.rs`, `trident_entity.rs`) and running
//!    `cargo check -p geyserite-core` produces 58 compile errors, spanning nearly every file:
//!    - `crate::entity::definition::EntityDefinition` does not exist. Only
//!      `crate::entity::definitions` (plural, a different, already-wired module) exists. Every
//!      file in `living/` imports the singular, nonexistent one.
//!    - `super::mob_entity`, `super::abstract_arrow_entity` (a base `MobEntity`/
//!      `AbstractArrowEntity` class hierarchy) do not exist - the current codebase implements
//!      mob/arrow behavior directly on the flat `entity/*.rs` types instead.
//!    - `bedrockrs_shared::world::vector` does not exist (no `vector` module under `world`).
//!    - `bedrock_protocol_rs::types::MovePlayerMode` and `...::TeleportationCause` do not exist;
//!      `MovePlayerPacket` also lacks the `ridden_runtime_entity_id` / `source_entity_type`
//!      fields `avatar_entity.rs` expects, and expects `Vector3f` where this code passes `Vec3`.
//!    - `geyserite_protocol_java::data::game` (and `::metadata`) do not exist at those paths.
//!    - `crate::item::r#type::Item` does not exist - this is the same infra gap already
//!      documented and deferred in `item/type/mod.rs`.
//!    - `crate::session::cache::tags::ItemTag` does not exist.
//!    - `variant_holder.rs`'s `JavaRegistryKey<BedrockVariant>` usage doesn't satisfy the trait
//!      bounds the registry requires (`BedrockVariant` isn't `Send + Sync`), and has an
//!      ambiguous associated type.
//!
//! None of this is fixable within an orphaned-directory sweep without inventing unverified
//! behavior or porting a large new `Entity`/`LivingEntity`/`MobEntity` base-class hierarchy (a
//! separate, substantial porting task - see `item/type/mod.rs`'s deferred list for the same
//! conclusion reached from the `item/` side of this exact dependency).
//!
//! Follow-up: if a real `entity::definition` base-class hierarchy is ever ported (matching
//! `org/geysermc/geyser/entity/type/Entity.java`, `LivingEntity.java`, `MobEntity.java`), revisit
//! the files below one at a time; fix `bedrockrs_shared`/`bedrock_protocol_rs`/
//! `geyserite_protocol_java` gaps as needed; and delete `leashable.rs` and
//! `player/player_entity.rs` outright rather than wiring them in, since their functionality is
//! already covered by `entity::mob::Leashable` and `entity::player::PlayerEntity`.

#[cfg(test)]
mod orphan_file_regression_test {
    //! Regression test for the exact bug this module's doc comment describes: a `.rs` file (at
    //! any depth under this directory) can sit physically on disk while never being declared via
    //! `pub mod` anywhere in its ancestor chain, and `cargo check` will not warn about it - the
    //! file is simply invisible dead code. This test makes that class of bug fail loudly instead
    //! of silently: every `.rs` file under `entity/type/` (except this file, `mod.rs` itself)
    //! must be explicitly listed in `DEFERRED` with a reason on record (see the module doc
    //! comment above).
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    /// Every `.rs` file under `entity/type/`, relative to `entity/type/`, other than `mod.rs`
    /// itself. None of these are currently declared as `pub mod` - see the module doc comment
    /// above for exactly why each falls into "duplicates already-wired code" or "needs
    /// infrastructure that doesn't exist yet". Remove an entry here (and add the appropriate
    /// `pub mod` declarations up its ancestor chain) once it has been fixed and compiles as
    /// genuinely new, reachable functionality.
    const DEFERRED: &[&str] = &[
        "exp_orb_entity.rs",
        "leashable.rs",
        "living/ambient_entity.rs",
        "living/animal/horse/camel_husk_entity.rs",
        "living/animal/horse/mod.rs",
        "living/animal/mod.rs",
        "living/animal/nautilus/abstract_nautilus_entity.rs",
        "living/animal/nautilus/mod.rs",
        "living/animal/nautilus/nautilus_entity.rs",
        "living/animal/nautilus/zombie_nautilus_entity.rs",
        "living/animal/temperature_variant_animal.rs",
        "living/animal/variant_holder.rs",
        "living/animal/variant_int_holder.rs",
        "living/creature_entity.rs",
        "living/flying_entity.rs",
        "living/glow_squid_entity.rs",
        "living/golem_entity.rs",
        "living/mod.rs",
        "living/monster/mod.rs",
        "living/monster/raid/abstract_illager_entity.rs",
        "living/monster/raid/mod.rs",
        "living/monster/raid/raid_participant_entity.rs",
        "living/water_entity.rs",
        "player/avatar_entity.rs",
        "player/mannequin_entity.rs",
        "player/mod.rs",
        "player/player_entity.rs",
        "trident_entity.rs",
    ];

    fn type_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/entity/type")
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
    fn every_file_under_type_dir_is_deferred_or_this_file() {
        let dir = type_dir();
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
            "found .rs file(s) under entity/type/ that are neither declared as `pub mod` nor \
             listed in DEFERRED - this is exactly the silent-orphan bug this test guards \
             against: {unaccounted:?}"
        );
    }

    #[test]
    fn deferred_list_matches_files_still_on_disk() {
        let dir = type_dir();
        for rel in DEFERRED {
            let path = dir.join(rel);
            assert!(
                path.exists(),
                "DEFERRED lists `{rel}` but {path:?} does not exist - update the list"
            );
        }
    }

    #[test]
    fn no_sibling_r_hash_type_directory_exists() {
        // The original bug: a directory literally named `r#type` sitting next to this one,
        // which `pub mod r#type;` in entity/mod.rs never actually resolves to (Rust strips the
        // `r#` prefix when resolving raw-identifier module paths). Guard against it coming back.
        let sibling = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/entity/r#type");
        assert!(
            !sibling.exists(),
            "found crates/geyserite-core/src/entity/r#type/ - this directory is NEVER compiled \
             (mod r#type; in entity/mod.rs resolves to entity/type/, not entity/r#type/). Move \
             its contents into entity/type/ instead."
        );
    }
}
