//! Changes the slot that the player holds
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockMobEquipmentTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockMobEquipmentTranslator.java

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// `ContainerId.INVENTORY`
const INVENTORY: i8 = 0;

/// What Geyser reads of a `MobEquipmentPacket`
pub struct HeldSlot {
    pub hotbar_slot: u8,
    pub container_id: i8,
}

pub struct BedrockMobEquipmentTranslator;

impl PacketTranslator<HeldSlot> for BedrockMobEquipmentTranslator {
    fn translate(&self, session: &GeyserSession, packet: HeldSlot) {
        if packet.container_id == INVENTORY {
            session.switch_held_slot(packet.hotbar_slot.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_the_inventory_has_a_held_slot() {
        let session = GeyserSession::for_test().await;
        session.set_spawned(true);
        for (hotbar_slot, container_id, held) in [(4, 0, 4), (6, 119, 4), (6, 55, 4), (9, 0, 4), (6, 0, 6)] {
            BedrockMobEquipmentTranslator.translate(&session, HeldSlot { hotbar_slot, container_id });
            assert_eq!(session.player_inventory().read().held_item_slot() as i32, held);
        }
    }
}
