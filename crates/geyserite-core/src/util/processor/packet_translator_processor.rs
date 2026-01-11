//! Packet translator processor annotation marker
//!
//! Ported from: org/geysermc/geyser/util/processor/PacketTranslatorProcessor.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/processor/PacketTranslatorProcessor.java

/// Packet translator processor annotation (compile-time only in Java)
/// In Rust this is represented as a marker trait
///
/// Ported from: org/geysermc/geyser/util/processor/PacketTranslatorProcessor.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/processor/PacketTranslatorProcessor.java
pub trait PacketTranslatorProcessor {}
