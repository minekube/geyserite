//! Java player abilities translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerAbilitiesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerAbilitiesTranslator.java
//!
//! Handles player abilities from the Java server (flight, creative mode, speeds)
//! and forwards them to the Bedrock client via UpdateAbilitiesPacket.

use geyserite_protocol_java::packets::clientbound::ClientboundPlayerAbilitiesPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java player abilities packets
///
/// When the Java server sends player abilities (flight, creative, speeds),
/// we update the session state and send UpdateAdventureSettingsPacket +
/// UpdateAbilitiesPacket to the Bedrock client.
pub struct JavaPlayerAbilitiesTranslator;

impl PacketTranslator<ClientboundPlayerAbilitiesPacket> for JavaPlayerAbilitiesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerAbilitiesPacket) {
        tracing::debug!(
            "Player abilities: can_fly={}, flying={}, creative={}, fly_speed={}, walk_speed={}",
            packet.can_fly,
            packet.flying,
            packet.creative,
            packet.fly_speed,
            packet.walk_speed
        );

        // Update session state
        session.set_can_fly(packet.can_fly);
        session.set_flying(packet.flying);
        session.set_instabuild(packet.creative);
        session.set_fly_speed(packet.fly_speed);
        session.set_walk_speed(packet.walk_speed);

        // Send adventure settings to Bedrock client
        // This sends both UpdateAdventureSettingsPacket and UpdateAbilitiesPacket
        session.send_adventure_settings();
    }
}
