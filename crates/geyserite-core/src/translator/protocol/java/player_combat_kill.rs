//! Java player combat kill translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerCombatKillTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerCombatKillTranslator.java
//!
//! Handles player death events from the Java server.
//! Sends a DeathInfoPacket to the Bedrock client with the death message.

use bedrock_protocol_rs::packet::DeathInfoPacket;
use geyserite_protocol_java::packets::clientbound::ClientboundPlayerCombatKillPacket;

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
            let death_cause = death_cause(&packet.message, &session.locale());

            let death_info_packet = DeathInfoPacket {
                cause_attack_name: death_cause,
                message_list: Vec::new(),
            };

            session.send_packet(&death_info_packet);
        }
    }
}

/// Convert a Java death component and escape Bedrock's format placeholders.
/// Matches Java's `JavaPlayerCombatKillTranslator`.
fn death_cause(message: &str, locale: &str) -> String {
    convert_message(message, locale).replace('%', "%%")
}

#[cfg(test)]
mod tests {
    use super::death_cause;

    #[test]
    fn death_cause_converts_components_and_escapes_percent_signs() {
        assert_eq!(
            death_cause(r#"{"text":"100% fatal"}"#, "en_us"),
            "§r100%% fatal"
        );
    }
}
