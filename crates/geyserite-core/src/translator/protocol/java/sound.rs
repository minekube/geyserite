//! Java sound translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaSoundTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaSoundTranslator.java
//!
//! Translates Java sound packets to Bedrock sound packets.

use geyserite_protocol_java::packets::ClientboundSoundPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::sound::play_sound;

/// Translates Java sound packets
///
/// Converts Java sound events to appropriate Bedrock sound packets.
pub struct JavaSoundTranslator;

impl PacketTranslator<ClientboundSoundPacket> for JavaSoundTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSoundPacket) {
        let position = vek::Vec3::new(
            packet.x as f32,
            packet.y as f32,
            packet.z as f32,
        );

        play_sound(
            session,
            &packet.sound,
            position,
            packet.volume,
            packet.pitch,
        );

        send_brush_dust_for_observers(session, &packet.sound, position);
    }
}

/// Shows brush dust to observing Bedrock players.
///
/// Ported from: `JavaSoundTranslator#translate` (GeyserMC/Geyser@9163e0503, "Show brush dust to
/// observing Bedrock players", #6620). A brushing player's own dust is client-side on Java and
/// never sent over the network - the server only sends the recurring brush sound for OTHER
/// players' strokes. That makes this sound the one signal an observer gets, so pair it with the
/// dust Java observers create locally. Matched by registry identity (the sound's resolved name),
/// not the raw builtin ID, so this stays correct if the pinned MCProtocolLib's ordinal table
/// ever shifts - and so `/playsound` with an arbitrary custom sound cannot fake a stroke.
fn send_brush_dust_for_observers(
    session: &GeyserSession,
    sound: &geyserite_protocol_java::data::Sound,
    position: vek::Vec3<f32>,
) {
    use bedrock_protocol_rs::packet::LevelEventPacket;
    use bedrock_protocol_rs::types::{ParticleType, Vector3f};

    if !is_brush_sound(&sound.name()) {
        return;
    }

    let bedrock_position = Vector3f::new(position.x, position.y, position.z);
    match LevelEventPacket::particle_type(
        ParticleType::BrushDust,
        bedrock_position.x,
        bedrock_position.y,
        bedrock_position.z,
        0,
        session.protocol_version(),
    ) {
        Ok(packet) => {
            let _ = session.send_packet(&packet);
        }
        Err(err) => tracing::debug!("Failed to build brush dust particle: {err}"),
    }
}

/// Whether a sound's resolved registry name is one of the three brushing sounds. Split out from
/// [`send_brush_dust_for_observers`] so the identity check is directly testable without a live
/// `GeyserSession`.
fn is_brush_sound(name: &str) -> bool {
    matches!(
        name,
        "item.brush.brushing.generic" | "item.brush.brushing.sand" | "item.brush.brushing.gravel"
    )
}

#[cfg(test)]
mod tests {
    use super::is_brush_sound;

    #[test]
    fn test_is_brush_sound_matches_all_three_variants() {
        assert!(is_brush_sound("item.brush.brushing.generic"));
        assert!(is_brush_sound("item.brush.brushing.sand"));
        assert!(is_brush_sound("item.brush.brushing.gravel"));
    }

    #[test]
    fn test_is_brush_sound_rejects_unrelated_and_complete_variants() {
        // The "brushing.sand.complete"/"brushing.gravel.complete" one-shot completion sounds are
        // deliberately excluded - only the recurring per-stroke sounds should spawn dust.
        assert!(!is_brush_sound("item.brush.brushing.sand.complete"));
        assert!(!is_brush_sound("item.brush.brushing.gravel.complete"));
        assert!(!is_brush_sound("entity.armadillo.brush"));
        assert!(!is_brush_sound("block.grass.step"));
    }
}
