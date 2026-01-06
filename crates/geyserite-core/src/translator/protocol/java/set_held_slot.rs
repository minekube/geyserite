//! Java set held slot translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaSetHeldSlotTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaSetHeldSlotTranslator.java
//!
//! Handles hotbar slot selection from the Java server.
//! Sends a PlayerHotbarPacket to the Bedrock client to sync the selected slot.

use bedrockrs_proto::v786::enums::ContainerID;
use bedrockrs_proto::v786::packets::PlayerHotbarPacket;
use bedrockrs_proto::v786::GamePackets;
use geyserite_protocol_java::packets::clientbound::ClientboundSetHeldSlotPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java set held slot packets
///
/// When the Java server changes the player's selected hotbar slot, we send
/// a PlayerHotbarPacket to the Bedrock client to keep the selection in sync.
pub struct JavaSetHeldSlotTranslator;

impl PacketTranslator<ClientboundSetHeldSlotPacket> for JavaSetHeldSlotTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetHeldSlotPacket) {
        let hotbar_packet = PlayerHotbarPacket {
            selected_slot: packet.slot as u32,
            container_id: ContainerID::Inventory,
            should_select_slot: true,
        };

        session.queue_upstream_packet(GamePackets::PlayerHotbar(hotbar_packet));

        // Update session state to track the selected slot
        session.set_held_item_slot(packet.slot);
    }
}
