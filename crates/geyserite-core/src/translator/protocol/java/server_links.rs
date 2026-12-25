//! Java server links translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaServerLinksTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaServerLinksTranslator.java
//!
//! The links are shown by the `minecraft:server_links` dialog.

use geyserite_protocol_java::packets::clientbound::{ClientboundServerLinksPacket, ServerLinkEntry, ServerLinkType};
use serde_json::{json, Value};

use crate::session::GeyserSession;
use crate::translator::text::parse_component;
use crate::translator::PacketTranslator;

/// The names of the known links in Java's translations, by their network ID
const KNOWN_LINKS: [&str; 10] = [
    "report_bug",
    "community_guidelines",
    "support",
    "status",
    "feedback",
    "community",
    "website",
    "forums",
    "news",
    "announcements",
];

#[derive(Debug, Clone)]
pub struct ServerLink {
    pub url: String,
    label: ServerLinkType,
}

impl ServerLink {
    /// The name as a text component
    ///
    /// Ported from: `ServerLinksDialog.linkDisplayName`
    pub fn display_name(&self) -> Value {
        match &self.label {
            ServerLinkType::BuiltIn(id) => {
                let name = usize::try_from(*id).ok().and_then(|id| KNOWN_LINKS.get(id)).unwrap_or(&"website");
                json!({"translate": format!("known_server_link.{name}")})
            }
            ServerLinkType::Custom(label) => parse_component(label),
        }
    }
}

pub struct JavaServerLinksTranslator;

impl PacketTranslator<ClientboundServerLinksPacket> for JavaServerLinksTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundServerLinksPacket) {
        let link = |ServerLinkEntry { link_type, url }| ServerLink { url, label: link_type };
        session.set_server_links(packet.links.into_iter().map(link).collect());
    }
}
