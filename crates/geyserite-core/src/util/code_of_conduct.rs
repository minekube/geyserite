//! Remembers which players accepted the code of conduct of a server
//!
//! Ported from: org/geysermc/geyser/util/CodeOfConductManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/CodeOfConductManager.java

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use geyserite_api::event::bedrock::SessionAcceptCodeOfConductEvent;
use geyserite_api::event::java::ServerCodeOfConductEvent;
use geyserite_api::EventBus;
use parking_lot::Mutex;

use crate::event::GeyserEventBus;
use crate::session::lifecycle::SessionConnection;
use crate::session::GeyserSession;
use crate::util::background::in_background;

const SAVE_INTERVAL: Duration = Duration::from_secs(5 * 60);

pub struct CodeOfConductManager {
    /// Only one writes at a time, and no player waits for that
    path: Mutex<PathBuf>,
    accepted: Mutex<Accepted>,
}

#[derive(Default)]
struct Accepted {
    /// The hash of the code of conduct that each player accepted last, by XUID
    hashes: HashMap<String, i32>,
    changed: bool,
}

impl CodeOfConductManager {
    /// Reads what was saved, and saves it from now on
    pub fn load(config_folder: &Path) -> Arc<Self> {
        let manager = Arc::new(Self::read(config_folder));
        let saver = manager.clone();
        tokio::spawn(async move {
            loop {
                let saver = saver.clone();
                let _ = in_background(move || saver.save()).await;
                tokio::time::sleep(SAVE_INTERVAL).await;
            }
        });
        manager
    }

    fn read(config_folder: &Path) -> Self {
        let path = config_folder.join("cache").join("codeofconducts.json");
        let mut accepted = Accepted::default();
        if path.is_file() {
            let read = std::fs::read(&path).map_err(|error| error.to_string());
            match read.and_then(|data| serde_json::from_slice(&data).map_err(|error| error.to_string())) {
                Ok(hashes) => accepted.hashes = hashes,
                Err(error) => tracing::error!("Failed to read code of conduct cache! {error}"),
            }
        }
        Self { path: Mutex::new(path), accepted: Mutex::new(accepted) }
    }

    pub fn has_accepted(&self, events: &GeyserEventBus, session: &Arc<GeyserSession>, code_of_conduct: &str) -> bool {
        let connection = Box::new(SessionConnection::new(session.clone()));
        let mut event = ServerCodeOfConductEvent::new(connection, code_of_conduct.to_string());
        events.fire(&mut event);
        let hash = self.accepted.lock().hashes.get(&session.xuid().unwrap_or_default()).copied();
        event.accepted() || hash.unwrap_or_default() == hash_code(code_of_conduct)
    }

    pub fn save_accepted(&self, events: &GeyserEventBus, session: &Arc<GeyserSession>, code_of_conduct: &str) {
        let connection = Box::new(SessionConnection::new(session.clone()));
        let mut event = SessionAcceptCodeOfConductEvent::new(connection, code_of_conduct.to_string());
        events.fire(&mut event);
        if !event.should_skip_saving() {
            let mut accepted = self.accepted.lock();
            accepted.hashes.insert(session.xuid().unwrap_or_default(), hash_code(code_of_conduct));
            accepted.changed = true;
        }
    }

    pub fn save(&self) {
        let path = self.path.lock();
        let hashes = {
            let mut accepted = self.accepted.lock();
            if !std::mem::take(&mut accepted.changed) {
                return;
            }
            accepted.hashes.clone()
        };
        let write = || {
            std::fs::create_dir_all(path.parent().unwrap_or(Path::new("")))?;
            std::fs::write(&*path, serde_json::to_string(&hashes)?)
        };
        if let Err(error) = write() {
            tracing::error!("Failed to write code of conduct cache! {error}");
            self.accepted.lock().changed = true;
        }
    }
}

/// Ported from: `String.hashCode`
fn hash_code(text: &str) -> i32 {
    text.encode_utf16().fold(0i32, |hash, unit| hash.wrapping_mul(31).wrapping_add(i32::from(unit)))
}

#[cfg(test)]
mod tests {
    use geyserite_api::event::EventRegistrar;

    use super::*;

    #[test]
    fn the_hash_is_the_one_of_java() {
        assert_eq!(hash_code(""), 0);
        assert_eq!(hash_code("hello"), 99162322);
        // Two UTF-16 units
        assert_eq!(hash_code("\u{1F600}"), 0xD83D * 31 + 0xDE00);
    }

    #[tokio::test]
    async fn an_accepted_code_of_conduct_is_still_known_after_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let session = GeyserSession::shared_for_test().await;
        let events = GeyserEventBus::new();
        let manager = CodeOfConductManager::read(folder.path());
        assert!(!manager.has_accepted(&events, &session, "Be nice!"));
        manager.save_accepted(&events, &session, "Be nice!");
        assert!(manager.has_accepted(&events, &session, "Be nice!"));
        assert!(!manager.has_accepted(&events, &session, "Be very nice!"));
        manager.save();
        assert!(CodeOfConductManager::read(folder.path()).has_accepted(&events, &session, "Be nice!"));
    }

    #[tokio::test]
    async fn what_could_not_be_saved_is_saved_later() {
        let folder = tempfile::tempdir().unwrap();
        let session = GeyserSession::shared_for_test().await;
        let events = GeyserEventBus::new();
        let manager = CodeOfConductManager::read(folder.path());
        manager.save_accepted(&events, &session, "Be nice!");
        // Its folder can't be made
        let cache = folder.path().join("cache");
        std::fs::write(&cache, "").unwrap();
        manager.save();
        std::fs::remove_file(cache).unwrap();
        manager.save();
        assert!(CodeOfConductManager::read(folder.path()).has_accepted(&events, &session, "Be nice!"));
    }

    #[tokio::test]
    async fn extensions_decide_what_is_accepted_and_saved() {
        let session = GeyserSession::shared_for_test().await;
        let events = GeyserEventBus::new();
        events.subscribe(|event: &mut ServerCodeOfConductEvent| {
            if event.code_of_conduct() == "known" {
                event.accept();
            }
        });
        events.subscribe(|event: &mut SessionAcceptCodeOfConductEvent| event.skip_saving());
        let manager = CodeOfConductManager::read(Path::new("/nonexistent"));
        assert!(manager.has_accepted(&events, &session, "known"));
        manager.save_accepted(&events, &session, "other");
        assert!(!manager.has_accepted(&events, &session, "other"));
    }
}
