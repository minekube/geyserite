//! Java server links translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaServerLinksTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaServerLinksTranslator.java
//!
//! Handles server links sent by the Java server (1.21+).
//! Server links are URLs that can be displayed to the player.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// A server link type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerLinkType {
    /// Bug report link
    BugReport,
    /// Community guidelines link
    CommunityGuidelines,
    /// Support link
    Support,
    /// Status link
    Status,
    /// Feedback link
    Feedback,
    /// Community link
    Community,
    /// Website link
    Website,
    /// Forums link
    Forums,
    /// News link
    News,
    /// Announcements link
    Announcements,
}

/// A server link
#[derive(Debug, Clone)]
pub struct ServerLink {
    /// The type of link (predefined) or custom label
    pub link_type: Option<ServerLinkType>,
    /// Custom label (if link_type is None)
    pub label: Option<String>,
    /// The URL
    pub url: String,
}

/// Java server links packet
#[derive(Debug, Clone)]
pub struct ClientboundServerLinksPacket {
    /// List of server links
    pub links: Vec<ServerLink>,
}

/// Translator for Java server links packets
pub struct JavaServerLinksTranslator;

impl PacketTranslator<ClientboundServerLinksPacket> for JavaServerLinksTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundServerLinksPacket) {
        // Store the server links in the session for later use
        // These can be displayed when the player requests them
        session.set_server_links(packet.links);

        tracing::trace!("Received server links from Java server");
    }
}

impl JavaServerLinksTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaServerLinksTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundServerLinksPacket {
            links: vec![ServerLink {
                link_type: Some(ServerLinkType::Website),
                label: None,
                url: "https://example.com".to_string(),
            }],
        };

        assert_eq!(packet.links.len(), 1);
        assert_eq!(packet.links[0].url, "https://example.com");
    }

    #[test]
    fn test_custom_link() {
        let link = ServerLink {
            link_type: None,
            label: Some("Custom Link".to_string()),
            url: "https://custom.example.com".to_string(),
        };

        assert!(link.link_type.is_none());
        assert_eq!(link.label, Some("Custom Link".to_string()));
    }
}
