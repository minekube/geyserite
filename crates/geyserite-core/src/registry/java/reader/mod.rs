//! Reads the entries of the registries that the server sends
//!
//! Ported from: org/geysermc/geyser/registry/java/reader/JavaRegistryReader.java
//! Ported from: org/geysermc/geyser/registry/java/reader/RegistryEntryContext.java

use nbtx::Value;

use super::JavaRegistryProvider;
use crate::translator::text::component_from_nbt_tag;
use crate::util::nbt_map::{as_compound, Compound};

/// Reads an entry, which may also be written in the place where it is used
pub type Reader<T> = fn(&Context) -> Result<T, String>;

/// An entry of a registry in NBT
pub struct Context<'a> {
    /// All registries have their keys by now, but values may still be missing
    pub registries: &'a JavaRegistryProvider,
    /// `None` for an entry that isn't in the registry
    pub key: Option<&'a str>,
    /// `None` if the server left it out but Java doesn't have the entry built in
    pub data: Option<&'a Value>,
}

impl<'a> Context<'a> {
    pub fn data(&self) -> Result<&'a Value, String> {
        self.data.ok_or_else(|| "it has no data".to_string())
    }

    pub fn data_as_map(&self) -> Result<&'a Compound, String> {
        as_compound(self.data()?).ok_or_else(|| "it isn't a compound".to_string())
    }

    /// The description as a component in JSON, which is empty if there is none
    pub fn parse_description(&self) -> Result<String, String> {
        component_from_nbt_tag(self.data_as_map()?.get("description")).map_err(|error| error.to_string())
    }
}
