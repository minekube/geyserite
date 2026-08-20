//! Orphaned directory - see `camera/mod.rs`'s doc comment before adding `pub mod camera;` here
//! or `pub mod r#impl;` to `lib.rs`.
//!
//! # History: another instance of the orphaned-directory bug
//!
//! `lib.rs` never declared `pub mod r#impl;` (`impl` is a keyword, so referencing this directory
//! as a module always requires the `r#impl` raw-identifier spelling, regardless of the
//! directory's literal name - the same rule documented at `crate::item::r#type`). This
//! directory (just the `camera/` subdirectory, 1 file) has sat here, fully unreferenced by any
//! `pub mod` declaration, since it was written - the same silent-orphan bug documented at
//! `crate::item::r#type`, `crate::level::block::r#type`, and `crate::entity::r#type`.

pub mod camera;
