//! Entity translators
//!
//! Ported from: org/geysermc/geyser/translator/entity/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/entity
//!
//! Handles translation of entity data between Java and Bedrock.

pub mod metadata;

pub use metadata::{EntityMetadata, EntityMetadataTranslator, MetadataType};
