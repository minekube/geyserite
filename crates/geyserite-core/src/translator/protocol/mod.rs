//! Protocol translators - packet-level translation
//!
//! Ported from: org/geysermc/geyser/translator/protocol/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/protocol
//!
//! Note: Translator.java is a Java annotation used for reflection-based translator discovery.
//! In Rust, we don't need this annotation - translators are registered directly in the registry.
//! Ported from: org/geysermc/geyser/translator/protocol/Translator.java

pub mod bedrock;
pub mod java;
pub mod packet_translator;

pub use packet_translator::PacketTranslator;

// Re-export common types
// pub use bedrock::*;
// pub use java::*;
