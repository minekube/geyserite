//! Java custom payload translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaCustomPayloadTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaCustomPayloadTranslator.java
//!
//! Handles custom plugin messages from the Java server.
//! This includes Floodgate forms, transfers, and custom packets.

use bedrock_protocol_rs::packet::{ModalFormRequestPacket, UnknownPacket};
use geyserite_api::AuthType;

use crate::erosion::{self, packet::PLUGIN_MESSAGE};
use crate::geyser::Geyser;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundCustomPayloadPacket;

/// Known plugin message channels
pub mod channels {
    /// Floodgate skin channel, only from the proxy to the server
    pub const SKIN: &str = "floodgate:skin";
    /// Floodgate form channel
    pub const FORM: &str = "floodgate:form";
    /// Floodgate transfer channel
    pub const TRANSFER: &str = "floodgate:transfer";
    /// Floodgate packet channel
    pub const PACKET: &str = "floodgate:packet";
    /// The channels to register for Floodgate
    ///
    /// Ported from: org/geysermc/floodgate/pluginmessage/PluginMessageChannels.java
    pub const FLOODGATE: [&str; 4] = [SKIN, FORM, TRANSFER, PACKET];
    /// Brand channel (client/server brand info)
    pub const BRAND: &str = "minecraft:brand";
}

/// Whether this proxy instance is configured for Floodgate authentication.
///
/// Ported from the `session.getGeyser().config().java().authType() != AuthType.FLOODGATE`
/// guard added at the top of `JavaCustomPayloadTranslator.translate()` in Geyser@864c62cdd -
/// the Floodgate-specific plugin-message channels (form/transfer/packet) should never be
/// processed outside Floodgate auth mode.
fn is_floodgate_auth() -> bool {
    Geyser::instance().config().remote.auth_type == AuthType::Floodgate
}

/// Translator for Java custom payload packets
pub struct JavaCustomPayloadTranslator;

impl PacketTranslator<ClientboundCustomPayloadPacket> for JavaCustomPayloadTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundCustomPayloadPacket) {
        match packet.channel.as_str() {
            PLUGIN_MESSAGE => {
                // Like the other channels, Java only allows this with Floodgate
                if is_floodgate_auth() {
                    erosion::receive(session, packet.data.into());
                }
            }
            channels::BRAND => {
                // Server brand - log for debugging
                if let Ok(brand) = String::from_utf8(packet.data.clone()) {
                    // Brand string is prefixed with a varint length
                    let brand = brand.trim_start_matches(|c: char| !c.is_ascii_alphabetic());
                    tracing::debug!("Java server brand: {}", brand);
                }
            }
            channels::FORM => {
                // Geyser@864c62cdd: Floodgate plugin-message channels only make sense
                // when actually running in Floodgate auth mode.
                if !is_floodgate_auth() {
                    return;
                }
                self.handle_form(session, &packet.data);
            }
            channels::TRANSFER => {
                if !is_floodgate_auth() {
                    return;
                }
                self.handle_transfer(session, &packet.data);
            }
            channels::PACKET => {
                if !is_floodgate_auth() {
                    return;
                }
                self.handle_custom_packet(session, &packet.data);
            }
            _ => {
                // Unknown channel - log for debugging
                tracing::trace!(
                    "Received custom payload on channel '{}' ({} bytes)",
                    packet.channel,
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
    ///
    /// Floodgate forms allow Java plugins to display Bedrock-native forms to players.
    /// The form is defined as JSON and sent via ModalFormRequestPacket.
    fn handle_form(&self, session: &GeyserSession, data: &[u8]) {
        // If data is empty, close the form
        if data.is_empty() {
            session.close_form();
            tracing::debug!("Form close requested via plugin message");
            return;
        }

        // Form data format from Floodgate:
        // - byte 0: form type (0=Simple, 1=Modal, 2=Custom)
        // - bytes 1-2: form ID (big-endian u16)
        // - bytes 3+: form JSON data
        if data.len() < 3 {
            tracing::warn!("Invalid form data: too short ({} bytes)", data.len());
            return;
        }

        let form_type = data[0];
        // Form ID is stored in big-endian format
        let form_id = ((data[1] as u32) << 8) | (data[2] as u32);

        let form_json = match std::str::from_utf8(&data[3..]) {
            Ok(json) => json,
            Err(e) => {
                tracing::warn!("Invalid UTF-8 in form data: {}", e);
                return;
            }
        };

        tracing::debug!(
            "Received Floodgate form: type={}, id={}, json_len={}",
            match form_type {
                0 => "Simple",
                1 => "Modal",
                2 => "Custom",
                _ => "Unknown",
            },
            form_id,
            form_json.len()
        );

        // Store the Floodgate form ID mapping for response handling
        // Bedrock uses its own form ID, but we need to map it back to Floodgate's ID
        session.set_floodgate_form_id(form_id, data[1], data[2]);
        session.set_current_form_id(Some(form_id));

        // Send the form to the Bedrock client
        let form_packet = ModalFormRequestPacket::new(form_id, form_json);
        session.send_packet(&form_packet);
    }

    /// Handle Floodgate transfer messages
    fn handle_transfer(&self, session: &GeyserSession, data: &[u8]) {
        use bedrock_protocol_rs::packet::TransferPacket;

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
            tracing::info!("Transferring client to requested server");

            let transfer_packet = TransferPacket::new(address, port as u16);

            session.send_packet(&transfer_packet);
        }
    }

    /// Handle Floodgate custom packet messages
    ///
    /// Floodgate allows Java plugins to send raw Bedrock packets to players.
    /// The packet is wrapped in an UnknownPacket and sent to the Bedrock client.
    fn handle_custom_packet(&self, session: &GeyserSession, data: &[u8]) {
        // Custom packet format from Floodgate:
        // - byte 0: Bedrock packet ID
        // - bytes 1+: raw packet payload
        if data.len() < 2 {
            tracing::warn!("Invalid custom packet data: too short ({} bytes)", data.len());
            return;
        }

        let packet_id = data[0] as u32;
        let payload = data[1..].to_vec();

        tracing::debug!(
            "Forwarding Floodgate custom packet: id={}, payload_len={}",
            packet_id,
            payload.len()
        );

        // Send the raw packet to the Bedrock client via UnknownPacket
        let unknown_packet = UnknownPacket::with_payload(packet_id, payload);
        session.send_packet(&unknown_packet);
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
    fn test_channel_parsing() {
        // The channel is now a simple string, namespace:path format
        let channel = "minecraft:brand";
        assert!(channel.contains(':'));
        assert!(channel.starts_with("minecraft:"));
    }

    #[test]
    fn test_channel_constants() {
        assert_eq!(channels::BRAND, "minecraft:brand");
        assert_eq!(channels::FORM, "floodgate:form");
        assert_eq!(channels::TRANSFER, "floodgate:transfer");
        assert_eq!(channels::PACKET, "floodgate:packet");
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundCustomPayloadPacket {
            channel: "minecraft:brand".to_string(),
            data: vec![7, b'G', b'e', b'y', b's', b'e', b'r'],
        };

        assert_eq!(packet.channel, "minecraft:brand");
        assert!(!packet.data.is_empty());
    }
}
