//! Java custom payload translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaCustomPayloadTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaCustomPayloadTranslator.java
//!
//! Handles custom plugin messages from the Java server.
//! This includes Floodgate forms, transfers, and custom packets.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Known plugin message channels
pub mod channels {
    /// Floodgate form channel
    pub const FORM: &str = "floodgate:form";
    /// Floodgate transfer channel
    pub const TRANSFER: &str = "floodgate:transfer";
    /// Floodgate packet channel
    pub const PACKET: &str = "floodgate:packet";
    /// Brand channel (client/server brand info)
    pub const BRAND: &str = "minecraft:brand";
}

/// Resource location (namespace:path)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceLocation {
    pub namespace: String,
    pub path: String,
}

impl ResourceLocation {
    /// Create from a string like "minecraft:brand"
    pub fn from_string(s: &str) -> Self {
        if let Some((namespace, path)) = s.split_once(':') {
            Self {
                namespace: namespace.to_string(),
                path: path.to_string(),
            }
        } else {
            Self {
                namespace: "minecraft".to_string(),
                path: s.to_string(),
            }
        }
    }

    /// Convert to string representation
    pub fn as_string(&self) -> String {
        format!("{}:{}", self.namespace, self.path)
    }
}

/// Java custom payload packet
#[derive(Debug, Clone)]
pub struct ClientboundCustomPayloadPacket {
    /// The channel (e.g., "minecraft:brand")
    pub channel: ResourceLocation,
    /// The payload data
    pub data: Vec<u8>,
}

/// Translator for Java custom payload packets
pub struct JavaCustomPayloadTranslator;

impl PacketTranslator<ClientboundCustomPayloadPacket> for JavaCustomPayloadTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundCustomPayloadPacket) {
        let channel = packet.channel.as_string();

        match channel.as_str() {
            channels::BRAND => {
                // Server brand - just log it for now
                if let Ok(brand) = String::from_utf8(packet.data.clone()) {
                    // Brand string is prefixed with a varint length
                    let brand = brand.trim_start_matches(|c: char| !c.is_ascii_alphabetic());
                    tracing::debug!("Java server brand: {}", brand);
                }
            }
            channels::FORM => {
                // Floodgate form handling
                self.handle_form(session, &packet.data);
            }
            channels::TRANSFER => {
                // Floodgate transfer handling
                self.handle_transfer(session, &packet.data);
            }
            channels::PACKET => {
                // Floodgate custom packet handling
                self.handle_custom_packet(session, &packet.data);
            }
            _ => {
                // Unknown channel - log for debugging
                tracing::trace!(
                    "Received custom payload on channel '{}' ({} bytes)",
                    channel,
                    packet.data.len()
                );
            }
        }
    }
}

impl JavaCustomPayloadTranslator {
    pub fn new() -> Self {
        Self
    }

    /// Handle Floodgate form messages
    fn handle_form(&self, session: &GeyserSession, data: &[u8]) {
        // If data is empty, close the form
        if data.is_empty() {
            // TODO: session.close_form();
            tracing::debug!("Form close requested via plugin message");
            return;
        }

        // Form data format:
        // - byte 0: form type
        // - bytes 1-2: form ID
        // - bytes 3+: form JSON data
        if data.len() < 3 {
            tracing::warn!("Invalid form data: too short ({} bytes)", data.len());
            return;
        }

        let form_type = data[0];
        let form_id = ((data[1] as u16) << 8) | (data[2] as u16);

        if let Ok(form_json) = std::str::from_utf8(&data[3..]) {
            tracing::debug!(
                "Received form type {} id {} with {} bytes of data",
                form_type,
                form_id,
                form_json.len()
            );
            // TODO: Parse and display the form using Bedrock forms system
        }
    }

    /// Handle Floodgate transfer messages
    fn handle_transfer(&self, session: &GeyserSession, data: &[u8]) {
        use bedrockrs_proto::v786::packets::TransferPlayerPacket;
        use bedrockrs_proto::v786::GamePackets;

        // Transfer data format:
        // - bytes 0-3: port (big-endian i32)
        // - bytes 4+: address string
        if data.len() < 5 {
            tracing::warn!("Invalid transfer data: too short ({} bytes)", data.len());
            return;
        }

        let port = ((data[0] as i32) << 24)
            | ((data[1] as i32) << 16)
            | ((data[2] as i32) << 8)
            | (data[3] as i32);

        if let Ok(address) = std::str::from_utf8(&data[4..]) {
            tracing::info!("Transferring client to {}:{}", address, port);

            let transfer_packet = TransferPlayerPacket {
                server_address: address.to_string(),
                server_port: port as u16,
                reload_world: false,
            };

            session.queue_upstream_packet(GamePackets::TransferPlayer(transfer_packet));
        }
    }

    /// Handle Floodgate custom packet messages
    fn handle_custom_packet(&self, session: &GeyserSession, data: &[u8]) {
        // Custom packet format:
        // - byte 0: packet ID
        // - bytes 1+: packet data
        if data.len() < 2 {
            tracing::warn!("Invalid custom packet data: too short");
            return;
        }

        let packet_id = data[0];
        tracing::debug!(
            "Received custom packet ID {} with {} bytes of data",
            packet_id,
            data.len() - 1
        );

        // TODO: Handle custom packets by sending UnknownPacket to Bedrock client
        // This requires access to the raw packet sending mechanism
    }
}

impl Default for JavaCustomPayloadTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resource_location_from_string() {
        let loc = ResourceLocation::from_string("minecraft:brand");
        assert_eq!(loc.namespace, "minecraft");
        assert_eq!(loc.path, "brand");
    }

    #[test]
    fn test_resource_location_default_namespace() {
        let loc = ResourceLocation::from_string("custom_channel");
        assert_eq!(loc.namespace, "minecraft");
        assert_eq!(loc.path, "custom_channel");
    }

    #[test]
    fn test_resource_location_to_string() {
        let loc = ResourceLocation {
            namespace: "floodgate".to_string(),
            path: "form".to_string(),
        };
        assert_eq!(loc.as_string(), "floodgate:form");
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundCustomPayloadPacket {
            channel: ResourceLocation::from_string("minecraft:brand"),
            data: vec![7, b'G', b'e', b'y', b's', b'e', b'r'],
        };

        assert_eq!(packet.channel.as_string(), "minecraft:brand");
        assert!(!packet.data.is_empty());
    }
}
