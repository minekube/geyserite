//! Packet registry for Java protocol
//!
//! Ported from: org/geysermc/mcprotocollib/network/packet/PacketRegistry.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/network/packet/PacketRegistry.java
//!
//! This module provides packet registration and lookup by ID or type.
//! Packet IDs are assigned at registration time, not stored in packet structs.

use std::any::{Any, TypeId};
use std::collections::HashMap;

use bytes::{Bytes, BytesMut};

use crate::error::Result;
use crate::memory;

/// Trait for Java protocol packets
///
/// Based on MCProtocolLib's MinecraftPacket interface.
/// Packets only know how to serialize/deserialize themselves - no packet IDs.
pub trait MinecraftPacket: Send + Sync + Any + 'static {
    /// Serialize the packet to bytes
    fn serialize(&self, buf: &mut BytesMut);

    /// Deserialize the packet from bytes
    fn deserialize(buf: &mut Bytes) -> Result<Self>
    where
        Self: Sized;

    /// Whether this packet should run on the game thread (for async handling)
    ///
    /// Matches Java: `Packet.shouldRunOnGameThread()` in MCProtocolLib defaults to `false`
    /// (see `network/packet/Packet.java`). Geyserite is a protocol translator, not a full
    /// Minecraft server - it has no "game thread" vs "Netty thread" split, and no packet
    /// implementation overrides this method, so the value is currently inert. Kept matching
    /// Java's default for correctness if a caller is added later.
    fn should_run_on_game_thread(&self) -> bool {
        false
    }
}

/// Type-erased packet for storage in registry
pub type BoxedPacket = Box<dyn Any + Send + Sync>;

/// Factory function for creating packets from bytes
pub type DeserializeFn = fn(&mut Bytes) -> Result<BoxedPacket>;

/// Writes a packet, which must have the type of the definition
pub type SerializeFn = fn(&(dyn Any + Send + Sync), &mut BytesMut);

/// Packet definition holding ID and factory
pub struct PacketDefinition {
    /// Packet ID (assigned by registry)
    id: i32,
    /// TypeId for runtime type checking
    type_id: TypeId,
    /// Name for debugging
    name: &'static str,
    /// Factory function to deserialize the packet
    deserialize: DeserializeFn,
    /// Writes a packet of this definition
    serialize: SerializeFn,
}

impl PacketDefinition {
    /// Get the packet ID
    pub fn id(&self) -> i32 {
        self.id
    }

    /// Get the type ID
    pub fn type_id(&self) -> TypeId {
        self.type_id
    }

    /// Get the packet name
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Create a new packet instance from bytes
    pub fn new_instance(&self, buf: &mut Bytes) -> Result<BoxedPacket> {
        let packet = memory::limited(|| (self.deserialize)(buf))?;
        // Ported from: `PacketCodec.decode`
        if !buf.is_empty() {
            return Err(crate::error::JavaProtocolError::Decoding(format!(
                "Packet {} not fully read, {} bytes are left",
                self.name,
                buf.len()
            )));
        }
        Ok(packet)
    }

    /// Writes a packet that this definition has created
    pub fn write(&self, packet: &BoxedPacket, buf: &mut BytesMut) {
        (self.serialize)(packet.as_ref(), buf);
    }
}

/// Packet registry for a specific protocol state
///
/// Based on MCProtocolLib's PacketRegistry class.
pub struct PacketRegistry {
    /// Serverbound packets (client → server)
    serverbound: HashMap<i32, PacketDefinition>,
    /// Clientbound packets (server → client)
    clientbound: HashMap<i32, PacketDefinition>,

    /// Reverse lookup: TypeId → packet ID for serverbound
    serverbound_ids: HashMap<TypeId, i32>,
    /// Reverse lookup: TypeId → packet ID for clientbound
    clientbound_ids: HashMap<TypeId, i32>,
}

impl PacketRegistry {
    /// Create a new empty registry
    pub fn new() -> Self {
        Self {
            serverbound: HashMap::new(),
            clientbound: HashMap::new(),
            serverbound_ids: HashMap::new(),
            clientbound_ids: HashMap::new(),
        }
    }

    /// Register a serverbound packet definition
    pub fn register_serverbound(&mut self, def: PacketDefinition) {
        let id = def.id;
        let type_id = def.type_id;
        self.serverbound_ids.insert(type_id, id);
        self.serverbound.insert(id, def);
    }

    /// Register a clientbound packet definition
    pub fn register_clientbound(&mut self, def: PacketDefinition) {
        let id = def.id;
        let type_id = def.type_id;
        self.clientbound_ids.insert(type_id, id);
        self.clientbound.insert(id, def);
    }

    /// Create a clientbound packet from ID and bytes
    pub fn create_clientbound_packet(&self, id: i32, buf: &mut Bytes) -> Result<BoxedPacket> {
        let def = self.clientbound.get(&id).ok_or({
            crate::error::JavaProtocolError::UnknownPacket(id)
        })?;
        def.new_instance(buf)
    }

    /// Create a serverbound packet from ID and bytes
    pub fn create_serverbound_packet(&self, id: i32, buf: &mut Bytes) -> Result<BoxedPacket> {
        let def = self.serverbound.get(&id).ok_or({
            crate::error::JavaProtocolError::UnknownPacket(id)
        })?;
        def.new_instance(buf)
    }

    /// Get the clientbound packet ID for a type
    pub fn get_clientbound_id<T: 'static>(&self) -> Option<i32> {
        self.clientbound_ids.get(&TypeId::of::<T>()).copied()
    }

    /// Get the serverbound packet ID for a type
    pub fn get_serverbound_id<T: 'static>(&self) -> Option<i32> {
        self.serverbound_ids.get(&TypeId::of::<T>()).copied()
    }

    /// Get clientbound packet definition by ID
    pub fn get_clientbound_definition(&self, id: i32) -> Option<&PacketDefinition> {
        self.clientbound.get(&id)
    }

    /// Get serverbound packet definition by ID
    pub fn get_serverbound_definition(&self, id: i32) -> Option<&PacketDefinition> {
        self.serverbound.get(&id)
    }

    /// Get the name of a clientbound packet by ID
    pub fn get_clientbound_name(&self, id: i32) -> Option<&'static str> {
        self.clientbound.get(&id).map(|d| d.name)
    }

    /// Get the name of a serverbound packet by ID
    pub fn get_serverbound_name(&self, id: i32) -> Option<&'static str> {
        self.serverbound.get(&id).map(|d| d.name)
    }
}

impl Default for PacketRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Builder for creating a PacketRegistry with auto-incrementing IDs
///
/// Based on MCProtocolLib's MinecraftPacketRegistry class.
/// Registration order determines packet IDs.
pub struct MinecraftPacketRegistryBuilder {
    /// Clientbound packet definitions being built
    clientbound_packets: Vec<PacketDefinition>,
    /// Serverbound packet definitions being built
    serverbound_packets: Vec<PacketDefinition>,
    /// Next clientbound ID to assign
    next_clientbound_id: i32,
    /// Next serverbound ID to assign
    next_serverbound_id: i32,
}

impl MinecraftPacketRegistryBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self {
            clientbound_packets: Vec::new(),
            serverbound_packets: Vec::new(),
            next_clientbound_id: 0,
            next_serverbound_id: 0,
        }
    }

    /// Register a clientbound packet type
    ///
    /// The packet ID is automatically assigned based on registration order.
    pub fn register_clientbound<T: MinecraftPacket>(mut self) -> Self {
        let id = self.next_clientbound_id;
        self.next_clientbound_id += 1;

        let def = PacketDefinition {
            id,
            type_id: TypeId::of::<T>(),
            name: std::any::type_name::<T>(),
            deserialize: |buf| Ok(Box::new(T::deserialize(buf)?)),
            serialize: |packet, buf| {
                let packet = packet.downcast_ref::<T>().expect("the type of the definition");
                packet.serialize(buf);
            },
        };

        self.clientbound_packets.push(def);
        self
    }

    /// Skip N clientbound packet IDs
    ///
    /// Use this to maintain correct packet ID ordering when skipping
    /// over packet types that don't need to be parsed.
    pub fn skip_clientbound(mut self, count: i32) -> Self {
        self.next_clientbound_id += count;
        self
    }

    /// Register a serverbound packet type
    ///
    /// The packet ID is automatically assigned based on registration order.
    pub fn register_serverbound<T: MinecraftPacket>(mut self) -> Self {
        let id = self.next_serverbound_id;
        self.next_serverbound_id += 1;

        let def = PacketDefinition {
            id,
            type_id: TypeId::of::<T>(),
            name: std::any::type_name::<T>(),
            deserialize: |buf| Ok(Box::new(T::deserialize(buf)?)),
            serialize: |packet, buf| {
                let packet = packet.downcast_ref::<T>().expect("the type of the definition");
                packet.serialize(buf);
            },
        };

        self.serverbound_packets.push(def);
        self
    }

    /// Skip N serverbound packet IDs
    ///
    /// Use this to maintain correct packet ID ordering when skipping
    /// over packet types that don't need to be parsed.
    pub fn skip_serverbound(mut self, count: i32) -> Self {
        self.next_serverbound_id += count;
        self
    }

    /// Build the PacketRegistry
    pub fn build(self) -> PacketRegistry {
        let mut registry = PacketRegistry::new();

        for def in self.clientbound_packets {
            registry.register_clientbound(def);
        }

        for def in self.serverbound_packets {
            registry.register_serverbound(def);
        }

        registry
    }
}

impl Default for MinecraftPacketRegistryBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test packet
    #[derive(Debug)]
    struct TestPacket {
        value: i32,
    }

    impl MinecraftPacket for TestPacket {
        fn serialize(&self, buf: &mut BytesMut) {
            use bytes::BufMut;
            buf.put_i32(self.value);
        }

        fn deserialize(buf: &mut Bytes) -> Result<Self> {
            use bytes::Buf;
            if buf.remaining() < 4 {
                return Err(crate::error::JavaProtocolError::Decoding(
                    "TestPacket too short".to_string(),
                ));
            }
            Ok(Self { value: buf.get_i32() })
        }
    }

    #[test]
    fn test_registration_order_assigns_ids() {
        let registry = MinecraftPacketRegistryBuilder::new()
            .register_clientbound::<TestPacket>()
            .build();

        // First registered packet should have ID 0
        assert_eq!(registry.get_clientbound_id::<TestPacket>(), Some(0));
    }
}
