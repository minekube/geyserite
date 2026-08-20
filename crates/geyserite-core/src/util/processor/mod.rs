//! Orphaned directory - see the module doc comment below before adding `pub mod X;` for any
//! file here to `util/mod.rs`.
//!
//! # History: another instance of the orphaned-directory bug
//!
//! `util/mod.rs` never declared `pub mod processor;`. This directory's 4 files have sat here,
//! fully unreferenced by any `pub mod` declaration, since they were written - the same
//! silent-orphan bug documented at `crate::item::r#type`, `crate::level::block::r#type`, and
//! `crate::entity::r#type`.
//!
//! # Why this stays undeclared: these are Java compile-time annotation processors, not runtime logic
//!
//! Each file (`block_entity_processor.rs`, `collision_remapper_processor.rs`,
//! `packet_translator_processor.rs`, `sound_handler_processor.rs`) claims to be "Ported from:
//! `org/geysermc/geyser/util/processor/*.java`" - **that package does not exist.** The real Java
//! classes (`BlockEntityProcessor`, `CollisionRemapperProcessor`, `PacketTranslatorProcessor`,
//! `SoundHandlerProcessor`) live in Geyser's separate `ap/` Gradle module
//! (`ap/src/main/java/org/geysermc/geyser/processor/`), which is Java's **annotation processor**
//! (`javax.annotation.processing.Processor`) subsystem: `javac`-time plugins that scan for
//! `@Translator`/`@BlockEntity`/etc.-annotated classes and generate a `META-INF/services` file
//! at build time, e.g.:
//!
//! ```java
//! @SupportedAnnotationTypes("*")
//! public class PacketTranslatorProcessor extends ClassProcessor {
//!     public PacketTranslatorProcessor() {
//!         super("org.geysermc.geyser.translator.protocol.Translator");
//!     }
//! }
//! ```
//!
//! This is Java build tooling with **zero runtime behavior** - it does not belong in `core/` at
//! all (the `ap/` module is exactly the kind of platform/build-tooling-specific code this repo's
//! `CLAUDE.md` scopes out, alongside `bootstrap/spigot/`, `bootstrap/fabric/`, etc.). Rust has no
//! annotation-processing equivalent to port; this codebase already achieves the same "discover
//! and register translators" outcome differently, via explicit `pub mod` declarations and manual
//! dispatch tables (see `registry/loader/provider_registry_loader.rs`).
//!
//! The 4 files here are empty marker traits (`pub trait PacketTranslatorProcessor {}`, etc.) that
//! were invented to give the (mis-attributed) Java annotation classes *some* Rust shape, but they
//! have no callers, no implementors, and nothing to usefully implement - marking them dead code
//! by declaring them would add compiling noise, not functionality.
//!
//! Follow-up: none. These can be deleted outright; they are kept here undeclared only to be
//! conservative about not discarding physically-present prior work.

#[cfg(test)]
mod orphan_file_regression_test {
    //! Regression test for the exact bug this module's doc comment describes.
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    /// Files in this directory, intentionally never declared as `pub mod` - see the module doc
    /// comment above (Java compile-time annotation processors with no Rust runtime equivalent).
    const DEFERRED: &[&str] = &[
        "block_entity_processor",
        "collision_remapper_processor",
        "packet_translator_processor",
        "sound_handler_processor",
    ];

    fn dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/util/processor")
    }

    #[test]
    fn every_file_in_dir_is_declared_or_documented_as_deferred() {
        let dir = dir();
        let deferred: HashSet<&str> = DEFERRED.iter().copied().collect();
        let mut undeclared = Vec::new();
        for entry in std::fs::read_dir(&dir).expect("read util/processor dir") {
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
            "found .rs file(s) in util/processor/ that are neither `pub mod` declared nor \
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
