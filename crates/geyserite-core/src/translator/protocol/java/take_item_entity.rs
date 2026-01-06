//! Java take item entity translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaTakeItemEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaTakeItemEntityTranslator.java
//!
//! This packet is called whenever a player picks up an item or experience orb.
//! - Java uses this for item entities, experience orbs, and arrows
//! - Bedrock uses it for arrows and item entities, but uses LevelEvent for experience orbs

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Packet for when an entity picks up an item entity or experience orb
#[derive(Debug, Clone)]
pub struct ClientboundTakeItemEntityPacket {
    /// The entity ID of the item/orb being collected
    pub collected_entity_id: i32,
    /// The entity ID of the entity picking up the item
    pub collector_entity_id: i32,
    /// How many items were picked up (for item entities)
    pub amount: i32,
}

/// Translator for Java take item entity packets
pub struct JavaTakeItemEntityTranslator;

impl PacketTranslator<ClientboundTakeItemEntityPacket> for JavaTakeItemEntityTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundTakeItemEntityPacket) {
        // Get the collected entity
        let collected_entity = {
            let cache = session.entity_cache().read();
            cache.get_entity_by_java_id(packet.collected_entity_id)
        };

        let collected = match collected_entity {
            Some(e) => e,
            None => {
                tracing::trace!(
                    "TakeItemEntity for unknown collected entity {}",
                    packet.collected_entity_id
                );
                return;
            }
        };

        // Get the collector entity
        let collector_entity = {
            let cache = session.entity_cache().read();
            cache.get_entity_by_java_id(packet.collector_entity_id)
        };

        let collector = match collector_entity {
            Some(e) => e,
            None => {
                tracing::trace!(
                    "TakeItemEntity for unknown collector entity {}",
                    packet.collector_entity_id
                );
                return;
            }
        };

        let collected_geyser_id = collected.geyser_id();
        let collector_geyser_id = collector.geyser_id();
        let collected_position = collected.position();

        // Check if this is an experience orb pickup
        // TODO: Add proper ExpOrbEntity type check when entity types are implemented
        let is_exp_orb = collected.bedrock_entity_type() == "minecraft:xp_orb";

        if is_exp_orb {
            // Experience orb pickup - play the sound via LevelEvent
            send_xp_pickup_sound(session, collected_position);
        } else {
            // Item pickup - send the visual pickup packet
            send_take_item_packet(session, collector_geyser_id, collected_geyser_id);
        }
    }
}

/// Send experience orb pickup sound via LevelEvent
fn send_xp_pickup_sound(session: &GeyserSession, position: crate::entity::Vec3f) {
    use bedrockrs_proto::v786::enums::LevelEvent;
    use bedrockrs_proto::v786::packets::LevelEventPacket;
    use bedrockrs_proto::v786::GamePackets;

    let packet = LevelEventPacket {
        event_id: LevelEvent::SoundExperienceOrbPickup as i32,
        position: vek::Vec3::new(position.x, position.y, position.z),
        data: 0,
    };

    session.queue_upstream_packet(GamePackets::LevelEvent(packet));
}

/// Send the visual item pickup packet
fn send_take_item_packet(session: &GeyserSession, collector_id: u64, item_id: u64) {
    use bedrockrs_proto::v786::packets::TakeItemActorPacket;
    use bedrockrs_proto::v786::GamePackets;
    use bedrockrs_shared::actor_runtime_id::ActorRuntimeID;

    let packet = TakeItemActorPacket {
        item_runtime_id: ActorRuntimeID(item_id),
        actor_runtime_id: ActorRuntimeID(collector_id),
    };

    session.queue_upstream_packet(GamePackets::TakeItemActor(packet));
}

impl JavaTakeItemEntityTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaTakeItemEntityTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundTakeItemEntityPacket {
            collected_entity_id: 100,
            collector_entity_id: 1,
            amount: 5,
        };

        assert_eq!(packet.collected_entity_id, 100);
        assert_eq!(packet.collector_entity_id, 1);
        assert_eq!(packet.amount, 5);
    }
}
