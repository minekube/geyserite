//! Java registry data translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaRegistryDataTranslator.java

pub use geyserite_protocol_java::packets::clientbound::RegistryEntry;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// The entries of a registry, or a part of them
#[derive(Debug, Clone)]
pub struct ClientboundRegistryDataPacket {
    /// Like `minecraft:worldgen/biome`
    pub registry_id: String,
    pub entries: Vec<RegistryEntry>,
}

pub struct JavaRegistryDataTranslator;

impl PacketTranslator<ClientboundRegistryDataPacket> for JavaRegistryDataTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRegistryDataPacket) {
        session.java_registry_cache().load_registry_data(packet.registry_id, packet.entries);
    }
}
