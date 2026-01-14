//! Mappings file version readers
//!
//! Ported from: org/geysermc/geyser/registry/mappings/versions/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/mappings/versions

pub mod mappings_reader;
pub mod mappings_reader_v1;

pub use mappings_reader::MappingsReader;
pub use mappings_reader_v1::MappingsReaderV1;
