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
use super::unhandled_packets::{log_failure, log_unhandled_java};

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
    JavaCommandsTranslator,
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
            tracing::debug!("[CONFIG] Handling FinishConfiguration packet (id={})", id);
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
        } else if Some(id) == registry.get_clientbound_id::<ClientboundCommandsPacket>() {
            self.handle_commands(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundPingPacket>() {
            self.handle_ping(&mut data);
        } else {
            log_unhandled_java(ProtocolState::Configuration, id);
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
            Err(e) => log_failure(&self.session, "FinishConfiguration", &e),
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
            Err(e) => log_failure(&self.session, "SelectKnownPacks", &e),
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
            Err(e) => log_failure(&self.session, "RegistryData", &e),
        }
    }

    fn handle_update_enabled_features(&self, data: &mut Bytes) {
        match read::<ClientboundUpdateEnabledFeaturesPacket>(data) {
            Ok(pkt) => JavaUpdateEnabledFeaturesTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "UpdateEnabledFeatures", &e),
        }
    }

    fn handle_server_links(&self, data: &mut Bytes) {
        match read::<ClientboundServerLinksPacket>(data) {
            Ok(pkt) => JavaServerLinksTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "ServerLinks", &e),
        }
    }

    fn handle_code_of_conduct(&self, data: &mut Bytes) {
        match read::<ClientboundCodeOfConductPacket>(data) {
            Ok(pkt) => JavaCodeOfConductTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "CodeOfConduct", &e),
        }
    }

    fn handle_cookie_request(&self, data: &mut Bytes) {
        match read::<ClientboundCookieRequestPacket>(data) {
            Ok(pkt) => JavaCookieRequestTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "CookieRequest", &e),
        }
    }

    fn handle_store_cookie(&self, data: &mut Bytes) {
        match read::<ClientboundStoreCookiePacket>(data) {
            Ok(pkt) => JavaStoreCookieTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "StoreCookie", &e),
        }
    }

    fn handle_show_dialog_configuration(&self, data: &mut Bytes) {
        match read::<ClientboundShowDialogConfigurationPacket>(data) {
            Ok(pkt) => JavaShowDialogueConfigurationTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "ShowDialogConfiguration", &e),
        }
    }

    fn handle_keep_alive(&self, data: &mut Bytes) {
        match read::<ClientboundKeepAlivePacket>(data) {
            Ok(pkt) => {
                // Reuse Game state translator - same packet format
                JavaKeepAliveTranslator.translate(&self.session, pkt);
            }
            Err(e) => log_failure(&self.session, "KeepAlive", &e),
        }
    }

    fn handle_disconnect(&self, data: &mut Bytes) {
        match read::<ClientboundDisconnectPacket>(data) {
            Ok(pkt) => {
                JavaDisconnectTranslator.translate(&self.session, pkt);
            }
            Err(e) => log_failure(&self.session, "Disconnect", &e),
        }
    }

    fn handle_transfer(&self, data: &mut Bytes) {
        match read::<ClientboundTransferPacket>(data) {
            Ok(pkt) => {
                JavaTransferPacketTranslator.translate(&self.session, pkt);
            }
            Err(e) => log_failure(&self.session, "Transfer", &e),
        }
    }

    fn handle_custom_payload(&self, data: &mut Bytes) {
        match read::<ClientboundCustomPayloadPacket>(data) {
            Ok(pkt) => {
                JavaCustomPayloadTranslator.translate(&self.session, pkt);
            }
            Err(e) => log_failure(&self.session, "CustomPayload", &e),
        }
    }

    fn handle_resource_pack_push(&self, data: &mut Bytes) {
        match read::<ClientboundResourcePackPushPacket>(data) {
            Ok(pkt) => {
                // Translator re-exports the protocol packet directly
                JavaResourcePackPushTranslator.translate(&self.session, pkt);
            }
            Err(e) => log_failure(&self.session, "ResourcePackPush", &e),
        }
    }

    fn handle_update_tags(&self, data: &mut Bytes) {
        match read::<ClientboundUpdateTagsPacket>(data) {
            Ok(pkt) => {
                JavaUpdateTagsTranslator.translate(&self.session, pkt);
            }
            Err(e) => log_failure(&self.session, "UpdateTags", &e),
        }
    }

    fn handle_clear_dialog(&self, data: &mut Bytes) {
        match read::<ClientboundClearDialogPacket>(data) {
            Ok(pkt) => JavaClearDialogTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "ClearDialog", &e),
        }
    }

    fn handle_commands(&self, data: &mut Bytes) {
        match read::<ClientboundCommandsPacket>(data) {
            Ok(pkt) => JavaCommandsTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode Commands packet: {}", e),
        }
    }

    fn handle_ping(&self, data: &mut Bytes) {
        match read::<ClientboundPingPacket>(data) {
            Ok(pkt) => {
                // Respond to ping during configuration
                use crate::translator::protocol::java::JavaPingTranslator;
                JavaPingTranslator.translate(&self.session, pkt);
            }
            Err(e) => log_failure(&self.session, "Ping", &e),
        }
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::AvailableCommandsPacket;
    use bedrock_protocol_rs::types::VarIntRead;

    use super::*;

    #[tokio::test]
    async fn the_commands_of_the_configuration_reach_the_client() {
        let session = Arc::new(GeyserSession::for_test().await);
        // A root with the command "server"
        let data = b"\x02\x00\x01\x01\x05\x00\x06server\x00";
        let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Configuration).unwrap();
        let id = registry.get_clientbound_id::<ClientboundCommandsPacket>().unwrap();
        assert_eq!(id, 0x15);
        JavaConfigHandler::new(session.clone()).handle_packet(id, Bytes::from_static(data));

        let sent = session.sent_packets.lock();
        let [packet] = &sent[..] else { panic!("{} packets", sent.len()) };
        assert_eq!(packet.clone().read_unsigned_var_int().unwrap(), AvailableCommandsPacket::PACKET_ID);
        assert!(packet.windows(6).any(|part| part == b"server"));
        assert!(session.is_known_command("server"));
    }
}
