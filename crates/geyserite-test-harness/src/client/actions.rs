//! What a player does with the mouse, sent as the real client sends it

use std::time::Duration;

use anyhow::{Context, Result};
use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::{Vector3f, Vector3i};

use super::{Client, INVENTORY};

pub const TOP: i32 = 1;
/// Nobody clicks faster. Geyser ignores a second click on the same block within 110 ms, because some
/// clients send every click twice.
const BETWEEN_CLICKS: Duration = Duration::from_millis(150);

impl Client {
    /// Takes a slot of the hotbar into the hand.
    pub async fn hold(&self, slot: u8) -> Result<()> {
        let packet = {
            let mut state = self.state();
            state.hotbar_slot = slot;
            let mut item = state.item(INVENTORY, slot.into()).cloned().unwrap_or_default();
            // Its CodecProcessor still reads the format from before 26.40 and kicks us for most ids
            item.using_net_id &= !state.is_original;
            MobEquipmentPacket::new(state.runtime_id, item).with_inventory_slot(slot).with_hotbar_slot(slot)
        };
        self.send(&packet).await
    }

    /// Clicks on the top of a block with what is in the hand, which places it or opens the block.
    pub async fn click_block(&self, x: i32, y: i32, z: i32) -> Result<()> {
        self.click_block_at((x, y, z), TOP, (0.5, 1.0, 0.5)).await
    }

    /// Clicks on a point of a block, which is relative to its lowest corner.
    pub async fn click_block_at(&self, block: (i32, i32, i32), face: i32, at: (f32, f32, f32)) -> Result<()> {
        let click = self.click_at(block, face, at)?;
        self.send(&click).await?;
        tokio::time::sleep(BETWEEN_CLICKS).await;
        Ok(())
    }

    /// Clicks on the top of a block and steps to the side at once. Nothing the server answers to the click
    /// can come before the step.
    pub async fn click_block_and_step(&self, (x, y, z): (i32, i32, i32), by: f32) -> Result<()> {
        let click = self.click_at((x, y, z), TOP, (0.5, 1.0, 0.5))?;
        let position = {
            let mut state = self.state();
            state.position.x += by;
            (state.position.x, state.position.y, state.position.z)
        };
        let input_data = [PlayerAuthInputData::VerticalCollision].into();
        let step = PlayerAuthInputPacket { position, input_data, ..PlayerAuthInputPacket::new() };
        self.send_together(&click, &step).await?;
        tokio::time::sleep(BETWEEN_CLICKS).await;
        Ok(())
    }

    fn click_at(
        &self,
        (x, y, z): (i32, i32, i32),
        face: i32,
        at: (f32, f32, f32),
    ) -> Result<InventoryTransactionPacket> {
        let state = self.state();
        Ok(InventoryTransactionPacket {
            action_type: 0,
            trigger_type: TriggerType::PlayerInput,
            block_position: Vector3i::new(x, y, z),
            block_face: face,
            hotbar_slot: state.hotbar_slot.into(),
            item_in_hand: state.item(INVENTORY, state.hotbar_slot.into()).cloned().unwrap_or_default(),
            player_position: state.position,
            click_position: Vector3f::new(at.0, at.1, at.2),
            block_runtime_id: state.block_id(x, y, z).context("the block is not loaded")?,
            client_interact_prediction: PredictedResult::Success,
            ..InventoryTransactionPacket::new(InventoryTransactionType::ItemUse)
        })
    }

    /// Uses what is in the hand without looking at something, as for a bow or a potion.
    pub async fn use_item(&self) -> Result<()> {
        const NO_FACE: i32 = 255;
        self.state().take_back_hook();
        self.act_with_item(InventoryTransactionPacket {
            action_type: 1,
            trigger_type: TriggerType::PlayerInput,
            block_face: NO_FACE,
            client_interact_prediction: PredictedResult::Success,
            ..InventoryTransactionPacket::new(InventoryTransactionType::ItemUse)
        })
        .await
    }

    /// Lets go of what they eat, draw or charge.
    pub async fn release_item(&self) -> Result<()> {
        self.act_with_item(InventoryTransactionPacket::new(InventoryTransactionType::ItemRelease)).await
    }

    async fn act_with_item(&self, action: InventoryTransactionPacket) -> Result<()> {
        let action = {
            let state = self.state();
            InventoryTransactionPacket {
                hotbar_slot: state.hotbar_slot.into(),
                item_in_hand: state.item(INVENTORY, state.hotbar_slot.into()).cloned().unwrap_or_default(),
                player_position: state.position,
                head_position: state.position,
                ..action
            }
        };
        self.send(&action).await
    }

    /// Clicks on an entity with what is in the hand.
    pub async fn click_entity(&self, runtime_id: u64, action: EntityClick) -> Result<()> {
        let click = {
            let state = self.state();
            InventoryTransactionPacket {
                action_type: action as u32,
                runtime_entity_id: runtime_id,
                hotbar_slot: state.hotbar_slot.into(),
                item_in_hand: state.item(INVENTORY, state.hotbar_slot.into()).cloned().unwrap_or_default(),
                player_position: state.position,
                click_position: Vector3f::new(0.0, 0.5, 0.0),
                ..InventoryTransactionPacket::new(InventoryTransactionType::ItemUseOnEntity)
            }
        };
        self.send(&click).await
    }

    /// Presses or releases the sneak button.
    pub fn sneak(&self, starts: bool) {
        self.input(move |input| {
            if starts {
                input.input_data.extend([
                    PlayerAuthInputData::StartSneaking,
                    PlayerAuthInputData::SneakDown,
                    PlayerAuthInputData::Sneaking,
                ]);
            } else {
                input.input_data.insert(PlayerAuthInputData::StopSneaking);
            }
        });
    }

    /// Hits a block for some ticks until it breaks.
    pub fn break_block(&self, x: i32, y: i32, z: i32, ticks: u32) {
        use PlayerActionType::{BlockContinueDestroy, BlockPredictDestroy, StartBreak};
        let act = |actions: &'static [PlayerActionType]| {
            self.input(move |input| {
                input.input_data.insert(PlayerAuthInputData::PerformBlockActions);
                input.player_actions.extend(actions.iter().map(|&action| PlayerBlockActionData {
                    action,
                    block_position: (x, y, z),
                    face: TOP,
                }));
            });
        };
        act(&[StartBreak]);
        for _ in 1..ticks {
            act(&[BlockContinueDestroy]);
        }
        act(&[BlockContinueDestroy, BlockPredictDestroy]);
    }

    /// Closes the chest or whatever is open.
    pub async fn close_container(&self) -> Result<()> {
        let open = self.state().open_container.clone().context("nothing is open")?;
        let container_type = ContainerType::None;
        self.send(&ContainerClosePacket { id: open.id, server_initiated: false, container_type }).await?;
        self.until("the server closes it", |state| state.open_container.is_none()).await
    }

    /// Clicks the button of the death screen.
    pub async fn respawn(&self) -> Result<()> {
        let (runtime_entity_id, position) = {
            let state = self.state();
            (state.runtime_id, state.position)
        };
        self.send(&RespawnPacket { position, state: RespawnState::ClientReady, runtime_entity_id }).await?;
        self.until("they are alive again", |state| state.attributes.get("minecraft:health") > Some(&0.0)).await?;
        self.send(&PlayerActionPacket::new(runtime_entity_id, PlayerActionType::Respawn)).await
    }

    /// Runs a command in the chat, with its slash.
    pub async fn run(&self, command: &str) -> Result<()> {
        let uuid = self.state().players.values().find(|it| it.name == self.name()).map(|it| it.uuid);
        let command_origin_data = CommandOriginData { uuid: uuid.unwrap_or_default(), ..Default::default() };
        self.send(&CommandRequestPacket { command: command.to_owned(), command_origin_data, ..Default::default() })
            .await
    }
}

/// How somebody clicks on an entity
#[derive(Debug, Clone, Copy)]
pub enum EntityClick {
    Interact = 0,
    Attack = 1,
}
