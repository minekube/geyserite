//! Java Configuration state packet handler
//!
//! Handles packets received during the Configuration protocol state.
//! This state occurs after login and before entering the game world.
//!
//! Ported from: org/geysermc/geyser/session/GeyserSession.java (configuration state handling)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSession.java
//!
//! Note: This is a Rust-specific design. Java Geyser handles configuration
//! state packets within the main GeyserSession class.

use std::sync::Arc;

use bytes::Bytes;
use tracing::warn;

use super::java_packet::read;

use geyserite_protocol_java::minecraft_codec::MINECRAFT_CODEC;
use geyserite_protocol_java::packets::clientbound::*;
use geyserite_protocol_java::state::ProtocolState;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::translator::protocol::java::{
    JavaFinishConfigurationTranslator,
    JavaSelectKnownPacksTranslator,
    JavaUpdateEnabledFeaturesTranslator,
    JavaServerLinksTranslator,
    JavaCodeOfConductTranslator,
    JavaCookieRequestTranslator,
    JavaStoreCookieTranslator,
    JavaShowDialogueConfigurationTranslator,
    JavaKeepAliveTranslator,
    JavaDisconnectTranslator,
    JavaTransferPacketTranslator,
    JavaCustomPayloadTranslator,
    JavaResourcePackPushTranslator,
    JavaUpdateTagsTranslator,
    JavaClearDialogTranslator,
    JavaRegistryDataTranslator,
};

/// Handler for Java Configuration state packets
pub struct JavaConfigHandler {
    session: Arc<GeyserSession>,
}

impl JavaConfigHandler {
    /// Create a new configuration handler
    pub fn new(session: Arc<GeyserSession>) -> Self {
        Self { session }
    }

    /// Handle an incoming Configuration state packet
    pub fn handle_packet(&self, id: i32, mut data: Bytes) {
        tracing::debug!("[CONFIG HANDLER] Received packet id={} (0x{:02X}) datalen={}", id, id, data.len());

        let Some(registry) = MINECRAFT_CODEC.get_registry(ProtocolState::Configuration) else {
            warn!("No Configuration state registry found");
            return;
        };

        // Dispatch based on packet ID
        if Some(id) == registry.get_clientbound_id::<ClientboundFinishConfigurationPacket>() {
            tracing::info!("[CONFIG] Handling FinishConfiguration packet (id={})", id);
            self.handle_finish_configuration(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSelectKnownPacksPacket>() {
            tracing::debug!("[CONFIG] Handling SelectKnownPacks packet (id={})", id);
            self.handle_select_known_packs(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundRegistryDataPacket>() {
            self.handle_registry_data(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundUpdateEnabledFeaturesPacket>() {
            self.handle_update_enabled_features(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundServerLinksPacket>() {
            self.handle_server_links(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundCodeOfConductPacket>() {
            self.handle_code_of_conduct(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundCookieRequestPacket>() {
            self.handle_cookie_request(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundStoreCookiePacket>() {
            self.handle_store_cookie(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundShowDialogConfigurationPacket>() {
            self.handle_show_dialog_configuration(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundKeepAlivePacket>() {
            self.handle_keep_alive(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundDisconnectPacket>() {
            self.handle_disconnect(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundTransferPacket>() {
            self.handle_transfer(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundCustomPayloadPacket>() {
            self.handle_custom_payload(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundResourcePackPushPacket>() {
            self.handle_resource_pack_push(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundUpdateTagsPacket>() {
            self.handle_update_tags(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundClearDialogPacket>() {
            self.handle_clear_dialog(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundPingPacket>() {
            self.handle_ping(&mut data);
        } else {
            tracing::debug!("[CONFIG] Unhandled Configuration packet ID: 0x{:02X}", id);
        }
    }

    // === Packet handlers ===

    fn handle_finish_configuration(&self, data: &mut Bytes) {
        match read::<ClientboundFinishConfigurationPacket>(data) {
            Ok(_pkt) => {
                // `finish_config_seen` means this packet was successfully decoded, not merely
                // that an incoming frame selected this handler.
                crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                    crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::FinishConfigSeen,
                );
                let translator_pkt = crate::translator::protocol::java::finish_configuration::ClientboundFinishConfigurationPacket;
                JavaFinishConfigurationTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode FinishConfiguration packet: {}", e),
        }
    }

    fn handle_select_known_packs(&self, data: &mut Bytes) {
        match read::<ClientboundSelectKnownPacksPacket>(data) {
            Ok(pkt) => {
                crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                    crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::KnownPacksSeen,
                );
                JavaSelectKnownPacksTranslator.translate(&self.session, pkt);
                crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                    crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::KnownPacksResponseQueued,
                );
            }
            Err(e) => warn!("Failed to decode SelectKnownPacks packet: {}", e),
        }
    }

    fn handle_registry_data(&self, data: &mut Bytes) {
        match read::<ClientboundRegistryDataPacket>(data) {
            Ok(pkt) => {
                // Convert protocol packet to translator packet
                let translator_pkt = crate::translator::protocol::java::registry_data::ClientboundRegistryDataPacket {
                    registry_id: pkt.registry_id,
                    entries: pkt.entries,
                };
                JavaRegistryDataTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode RegistryData packet: {}", e),
        }
    }

    fn handle_update_enabled_features(&self, data: &mut Bytes) {
        match read::<ClientboundUpdateEnabledFeaturesPacket>(data) {
            Ok(pkt) => {
                let translator_pkt = crate::translator::protocol::java::update_enabled_features::ClientboundUpdateEnabledFeaturesPacket {
                    features: pkt.features,
                };
                JavaUpdateEnabledFeaturesTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode UpdateEnabledFeatures packet: {}", e),
        }
    }

    fn handle_server_links(&self, data: &mut Bytes) {
        use crate::translator::protocol::java::server_links::ServerLinkType as TranslatorLinkType;

        match read::<ClientboundServerLinksPacket>(data) {
            Ok(pkt) => {
                let links: Vec<crate::translator::protocol::java::server_links::ServerLink> = pkt
                    .links
                    .into_iter()
                    .map(|l| {
                        // Map protocol's BuiltIn(i32) to translator's specific enum variants
                        let (link_type, label) = match l.link_type {
                            ServerLinkType::BuiltIn(id) => {
                                let lt = match id {
                                    0 => Some(TranslatorLinkType::BugReport),
                                    1 => Some(TranslatorLinkType::CommunityGuidelines),
                                    2 => Some(TranslatorLinkType::Support),
                                    3 => Some(TranslatorLinkType::Status),
                                    4 => Some(TranslatorLinkType::Feedback),
                                    5 => Some(TranslatorLinkType::Community),
                                    6 => Some(TranslatorLinkType::Website),
                                    7 => Some(TranslatorLinkType::Forums),
                                    8 => Some(TranslatorLinkType::News),
                                    9 => Some(TranslatorLinkType::Announcements),
                                    _ => None, // Unknown built-in type
                                };
                                (lt, None)
                            }
                            ServerLinkType::Custom(custom_label) => (None, Some(custom_label)),
                        };
                        crate::translator::protocol::java::server_links::ServerLink {
                            link_type,
                            label,
                            url: l.url,
                        }
                    })
                    .collect();
                let translator_pkt = crate::translator::protocol::java::server_links::ClientboundServerLinksPacket { links };
                JavaServerLinksTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode ServerLinks packet: {}", e),
        }
    }

    fn handle_code_of_conduct(&self, data: &mut Bytes) {
        match read::<ClientboundCodeOfConductPacket>(data) {
            Ok(pkt) => {
                let translator_pkt = crate::translator::protocol::java::code_of_conduct::ClientboundCodeOfConductPacket {
                    code_of_conduct: pkt.content,
                };
                JavaCodeOfConductTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode CodeOfConduct packet: {}", e),
        }
    }

    fn handle_cookie_request(&self, data: &mut Bytes) {
        match read::<ClientboundCookieRequestPacket>(data) {
            Ok(pkt) => {
                let translator_pkt = crate::translator::protocol::java::cookie_request::ClientboundCookieRequestPacket {
                    key: pkt.key,
                };
                JavaCookieRequestTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode CookieRequest packet: {}", e),
        }
    }

    fn handle_store_cookie(&self, data: &mut Bytes) {
        match read::<ClientboundStoreCookiePacket>(data) {
            Ok(pkt) => {
                // Protocol uses `value`, translator uses `payload`
                let translator_pkt = crate::translator::protocol::java::store_cookie::ClientboundStoreCookiePacket {
                    key: pkt.key,
                    payload: pkt.value,
                };
                JavaStoreCookieTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode StoreCookie packet: {}", e),
        }
    }

    fn handle_show_dialog_configuration(&self, data: &mut Bytes) {
        match read::<ClientboundShowDialogConfigurationPacket>(data) {
            Ok(pkt) => {
                let translator_pkt = crate::translator::protocol::java::show_dialogue_configuration::ClientboundShowDialogConfigurationPacket {
                    dialog: pkt.dialog,
                };
                JavaShowDialogueConfigurationTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode ShowDialogConfiguration packet: {}", e),
        }
    }

    fn handle_keep_alive(&self, data: &mut Bytes) {
        match read::<ClientboundKeepAlivePacket>(data) {
            Ok(pkt) => {
                // Reuse Game state translator - same packet format
                JavaKeepAliveTranslator.translate(&self.session, pkt);
            }
            Err(e) => warn!("Failed to decode KeepAlive packet: {}", e),
        }
    }

    fn handle_disconnect(&self, data: &mut Bytes) {
        match read::<ClientboundDisconnectPacket>(data) {
            Ok(pkt) => {
                JavaDisconnectTranslator.translate(&self.session, pkt);
            }
            Err(e) => warn!("Failed to decode Disconnect packet: {}", e),
        }
    }

    fn handle_transfer(&self, data: &mut Bytes) {
        match read::<ClientboundTransferPacket>(data) {
            Ok(pkt) => {
                JavaTransferPacketTranslator.translate(&self.session, pkt);
            }
            Err(e) => warn!("Failed to decode Transfer packet: {}", e),
        }
    }

    fn handle_custom_payload(&self, data: &mut Bytes) {
        match read::<ClientboundCustomPayloadPacket>(data) {
            Ok(pkt) => {
                JavaCustomPayloadTranslator.translate(&self.session, pkt);
            }
            Err(e) => warn!("Failed to decode CustomPayload packet: {}", e),
        }
    }

    fn handle_resource_pack_push(&self, data: &mut Bytes) {
        match read::<ClientboundResourcePackPushPacket>(data) {
            Ok(pkt) => {
                // Translator re-exports the protocol packet directly
                JavaResourcePackPushTranslator.translate(&self.session, pkt);
            }
            Err(e) => warn!("Failed to decode ResourcePackPush packet: {}", e),
        }
    }

    fn handle_update_tags(&self, data: &mut Bytes) {
        match read::<ClientboundUpdateTagsPacket>(data) {
            Ok(pkt) => {
                JavaUpdateTagsTranslator.translate(&self.session, pkt);
            }
            Err(e) => warn!("Failed to decode UpdateTags packet: {}", e),
        }
    }

    fn handle_clear_dialog(&self, data: &mut Bytes) {
        match read::<ClientboundClearDialogPacket>(data) {
            Ok(_pkt) => {
                let translator_pkt = crate::translator::protocol::java::clear_dialog::ClientboundClearDialogPacket;
                JavaClearDialogTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode ClearDialog packet: {}", e),
        }
    }

    fn handle_ping(&self, data: &mut Bytes) {
        match read::<ClientboundPingPacket>(data) {
            Ok(pkt) => {
                // Respond to ping during configuration
                use crate::translator::protocol::java::JavaPingTranslator;
                JavaPingTranslator.translate(&self.session, pkt);
            }
            Err(e) => warn!("Failed to decode Ping packet: {}", e),
        }
    }
}
