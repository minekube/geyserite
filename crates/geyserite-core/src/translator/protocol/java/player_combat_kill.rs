//! Java player combat kill translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerCombatKillTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerCombatKillTranslator.java
//!
//! Handles player death events from the Java server.
//! Sends a DeathInfoPacket to the Bedrock client with the death message.

use bedrockrs_proto::v786::packets::DeathInfoPacket;
use bedrockrs_proto::v786::GamePackets;
use geyserite_protocol_java::packets::clientbound::ClientboundPlayerCombatKillPacket;

use crate::entity::Entity;
use crate::session::GeyserSession;
use crate::translator::text::convert_message;
use crate::translator::PacketTranslator;

/// Translates Java player combat kill packets
///
/// When the session player dies, sends a DeathInfoPacket to the Bedrock client
/// containing the death message.
pub struct JavaPlayerCombatKillTranslator;

impl PacketTranslator<ClientboundPlayerCombatKillPacket> for JavaPlayerCombatKillTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerCombatKillPacket) {
        // Only send death info if this is the session player
        if packet.player_id == session.player_entity().entity_id() {
            // Convert the death message to Bedrock format
            let death_cause = convert_message(&packet.message, &session.locale());

            let death_info_packet = DeathInfoPacket {
                death_cause_attack_name: death_cause,
                death_cause_message_list: Vec::new(),
            };

            session.queue_upstream_packet(GamePackets::DeathInfo(death_info_packet));
        }
    }
}
