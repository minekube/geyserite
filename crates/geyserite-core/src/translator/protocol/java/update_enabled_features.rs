//! Tells which experiments of Minecraft the server has on
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaUpdateEnabledFeaturesPacket.java

use geyserite_protocol_java::packets::ClientboundUpdateEnabledFeaturesPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

const MINECART_EXPERIMENT: &str = "minecart_improvements";

pub struct JavaUpdateEnabledFeaturesTranslator;

impl PacketTranslator<ClientboundUpdateEnabledFeaturesPacket> for JavaUpdateEnabledFeaturesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundUpdateEnabledFeaturesPacket) {
        // Servers send the names with `minecraft:` in front
        let minecarts = packet
            .features
            .iter()
            .any(|feature| feature.strip_prefix("minecraft:").unwrap_or(feature) == MINECART_EXPERIMENT);
        session.set_using_experimental_minecart_logic(minecarts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_experiment_for_minecarts_is_noticed() {
        let session = GeyserSession::for_test().await;
        for (features, on) in [
            (vec!["minecraft:vanilla", "minecraft:minecart_improvements"], true),
            (vec!["minecraft:vanilla"], false),
            (vec!["minecart_improvements"], true),
            (vec!["other:minecart_improvements"], false),
        ] {
            let features = features.into_iter().map(str::to_string).collect();
            let packet = ClientboundUpdateEnabledFeaturesPacket { features };
            JavaUpdateEnabledFeaturesTranslator.translate(&session, packet);
            assert_eq!(session.is_using_experimental_minecart_logic(), on);
        }
    }
}
