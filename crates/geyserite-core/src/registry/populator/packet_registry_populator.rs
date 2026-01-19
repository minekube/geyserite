//! Packet registry populator
//!
//! Ported from: org/geysermc/geyser/registry/populator/PacketRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/PacketRegistryPopulator.java
//!
//! In Java Geyser, this uses reflection to find all @Translator annotated classes
//! and register them with the packet translator registries.
//!
//! In Rust Geyserite, translators are called statically (e.g., `JavaSetHealthTranslator::translate()`)
//! rather than through a dynamic registry. This is more idiomatic for Rust and provides
//! better compile-time guarantees.
//!
//! This module is kept for compatibility but the actual translator dispatch happens
//! directly in the packet handling code.

/// Populates the packet translator registries
///
/// In the current Rust architecture, translators are invoked statically rather than
/// through a dynamic registry. This function serves as an initialization point
/// and logs the translator registration status.
pub fn populate() {
    // Register Java packet translators
    register_java_translators();

    // Register Bedrock packet translators
    register_bedrock_translators();
}

fn register_java_translators() {
    // Java translators are called statically in the packet handling code.
    // See crates/geyserite-core/src/translator/protocol/java/ for implementations.
    tracing::debug!("Java packet translators ready (static dispatch)");
}

fn register_bedrock_translators() {
    // Bedrock translators are called statically in the packet handling code.
    // See crates/geyserite-core/src/translator/protocol/bedrock/ for implementations.
    tracing::debug!("Bedrock packet translators ready (static dispatch)");
}
