//! What the tests of this module share.

use std::sync::{Arc, Mutex};

use serde_json::Value;
use tracing::Level;

use super::log::LogSink;

/// A file of the reference vectors every implementation of the protocol is tested with.
pub fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/external-signaling/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// Keeps what an operator would read.
#[derive(Clone, Default)]
pub struct Logged(Arc<Mutex<Vec<(Level, String)>>>);

impl Logged {
    pub fn sink(&self) -> LogSink {
        let logged = self.0.clone();
        Arc::new(move |level, message| logged.lock().unwrap().push((level, message)))
    }

    pub fn take(&self) -> Vec<(Level, String)> {
        std::mem::take(&mut self.0.lock().unwrap())
    }

    /// The messages of one level that contain a text.
    pub fn at(&self, level: Level, part: &str) -> Vec<String> {
        let logged = self.0.lock().unwrap();
        let matching = logged.iter().filter(|(at, message)| *at == level && message.contains(part));
        matching.map(|(_, message)| message.clone()).collect()
    }
}
