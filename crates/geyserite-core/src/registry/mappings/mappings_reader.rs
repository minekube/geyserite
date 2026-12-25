//! Reads one kind of custom content from a mappings file
//!
//! Ported from: org/geysermc/geyser/registry/mappings/MappingsReader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/MappingsReader.java

use std::fmt::Display;

use serde_json::{Map, Value};
use uuid::Uuid;

/// Uses a mapping, or says why it can't be used
pub type Consumer<'a, K, V> = &'a mut dyn FnMut(K, V) -> Result<(), String>;

pub trait MappingsReader<K, V>: Send + Sync {
    /// Reads all mappings. One that is wrong must not stop the others.
    fn read(&self, context: &mut Context<'_, K, V>);
}

/// The mappings of a file and what happens with them
pub struct Context<'a, K, V> {
    mappings: &'a Map<String, Value>,
    /// The resource pack that belongs to the mappings, if the file names one
    pub pack_uuid: Option<Uuid>,
    consumer: Consumer<'a, K, V>,
    error_consumer: &'a mut dyn FnMut(String),
}

impl<'a, K, V> Context<'a, K, V> {
    pub fn new(
        mappings: &'a Map<String, Value>,
        pack_uuid: Option<Uuid>,
        consumer: Consumer<'a, K, V>,
        error_consumer: &'a mut dyn FnMut(String),
    ) -> Self {
        Self { mappings, pack_uuid, consumer, error_consumer }
    }

    /// The mappings by their key. They are sorted, so it doesn't depend on the order in the file
    /// which of two that don't go together is used.
    ///
    /// Ported from: `MappingsReader.Context.forEachMapping`
    pub fn sorted_mappings(&self) -> Vec<(&'a String, &'a Value)> {
        let mut mappings: Vec<_> = self.mappings.iter().collect();
        mappings.sort_unstable_by_key(|(key, _)| *key);
        mappings
    }

    /// The error is for the reader to report, together with the key in the file
    pub fn accept(&mut self, key: K, value: V) -> Result<(), String> {
        (self.consumer)(key, value)
    }

    /// Tells the owner of the server what is wrong in the file
    pub fn report_error(&mut self, error: impl Display) {
        (self.error_consumer)(error.to_string());
    }
}

/// What a reader makes of the mappings, and its errors
#[cfg(test)]
pub(crate) fn read_all<K, V>(reader: &dyn MappingsReader<K, V>, mappings: &Value) -> (Vec<(K, V)>, Vec<String>) {
    let (mut found, mut errors) = (Vec::new(), Vec::new());
    let mut consumer = |key, value| {
        found.push((key, value));
        Ok(())
    };
    let mut error_consumer = |error| errors.push(error);
    let mappings = mappings.as_object().unwrap();
    reader.read(&mut Context::new(mappings, None, &mut consumer, &mut error_consumer));
    (found, errors)
}
