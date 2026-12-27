//! Java disconnect translator
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/ClientListener.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/ClientListener.java

use geyserite_protocol_java::packets::clientbound::ClientboundDisconnectPacket;

use crate::session::{geyser_session_adapter, GeyserSession};
use crate::telemetry::EndReason;
use crate::translator::text::parse_component;
use crate::translator::PacketTranslator;

/// Leaves a server that sent the player away
pub struct JavaDisconnectTranslator;

impl PacketTranslator<ClientboundDisconnectPacket> for JavaDisconnectTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundDisconnectPacket) {
        let downstream = session.downstream().read().clone();
        if let Some(downstream) = downstream {
            session.telemetry().ends_because(EndReason::KickedByServer);
            geyser_session_adapter::leave(session, &downstream, &parse_component(&packet.reason), None);
        }
    }
}
