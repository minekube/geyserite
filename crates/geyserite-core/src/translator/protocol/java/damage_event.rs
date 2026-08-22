//! Java damage event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaDamageEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaDamageEventTranslator.java
//!
//! Handles damage events - triggers hurt animation on entities that take damage, with the
//! Bedrock damage cause mapped from the Java damage type's `effects` field so the client plays
//! the matching hurt sound.

use bedrock_protocol_rs::packet::{EntityEventPacket, EntityEventType};
use bedrock_protocol_rs::types::EntityDamageCause;

use geyserite_protocol_java::packets::clientbound::ClientboundDamageEventPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java damage event packets
///
/// When an entity takes damage, this sends a HURT event to the Bedrock client
/// to play the damage animation (red flash) and the mapped hurt sound.
pub struct JavaDamageEventTranslator;

impl PacketTranslator<ClientboundDamageEventPacket> for JavaDamageEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundDamageEventPacket) {
        // Use session method to find entity (includes session player check)
        let entity = match session.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!("Received damage event for unknown entity {}", packet.entity_id);
                return;
            }
        };

        let geyser_id = entity.geyser_id();

        // Ported from: JavaDamageEventTranslator (upstream commit e17b0ec10, "Map Java damage
        // types to Bedrock damage causes for correct hurt sounds"). Falls back to Override when
        // the damage type isn't in the registry cache, matching Java's null-check fallback.
        let cause = session
            .registry_cache()
            .read()
            .damage_type_by_id(packet.source_type_id)
            .map(|damage_type| damage_cause_for_effects(&damage_type.effects))
            .unwrap_or(EntityDamageCause::Override);

        let event_packet = EntityEventPacket::new(geyser_id, EntityEventType::Hurt, cause.wire_value());

        tracing::debug!(
            "Sending damage event for entity {} (geyser_id={}), source_type={}, cause={}, direct={}, bedrock_cause={:?}",
            packet.entity_id,
            geyser_id,
            packet.source_type_id,
            packet.source_cause_id,
            packet.source_direct_id,
            cause
        );

        session.send_packet(&event_packet);
    }
}

/// Ported from: `JavaDamageEventTranslator.readDamageCause(RegistryEntryContext)`. The Java
/// client picks hurt sounds from the damage type's `effects` field, so each effect with a
/// distinct sound maps to the closest Bedrock cause; everything else falls back to `Override`.
fn damage_cause_for_effects(effects: &str) -> EntityDamageCause {
    match effects {
        "burning" => EntityDamageCause::FireTick,
        "drowning" => EntityDamageCause::Drowning,
        "freezing" => EntityDamageCause::Freezing,
        "poking" => EntityDamageCause::Contact,
        _ => EntityDamageCause::Override,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_damage_cause_for_effects_matches_java_switch() {
        assert_eq!(damage_cause_for_effects("burning"), EntityDamageCause::FireTick);
        assert_eq!(damage_cause_for_effects("drowning"), EntityDamageCause::Drowning);
        assert_eq!(damage_cause_for_effects("freezing"), EntityDamageCause::Freezing);
        assert_eq!(damage_cause_for_effects("poking"), EntityDamageCause::Contact);
        assert_eq!(damage_cause_for_effects("unknown"), EntityDamageCause::Override);
        assert_eq!(damage_cause_for_effects(""), EntityDamageCause::Override);
    }

    #[test]
    fn test_wire_value_encodes_none_as_negative_one() {
        // EntityDamageCause.NONE is ordinal 0, and Java sends `ordinal() - 1` on the wire.
        assert_eq!(EntityDamageCause::None.wire_value(), -1);
        assert_eq!(EntityDamageCause::Override.wire_value(), 0);
        assert_eq!(EntityDamageCause::Contact.wire_value(), 1);
        assert_eq!(EntityDamageCause::MaceSmash.wire_value(), 34);
    }
}
