//! Orphaned directory - see the module doc comment below before adding `pub mod X;` for any
//! file here to `session/mod.rs`.
//!
//! # History: another instance of the orphaned-directory bug
//!
//! `session/mod.rs` never declared `pub mod event;`. This directory's 1 file has sat here, fully
//! unreferenced by any `pub mod` declaration, since it was written - the same silent-orphan bug
//! documented at `crate::item::r#type`, `crate::level::block::r#type`, and `crate::entity::r#type`.
//!
//! # Why this stays undeclared: mis-attributed path, and shape doesn't match the real event system
//!
//! `session_join_event.rs` claims "Ported from: `org/geysermc/geyser/session/event/
//! SessionJoinEvent.java`" - **that package does not exist.** The real Java `SessionJoinEvent`
//! lives at `api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionJoinEvent.java` -
//! it's a public API event, not internal session state:
//!
//! ```java
//! public final class SessionJoinEvent extends ConnectionEvent {
//!     public SessionJoinEvent(@NonNull GeyserConnection connection) { super(connection); }
//! }
//! ```
//!
//! This crate already has a real, wired event system matching that `ConnectionEvent` base
//! (`crate::event::connection::ConnectionEvent`, a trait requiring `connection_id() -> u64`,
//! already implemented by `BedrockPingEvent` and fired through `GeyserEventBus`). This
//! directory's `session_join_event.rs` instead defines an unrelated
//! `struct SessionJoinEvent<'a> { pub session: &'a GeyserSession }` that implements no event
//! trait and has no relationship to the real `ConnectionEvent`-based shape.
//!
//! Separately: `translator/protocol/bedrock/set_local_player_as_initialized.rs` (the real
//! Bedrock-side call site, matching Java's `UpstreamPacketHandler`) has a comment acknowledging
//! `SessionJoinEvent` is not actually fired yet ("Event firing is handled internally when
//! appropriate" - i.e., it isn't). That is a real, tracked gap, but fixing it means porting a
//! new `SessionJoinEvent` struct matching the real `ConnectionEvent` trait shape and wiring a
//! `.fire()` call at that translator - a feature-completion task, not a matter of declaring this
//! already-mis-shaped orphaned file.
//!
//! Follow-up: port a `SessionJoinEvent` implementing `crate::event::connection::ConnectionEvent`
//! (see `BedrockPingEvent` in `event/connection.rs` for the pattern) and fire it from
//! `set_local_player_as_initialized.rs` once the player is confirmed joined; delete this file
//! rather than reusing it, since its shape doesn't match.

#[cfg(test)]
mod orphan_file_regression_test {
    //! Regression test for the exact bug this module's doc comment describes.
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    const DEFERRED: &[&str] = &["session_join_event"];

    fn dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/session/event")
    }

    #[test]
    fn every_file_in_dir_is_declared_or_documented_as_deferred() {
        let dir = dir();
        let deferred: HashSet<&str> = DEFERRED.iter().copied().collect();
        let mut undeclared = Vec::new();
        for entry in std::fs::read_dir(&dir).expect("read session/event dir") {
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
            "found .rs file(s) in session/event/ that are neither `pub mod` declared nor \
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
