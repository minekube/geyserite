//! Java resource pack push translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaClientboundResourcePackPushPacket.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaClientboundResourcePackPushPacket.java
//!
//! Handles resource pack push requests from the Java server.
//! Since Bedrock uses a different resource pack system, we respond to avoid timeout issues.

use uuid::Uuid;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Resource pack status responses
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourcePackStatus {
    /// Pack download successfully started
    SuccessfullyDownloaded,
    /// Pack declined by client
    Declined,
    /// Pack failed to download
    FailedDownload,
    /// Pack accepted
    Accepted,
    /// Pack downloaded
    Downloaded,
    /// Pack download request not valid
    InvalidUrl,
    /// Pack failed to reload
    FailedReload,
    /// Pack discarded
    Discarded,
    /// Pack successfully loaded
    SuccessfullyLoaded,
}

/// Java resource pack push packet
#[derive(Debug, Clone)]
pub struct ClientboundResourcePackPushPacket {
    /// Resource pack UUID
    pub id: Uuid,
    /// Resource pack URL
    pub url: String,
    /// Resource pack hash
    pub hash: String,
    /// Whether the pack is required
    pub required: bool,
    /// Optional prompt message
    pub prompt: Option<String>,
}

/// Translator for Java resource pack push packets
pub struct JavaResourcePackPushTranslator;

impl PacketTranslator<ClientboundResourcePackPushPacket> for JavaResourcePackPushTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundResourcePackPushPacket) {
        // We need to "answer" this to avoid timeout issues related to resource packs.
        // If packs are required, we need to lie to the server that we accepted them,
        // as we get kicked otherwise.
        //
        // Bedrock Edition uses a different resource pack system (behavior/resource packs
        // sent via ResourcePacksInfoPacket), so we can't actually apply Java resource packs.

        if packet.required {
            tracing::debug!(
                "Required resource pack {} requested, accepting to avoid kick",
                packet.id
            );

            // Send fake responses to the Java server to satisfy the requirement
            // The Java server expects these responses in sequence:
            // 1. ACCEPTED - Client accepted the pack request
            // 2. DOWNLOADED - Client finished downloading
            // 3. SUCCESSFULLY_LOADED - Client loaded the pack

            session.send_resource_pack_response(packet.id, ResourcePackStatus::Accepted);
            session.send_resource_pack_response(packet.id, ResourcePackStatus::Downloaded);
            session.send_resource_pack_response(packet.id, ResourcePackStatus::SuccessfullyLoaded);

            tracing::info!(
                "Faked resource pack acceptance for {} (Bedrock can't use Java packs)",
                packet.id
            );
        } else {
            tracing::debug!(
                "Optional resource pack {} requested, declining",
                packet.id
            );

            // For optional packs, we can simply decline
            session.send_resource_pack_response(packet.id, ResourcePackStatus::Declined);
        }
    }
}

impl JavaResourcePackPushTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaResourcePackPushTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundResourcePackPushPacket {
            id: Uuid::nil(),
            url: "https://example.com/pack.zip".to_string(),
            hash: "abc123".to_string(),
            required: true,
            prompt: None,
        };
        assert!(packet.required);
    }

    #[test]
    fn test_optional_pack() {
        let packet = ClientboundResourcePackPushPacket {
            id: Uuid::nil(),
            url: "https://example.com/pack.zip".to_string(),
            hash: "abc123".to_string(),
            required: false,
            prompt: Some("Would you like to download this pack?".to_string()),
        };
        assert!(!packet.required);
        assert!(packet.prompt.is_some());
    }
}
