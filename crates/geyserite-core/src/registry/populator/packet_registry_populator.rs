//! Packet registry populator
//!
//! Ported from: org/geysermc/geyser/registry/populator/PacketRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/PacketRegistryPopulator.java

use crate::registry::Registries;

/// Populates the packet translator registries
///
/// In Java, this uses reflection to find all @Translator annotated classes.
/// In Rust, we manually register each translator.
pub fn populate() {
    // Register Java packet translators
    register_java_translators();

    // Register Bedrock packet translators
    register_bedrock_translators();
}

fn register_java_translators() {
    // TODO: Register Java packet translators as they are ported
    // Example:
    // Registries::java_packet_translators().register::<SetHealthPacket, JavaSetHealthTranslator>();

    tracing::debug!("Java packet translators registered");
}

fn register_bedrock_translators() {
    // TODO: Register Bedrock packet translators as they are ported
    // Example:
    // Registries::bedrock_packet_translators().register::<InteractPacket, BedrockInteractTranslator>();

    tracing::debug!("Bedrock packet translators registered");
}
