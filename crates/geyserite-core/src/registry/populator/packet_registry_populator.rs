//! Packet registry populator
//!
//! Ported from:
//! - org/geysermc/geyser/registry/populator/PacketRegistryPopulator.java
//! - org/geysermc/geyser/util/AnnotationUtils.java (compile-time/static-dispatch equivalent)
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
//!
//! # Wiring note (registry-audit pass)
//!
//! Unlike `CustomBlockRegistryPopulator`/`CustomSkullRegistryPopulator`/
//! `DataComponentRegistryPopulator`/`TagRegistryPopulator` (each a documented no-op blocked on
//! real, currently-unported functionality and deliberately left uncalled - see their own doc
//! comments), this `populate()` is not a placeholder for missing logic: the job it does in Java
//! (discover and register translators) is already fully and permanently done in this port by
//! static dispatch throughout `translator::protocol::java`/`translator::protocol::bedrock`. Its
//! body doing nothing but log two debug lines *is* the completed Rust equivalent, not an
//! unfinished stub. Calling it from `Registries::populate()` (matching Java's
//! `Registries.populate()`, whose first line is `PacketRegistryPopulator.populate();`) costs
//! nothing behaviorally and closes the "declared but never called" audit finding honestly, since
//! there is no missing functionality being masked by doing so.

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
