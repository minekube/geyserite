//! Orphaned directory - see the module doc comment below before adding `pub mod X;` for any
//! file here to `event/mod.rs`.
//!
//! # History: another instance of the orphaned-directory bug
//!
//! `event/mod.rs` never declared `pub mod subscribe;`. This directory's 1 file has sat here,
//! fully unreferenced by any `pub mod` declaration, since it was written - the same silent-orphan
//! bug documented at `crate::item::r#type`, `crate::level::block::r#type`, and
//! `crate::entity::r#type`.
//!
//! # Why this stays undeclared: mis-attributed path, and superseded by design
//!
//! `event_subscriber.rs` claims "Ported from: `org/geysermc/geyser/event/subscribe/
//! EventSubscriber.java`" - **that package does not exist.** The real Java `EventSubscriber`
//! lives at `api/src/main/java/org/geysermc/geyser/api/event/EventSubscriber.java`:
//!
//! ```java
//! public interface EventSubscriber<R extends EventRegistrar, T extends Event>
//!         extends OwnedSubscriber<R, T> {
//! }
//! ```
//!
//! `event/mod.rs`'s own top-of-file comment already documents why this isn't ported as-is:
//!
//! > Note: Java's GeyserEventSubscriber is part of the event system's internal implementation
//! > that tracks subscriptions with post-order and cancellation support. In Rust, our simplified
//! > event bus handles subscriptions directly. A more sophisticated implementation could add
//! > post-order priorities and cancellation support if needed.
//!
//! This directory's `event_subscriber.rs` defines a simpler, unrelated
//! `trait EventSubscriber<T> { fn on_event(&self, event: &T); }` that doesn't correspond to the
//! real 2-generic-parameter, `OwnedSubscriber`-based interface, and nothing in this codebase
//! implements or calls it - `GeyserEventBus` (in this same `event/mod.rs`) subscribes via plain
//! closures (`Fn(&E) + Send + Sync`) instead.
//!
//! Follow-up: if post-order priority / cancellable / unsubscribable subscriptions are ever
//! needed, port the real `EventSubscriber`/`OwnedSubscriber` interfaces from the `api/` module
//! referenced above, matching their actual shape - not this file's simplified guess.

#[cfg(test)]
mod orphan_file_regression_test {
    //! Regression test for the exact bug this module's doc comment describes.
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    const DEFERRED: &[&str] = &["event_subscriber"];

    fn dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/event/subscribe")
    }

    #[test]
    fn every_file_in_dir_is_declared_or_documented_as_deferred() {
        let dir = dir();
        let deferred: HashSet<&str> = DEFERRED.iter().copied().collect();
        let mut undeclared = Vec::new();
        for entry in std::fs::read_dir(&dir).expect("read event/subscribe dir") {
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
            "found .rs file(s) in event/subscribe/ that are neither `pub mod` declared nor \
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

    #[test]
    fn no_sibling_bus_directory_exists() {
        // event/bus/event_bus.rs was a byte-for-byte duplicate of the already-wired
        // event/event_bus.rs, orphaned by the same undeclared-directory bug this module
        // documents. It was deleted (not deferred) since it added nothing over the live file.
        // Guard against it coming back.
        let sibling = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/event/bus");
        assert!(
            !sibling.exists(),
            "found crates/geyserite-core/src/event/bus/ - this was a dead byte-for-byte \
             duplicate of the already-wired event/event_bus.rs and was deleted; don't recreate it"
        );
    }
}
