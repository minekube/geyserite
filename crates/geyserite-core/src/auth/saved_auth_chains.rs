//! The Microsoft logins that are kept between restarts
//!
//! Ported from: org/geysermc/geyser/GeyserImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/GeyserImpl.java
//!
//! Only for the players named in `saved-user-logins`. The file is the one of a Java Geyser. MinecraftAuth writes
//! the logins in it in a form of its own, which [`JavaAuthManager::from_json`] reads as well. Once a player has
//! joined, their login is there in ours.
//!
//! [`JavaAuthManager::from_json`]: geyserite_minecraft_auth::JavaAuthManager::from_json

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use parking_lot::Mutex;

use crate::constants::SAVED_AUTH_CHAINS_FILE;
use crate::erosion::off_workers;
use crate::util::file_utils::write_private;

pub struct SavedAuthChains {
    /// Only one writes at a time, and nobody waits for that to read the logins
    file: Mutex<PathBuf>,
    chains: Mutex<HashMap<String, String>>,
}

impl SavedAuthChains {
    /// Reads the logins, and forgets those of players who aren't in the config anymore
    pub fn load(folder: &Path, players: &[String]) -> Self {
        let file = folder.join(SAVED_AUTH_CHAINS_FILE);
        let mut chains: HashMap<String, String> = match fs::read_to_string(&file) {
            Ok(json) => serde_json::from_str(&json).unwrap_or_else(|error| {
                // Its text could contain a login
                let (line, column) = (error.line(), error.column());
                tracing::error!(
                    "Cannot load saved user tokens! {:?} in line {line}, column {column}",
                    error.classify()
                );
                keep_broken(&file);
                HashMap::new()
            }),
            Err(error) => {
                if error.kind() != std::io::ErrorKind::NotFound {
                    tracing::error!("Cannot load saved user tokens! {error}");
                }
                HashMap::new()
            }
        };
        let saved = chains.len();
        chains.retain(|player, _| players.contains(player));
        let removed = chains.len() < saved;
        let this = Self { file: Mutex::new(file), chains: Mutex::new(chains) };
        if removed {
            this.write();
        }
        this
    }

    pub fn get(&self, player: &str) -> Option<String> {
        self.chains.lock().get(player).cloned()
    }

    pub fn insert(&self, player: &str, chain: String) {
        let old = self.chains.lock().insert(player.to_owned(), chain.clone());
        if old != Some(chain) {
            self.write();
        }
    }

    fn write(&self) {
        let write = || {
            let file = self.file.lock();
            // Only now, so that the last one who writes also has the newest logins
            let json = serde_json::to_vec(&*self.chains.lock()).expect("texts can be written as JSON");
            // They are as good as a password
            write_private(&file, &json)
        };
        if let Err(error) = off_workers(write) {
            tracing::error!("Unable to write saved refresh tokens! {error}");
        }
    }
}

/// The next login writes the file again. In Java a broken one stays as it is, so that somebody can still repair it.
fn keep_broken(file: &Path) {
    let free = (1..).map(|number| match number {
        1 => format!("{SAVED_AUTH_CHAINS_FILE}.broken"),
        _ => format!("{SAVED_AUTH_CHAINS_FILE}.broken-{number}"),
    });
    let kept =
        free.map(|name| file.with_file_name(name)).find(|path| !path.exists()).expect("there is always a free number");
    match fs::rename(file, &kept) {
        Ok(()) => tracing::error!("It is now {}. Once it is repaired, give it its old name again", kept.display()),
        Err(error) => tracing::error!("Unable to keep it under another name! {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_logins_of_the_players_in_the_config() {
        let folder = tempfile::tempdir().unwrap();
        let players = ["Alex".to_owned(), "Steve".to_owned()];
        let chains = SavedAuthChains::load(folder.path(), &players);
        assert_eq!(chains.get("Alex"), None);
        chains.insert("Alex", "a".into());
        chains.insert("Steve", "s".into());

        let chains = SavedAuthChains::load(folder.path(), &players[..1]);
        assert_eq!(chains.get("Alex").as_deref(), Some("a"));
        assert_eq!(chains.get("Steve"), None);
        // Steve is gone from the file as well
        assert_eq!(SavedAuthChains::load(folder.path(), &players).get("Steve"), None);
    }

    #[test]
    fn nobody_waits_for_the_disk_to_read_a_login() {
        let folder = tempfile::tempdir().unwrap();
        let players = ["Alex".to_owned()];
        let chains = SavedAuthChains::load(folder.path(), &players);
        std::thread::scope(|scope| {
            // As if somebody else is writing
            let writing = chains.file.lock();
            scope.spawn(|| chains.insert("Alex", "a".into()));
            let start = std::time::Instant::now();
            while chains.chains.try_lock().and_then(|chains| chains.get("Alex").cloned()).is_none() {
                assert!(start.elapsed().as_secs() < 10, "the login can't be read");
                std::thread::yield_now();
            }
            drop(writing);
        });
        assert_eq!(SavedAuthChains::load(folder.path(), &players).get("Alex").as_deref(), Some("a"));
    }

    #[test]
    fn a_broken_file_is_no_login_and_is_kept() {
        let folder = tempfile::tempdir().unwrap();
        let players = ["Alex".to_owned()];
        let read = |name: &str| fs::read_to_string(folder.path().join(name)).unwrap();
        for (broken, kept) in [("{", "saved-auth-chains.json.broken"), ("[", "saved-auth-chains.json.broken-2")] {
            fs::write(folder.path().join(SAVED_AUTH_CHAINS_FILE), broken).unwrap();
            let chains = SavedAuthChains::load(folder.path(), &players);
            assert_eq!(chains.get("Alex"), None);
            chains.insert("Alex", "a".into());
            assert_eq!(read(kept), broken);
            assert_eq!(SavedAuthChains::load(folder.path(), &players).get("Alex").as_deref(), Some("a"));
        }
        assert_eq!(read("saved-auth-chains.json.broken"), "{");
    }
}
