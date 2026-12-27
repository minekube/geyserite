//! Inventories that Bedrock shows in a block, described by their slots
//!
//! Ported from: org/geysermc/geyser/translator/inventory/AbstractBlockInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/AbstractBlockInventoryTranslator.java
//!
//! Most containers only differ in the block they belong to and in what Bedrock calls their
//! slots. What else sets one apart is a function next to its description.

use std::sync::Arc;

use bedrock_protocol_rs::packet::ItemStackRequest;

use super::base::{InventoryTranslator, Outcome, Placement, SlotTranslator};
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::{BedrockContainerSlot, ContainerSlotType, InventoryHolder, SlotType};
use crate::session::GeyserSession;

pub struct BlockTranslator {
    pub block: BlockInventoryHolder,
    pub updater: Updater,
    /// What Bedrock calls each of the Java slots
    pub slots: Vec<BedrockContainerSlot>,
    /// The Java slot of what is made here
    pub output: Option<i32>,
    /// The type of that slot, or of the last one
    pub output_type: SlotType,
    pub grid_size: i32,
    /// See [`SlotTranslator::numbered_slots`]
    pub numbered_slots: &'static [ContainerSlotType],
    /// See [`InventoryTranslator::closes_with_packet`]
    pub closes_with_packet: bool,
    /// See [`SlotTranslator::consumes_inputs`]
    pub consumes_inputs: bool,
    pub rejects_item_place: fn(&Placement) -> bool,
    pub opened: fn(&GeyserSession, &InventoryHolder),
    pub update_property: fn(&GeyserSession, &InventoryHolder, i32, i32),
    pub special_request: fn(&GeyserSession, &Arc<InventoryHolder>, &ItemStackRequest) -> Option<Outcome>,
}

impl BlockTranslator {
    pub fn new(block: BlockInventoryHolder, updater: Updater, slots: Vec<BedrockContainerSlot>) -> Self {
        Self {
            block,
            updater,
            slots,
            output: None,
            output_type: SlotType::Normal,
            grid_size: -1,
            numbered_slots: &[],
            closes_with_packet: false,
            consumes_inputs: false,
            rejects_item_place: |_| false,
            opened: |_, _| {},
            update_property: |_, _, _, _| {},
            special_request: |_, _, _| None,
        }
    }
}

/// Slots that have the same number in both editions
pub fn storage_slots(container: ContainerSlotType, size: i32) -> Vec<BedrockContainerSlot> {
    (0..size).map(|slot| BedrockContainerSlot::new(container, slot)).collect()
}

pub fn named_slots<const N: usize>(slots: [(ContainerSlotType, i32); N]) -> Vec<BedrockContainerSlot> {
    slots.into_iter().map(|(container, slot)| BedrockContainerSlot::new(container, slot)).collect()
}

impl SlotTranslator for BlockTranslator {
    fn size(&self) -> i32 {
        self.slots.len() as i32
    }

    fn grid_size(&self) -> i32 {
        self.grid_size
    }

    fn own_slots(&self) -> &[BedrockContainerSlot] {
        &self.slots
    }

    fn numbered_slots(&self) -> &[ContainerSlotType] {
        self.numbered_slots
    }

    fn output_slot(&self) -> Option<i32> {
        self.output
    }

    fn java_slot_to_bedrock(&self, slot: i32) -> i32 {
        match self.slots.get(slot as usize) {
            // Among the slots of the UI it is where every other result is
            Some(own) if own.container == ContainerSlotType::CraftingOutput => 50,
            Some(own) => own.slot,
            None => {
                let player_slot = slot - self.size();
                if player_slot < 27 {
                    player_slot + 9
                } else {
                    player_slot - 27
                }
            }
        }
    }

    fn slot_type(&self, slot: i32) -> SlotType {
        if slot == self.output.unwrap_or(self.size() - 1) {
            self.output_type
        } else {
            SlotType::Normal
        }
    }

    fn rejects_item_place(&self, placement: &Placement) -> bool {
        (self.rejects_item_place)(placement)
    }

    fn consumes_inputs(&self) -> bool {
        self.consumes_inputs
    }
}

impl InventoryTranslator for BlockTranslator {
    fn updater(&self) -> Updater {
        self.updater
    }

    fn block_holder(&self) -> Option<&BlockInventoryHolder> {
        Some(&self.block)
    }

    fn closes_with_packet(&self) -> bool {
        self.closes_with_packet
    }

    fn is_smithing(&self) -> bool {
        self.slots.iter().any(|slot| slot.container == ContainerSlotType::SmithingTableTemplate)
    }

    fn open_inventory(&self, session: &GeyserSession, holder: &InventoryHolder) {
        self.block.open_inventory(session, holder);
        (self.opened)(session, holder);
    }

    fn update_property(&self, session: &GeyserSession, holder: &InventoryHolder, key: i32, value: i32) {
        (self.update_property)(session, holder, key, value);
    }

    fn translate_special_request(
        &self,
        session: &GeyserSession,
        holder: &Arc<InventoryHolder>,
        request: &ItemStackRequest,
    ) -> Option<Outcome> {
        (self.special_request)(session, holder, request)
    }
}
