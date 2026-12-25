//! Java ticking step translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaTickingStepTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaTickingStepTranslator.java
//!
//! Handles step ticks updates from the Java server.
//! This is used when the world is frozen and the server sends
//! step tick commands (e.g., via /tick step).

use geyserite_protocol_java::packets::clientbound::ClientboundTickingStepPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java ticking step packets
///
/// Updates the session's step ticks count when the server sends
/// a ticking step command (used when world ticking is frozen).
pub struct JavaTickingStepTranslator;

impl PacketTranslator<ClientboundTickingStepPacket> for JavaTickingStepTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundTickingStepPacket) {
        session.set_step_ticks(packet.tick_steps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn the_session_ticks_as_fast_as_the_server() {
        let session = GeyserSession::for_test().await;
        session.update_ticking_state(1.0, false);
        let run = session.run_ticks();
        let faster = async {
            tokio::time::sleep(Duration::from_millis(20)).await;
            session.update_ticking_state(1000.0, false);
            // With 20 ticks per second this would take ten seconds
            while session.ticks() < 200 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        let faster = tokio::time::timeout(Duration::from_secs(5), faster);
        tokio::select! {
            _ = run => panic!("the session is open"),
            result = faster => result.unwrap(),
        }
    }

    #[tokio::test]
    async fn steps_are_used_up() {
        let session = GeyserSession::for_test().await;
        JavaTickingStepTranslator.translate(&session, ClientboundTickingStepPacket { tick_steps: 2 });
        (0..3).for_each(|_| session.tick());
        assert_eq!(session.step_ticks(), 0);
    }
}
