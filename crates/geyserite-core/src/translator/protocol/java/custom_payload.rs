//! Java custom payload translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaCustomPayloadTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaCustomPayloadTranslator.java

use bedrock_protocol_rs::packet::TransferPacket;
use geyserite_api::AuthType;

use crate::erosion::{self, packet::PLUGIN_MESSAGE};
use crate::geyser::Geyser;
use crate::network::api::log_failure;
use crate::session::form::Form;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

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
}

pub struct JavaCustomPayloadTranslator;

impl PacketTranslator<ClientboundCustomPayloadPacket> for JavaCustomPayloadTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundCustomPayloadPacket) {
        // Nobody but Floodgate is trusted with these channels
        if Geyser::current_config().remote.auth_type == AuthType::Floodgate {
            handle_floodgate_message(session, &packet.channel, &packet.data);
        } else {
            handle_network_channels(session, &packet.channel, &packet.data);
        }
    }
}

/// Hands the message to extensions that registered the channel
fn handle_network_channels(session: &GeyserSession, channel: &str, data: &[u8]) {
    if let Err(error) = session.network().handle_custom_payload(channel, data) {
        log_failure(&error);
    }
}

fn handle_floodgate_message(session: &GeyserSession, channel: &str, data: &[u8]) {
    match channel {
        PLUGIN_MESSAGE => erosion::receive(session, data.to_vec().into()),
        channels::FORM => {
            if data.is_empty() {
                session.close_form();
                return;
            }
            let &[kind, id1, id2, ref form @ ..] = data else {
                tracing::error!("Floodgate sent a form without an ID");
                return;
            };
            let Some(form) = Form::from_json(kind, &String::from_utf8_lossy(form)) else {
                tracing::error!("Floodgate sent an invalid form of type {kind}");
                return;
            };
            session.send_form(form.on_raw_response(move |session, response| {
                let answer = [&[id1, id2], response.as_bytes()].concat();
                session.send_downstream_plugin_message(channels::FORM, &answer);
            }));
        }
        channels::TRANSFER => {
            let (Some((port, address)), 5..) = (data.split_first_chunk(), data.len()) else {
                tracing::error!("Transfer data should be at least 5 bytes long");
                return;
            };
            let address = String::from_utf8_lossy(address);
            session.send_packet(&TransferPacket::new(address, i32::from_be_bytes(*port) as u16));
        }
        channels::PACKET => {
            let &[id, ref payload @ ..] = data else {
                return;
            };
            if payload.is_empty() {
                tracing::error!("Packet data should be at least 2 bytes long");
                return;
            }
            session.send_raw_packet(id.into(), payload);
        }
        _ => handle_network_channels(session, channel, data),
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{ModalFormRequestPacket, ModalFormResponsePacket, SetTimePacket};
    use geyserite_protocol_java::packets::serverbound::ServerboundCustomPayloadPacket;
    use geyserite_protocol_java::MinecraftPacket;

    use super::*;

    #[tokio::test]
    async fn the_answer_to_a_form_goes_back_to_floodgate() {
        let session = GeyserSession::shared_for_test().await;
        session.set_upstream_initialized(true);
        let form = b"\x00\x01\x02{\"title\":\"a\",\"content\":\"b\",\"buttons\":[{\"text\":\"c\"}]}";
        let answer = |form_data: Option<&str>| {
            handle_floodgate_message(&session, channels::FORM, form);
            let form = session.take_sent::<ModalFormRequestPacket>().pop().unwrap();
            let form_data = form_data.map(str::to_string);
            let packet = ModalFormResponsePacket { form_id: form.form_id, form_data, cancel_reason: None };
            session.form_cache().handle_response(&session, &packet);
            let (_, mut sent) = session.sent_java_packets.lock().pop().unwrap();
            let packet = ServerboundCustomPayloadPacket::deserialize(&mut sent).unwrap();
            assert_eq!(packet.channel, channels::FORM);
            packet.data
        };
        assert_eq!(answer(Some("0")), b"\x01\x020");
        assert_eq!(answer(None), b"\x01\x02");

        handle_floodgate_message(&session, channels::FORM, form);
        handle_floodgate_message(&session, channels::FORM, &[]);
        assert!(!session.has_form_open());
        handle_floodgate_message(&session, channels::FORM, &[7, 0, 0, b'{', b'}']);
        assert!(!session.has_form_open());
    }

    #[tokio::test]
    async fn erosion_starts_with_its_handshake() {
        use crate::erosion::packet::{GeyserboundPacket, TransportType};

        let session = GeyserSession::shared_for_test().await;
        let handshake =
            GeyserboundPacket::Handshake { version: 0, transport: TransportType::Tcp, capabilities: vec![] };
        let data = handshake.encode();
        // The tests have no Floodgate
        let packet = ClientboundCustomPayloadPacket { channel: PLUGIN_MESSAGE.to_string(), data: data.to_vec() };
        JavaCustomPayloadTranslator.translate(&session, packet);
        assert!(!session.erosion().is_active());

        handle_floodgate_message(&session, PLUGIN_MESSAGE, &data);
        assert!(session.erosion().is_active());
    }

    #[tokio::test]
    async fn floodgate_can_transfer_players_and_send_packets() {
        let session = GeyserSession::shared_for_test().await;
        handle_floodgate_message(&session, channels::TRANSFER, b"\x00\x00\x4a\xbcexample.org");
        handle_floodgate_message(&session, channels::TRANSFER, b"\x00\x00\x4a\xbc");
        let sent = session.take_sent::<TransferPacket>();
        assert_eq!(sent.len(), 1);
        assert_eq!((sent[0].address.as_str(), sent[0].port), ("example.org", 19132));

        handle_floodgate_message(&session, channels::PACKET, &[10, 2]);
        assert_eq!(session.take_sent::<SetTimePacket>()[0].time, 1);

        let packet = ClientboundCustomPayloadPacket { channel: channels::FORM.to_string(), data: vec![0; 9] };
        // The configuration of tests is without Floodgate
        JavaCustomPayloadTranslator.translate(&session, packet);
        assert!(!session.has_form_open());
    }
}
