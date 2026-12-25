//! Remembers which code of conduct each player has accepted.
//!
//! Ported from: org/geysermc/geyser/util/CodeOfConductManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/CodeOfConductManager.java

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use geyserite_api::{EventBus, ServerCodeOfConductEvent, SessionAcceptCodeOfConductEvent};
use parking_lot::Mutex;
use tracing::{debug, error};

use crate::event::GeyserEventBus;
use crate::session::GeyserSession;

const FILE: &str = "cache/codeofconducts.json";

pub struct CodeOfConductManager {
    file: PathBuf,
    accepted: Mutex<Accepted>,
}

#[derive(Default)]
struct Accepted {
    /// The hash of the text, by XUID
    players: BTreeMap<String, i32>,
    dirty: bool,
}

impl CodeOfConductManager {
    pub fn load(config_folder: &Path) -> Self {
        let file = config_folder.join(FILE);
        let mut accepted = Accepted::default();
        if file.is_file() {
            debug!("Loading codeofconducts.json");
            let read = fs::read(&file).map_err(anyhow::Error::from).and_then(|json| Ok(serde_json::from_slice(&json)?));
            match read {
                Ok(players) => accepted.players = players,
                Err(problem) => error!("Failed to read code of conduct cache! {problem}"),
            }
        } else {
            debug!("codeofconducts.json not found, not loading");
        }
        Self { file, accepted: Mutex::new(accepted) }
    }

    /// Whether the player accepted this text before, or an extension says so.
    pub fn has_accepted(&self, events: &GeyserEventBus, session: &GeyserSession, code_of_conduct: &str) -> bool {
        if let Some(connection) = session.get_arc() {
            let mut event = ServerCodeOfConductEvent::new(Box::new(connection), code_of_conduct.to_owned());
            events.fire(&mut event);
            if event.accepted() {
                return true;
            }
        }
        let accepted = self.accepted.lock();
        session.xuid().is_some_and(|xuid| accepted.players.get(&xuid) == Some(&java_hash(code_of_conduct)))
    }

    /// Remembers that the player accepted this text, unless an extension does.
    pub fn save_accepted(&self, events: &GeyserEventBus, session: &GeyserSession, code_of_conduct: &str) {
        if let Some(connection) = session.get_arc() {
            let mut event = SessionAcceptCodeOfConductEvent::new(Box::new(connection), code_of_conduct.to_owned());
            events.fire(&mut event);
            if event.should_skip_saving() {
                return;
            }
        }
        if let Some(xuid) = session.xuid() {
            let mut accepted = self.accepted.lock();
            accepted.players.insert(xuid, java_hash(code_of_conduct));
            accepted.dirty = true;
        }
    }

    /// Writes the file if something has changed.
    pub fn save(&self) {
        let mut accepted = self.accepted.lock();
        if !accepted.dirty {
            return;
        }
        debug!("Saving codeofconducts.json");
        let json = serde_json::to_vec(&accepted.players).expect("text and numbers serialize");
        let folder = self.file.parent().expect("the file is in a folder");
        match fs::create_dir_all(folder).and_then(|()| fs::write(&self.file, json)) {
            Ok(()) => accepted.dirty = false,
            Err(problem) => error!("Failed to write code of conduct cache! {problem}"),
        }
    }
}

/// `String.hashCode()`, as the file is the one of Java.
fn java_hash(text: &str) -> i32 {
    text.encode_utf16().fold(0, |hash: i32, unit| hash.wrapping_mul(31).wrapping_add(unit.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_api::EventRegistrar;
    use std::sync::Arc;

    async fn player() -> Arc<GeyserSession> {
        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        session.set_xuid("2535".to_owned());
        session
    }

    #[test]
    fn hashes_like_java() {
        assert_eq!(java_hash(""), 0);
        assert_eq!(java_hash("hello"), 99_162_322);
        assert_eq!(java_hash("😀"), 1_772_899);
    }

    #[tokio::test]
    async fn remembers_over_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let (events, session) = (GeyserEventBus::new(), player().await);
        let manager = CodeOfConductManager::load(folder.path());
        assert!(!manager.has_accepted(&events, &session, "Be nice"));
        manager.save_accepted(&events, &session, "Be nice");
        manager.save();

        let manager = CodeOfConductManager::load(folder.path());
        assert!(manager.has_accepted(&events, &session, "Be nice"));
        assert!(!manager.has_accepted(&events, &session, "Be nicer"));
    }

    #[tokio::test]
    async fn extensions_can_do_it_instead() {
        let folder = tempfile::tempdir().unwrap();
        let (events, session) = (GeyserEventBus::new(), player().await);
        events.subscribe(|event: &mut SessionAcceptCodeOfConductEvent| event.skip_saving());
        events.subscribe(|event: &mut ServerCodeOfConductEvent| {
            if event.code_of_conduct() == "Known" {
                event.accept();
            }
        });
        let manager = CodeOfConductManager::load(folder.path());
        manager.save_accepted(&events, &session, "Be nice");
        assert!(!manager.has_accepted(&events, &session, "Be nice"));
        assert!(manager.has_accepted(&events, &session, "Known"));
    }
}
