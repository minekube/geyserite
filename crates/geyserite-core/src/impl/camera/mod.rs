//! Orphaned directory - see the module doc comment below before adding
//! `pub mod geyser_camera_position;` here.
//!
//! # History: another instance of the orphaned-directory bug
//!
//! Neither `lib.rs` (for `r#impl`) nor this directory's parent declared any path down to this
//! file, so it sat here, fully unreferenced by any `pub mod` declaration, since it was written -
//! the same silent-orphan bug documented at `crate::item::r#type`, `crate::level::block::r#type`,
//! and `crate::entity::r#type`.
//!
//! # Why this stays undeclared: needs infrastructure that does not exist anywhere in this codebase
//!
//! `geyser_camera_position.rs`'s doc comment ("Ported from: `org/geysermc/geyser/impl/camera/
//! GeyserCameraPosition.java`") does point at a real Java file and location this time. But it
//! `use`s `geyserite_api::bedrock::camera::{CameraEaseType, CameraFade, CameraPosition}` and
//! `bedrock_protocol_rs::types::Vec3` - **none of which exist**. `geyserite-api`'s
//! `bedrock::camera` module (`geyserite-api/src/bedrock/camera.rs`) only contains `GuiElement`;
//! there is no `CameraPosition` trait, `CameraFade`, or `CameraEaseType` type anywhere in this
//! workspace, and `bedrock-protocol-rs::types` has no `Vec3` (the crate uses `Vector3f`
//! instead).
//!
//! Separately, `registry/loader/provider_registry_loader.rs` already has an empty, unimplemented
//! `struct GeyserCameraPositionBuilder;` registered in its provider factory table - it doesn't
//! call into this file either, so declaring this file wouldn't even connect to that registration
//! point without further work.
//!
//! The already-wired, differently-named `crate::camera` module (`camera/position.rs`,
//! `camera/ease_type.rs`, `camera/fade.rs`) provides a parallel, simpler
//! `CameraPositionInstruction`/`CameraEaseType`/`CameraFadeInstruction` implementation with its
//! own `Vec3f` - it's plausible this file predates that module and was meant to be superseded by
//! it, but the two aren't identical in shape, so this isn't a confirmed duplicate the way
//! `entity/type/leashable.rs` was - just an orphan blocked on real missing API infrastructure.
//!
//! Follow-up: either port the missing `geyserite_api::bedrock::camera::CameraPosition` trait
//! (and `CameraFade`, `CameraEaseType`) matching the real Java `api/.../CameraPosition.java`
//! interface, and a `bedrock_protocol_rs::types::Vec3`, then wire this file in and connect it to
//! `GeyserCameraPositionBuilder`; or confirm `crate::camera::CameraPositionInstruction` already
//! covers this need and delete this file instead.

#[cfg(test)]
mod orphan_file_regression_test {
    //! Regression test for the exact bug this module's doc comment describes.
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    const DEFERRED: &[&str] = &["geyser_camera_position"];

    fn dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/impl/camera")
    }

    #[test]
    fn every_file_in_dir_is_declared_or_documented_as_deferred() {
        let dir = dir();
        let deferred: HashSet<&str> = DEFERRED.iter().copied().collect();
        let mut undeclared = Vec::new();
        for entry in std::fs::read_dir(&dir).expect("read impl/camera dir") {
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
            "found .rs file(s) in impl/camera/ that are neither `pub mod` declared nor listed \
             in DEFERRED - this is exactly the silent-orphan bug this test guards against: \
             {undeclared:?}"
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
