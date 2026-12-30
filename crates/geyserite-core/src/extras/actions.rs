//! Buttons of Bedrock players that do something else, as some keys of Java Edition don't exist there
//!
//! Ported from: dev/letsgoaway/geyserextras/core/preferences/bindings/Action.java
//! Ported from: dev/letsgoaway/geyserextras/core/preferences/bindings/Remappable.java
//! Ported from: dev/letsgoaway/geyserextras/core/injectors/bedrock/BedrockInteractInjector.java
//! Link: https://github.com/leemwood/GeyserPlus/tree/master/core/src/main/java/dev/letsgoaway/geyserextras/core
//!
//! Unlike there, an item that is dropped while sneaking stays if that does something else.

use std::time::Duration;

use parking_lot::Mutex;

use super::{menu, player_list};
use crate::command::{show_statistics, toggle_tooltips};
use crate::config::Action;
use crate::network::JoinAddress;
use crate::session::GeyserSession;
use crate::translator::inventory::PlayerInventoryTranslator;
use crate::translator::protocol::bedrock::interact::open_inventory;

/// How soon the inventory has to be opened again for `double-inventory`. The first press waits that long.
const DOUBLE_PRESS: Duration = Duration::from_millis(220);

/// The first of two presses, while it waits for the second one
#[derive(Default)]
pub(super) struct InventoryPress(Mutex<Press>);

#[derive(Default)]
struct Press {
    number: u64,
    is_waiting: bool,
}

/// Does what is set for a button. `false` if the button does what it always does.
pub(crate) fn run(session: &GeyserSession, action: Action) -> bool {
    match action {
        Action::Default => return false,
        Action::Disabled => {}
        Action::SwapOffhand => session.request_offhand_swap(),
        Action::Reconnect => reconnect(session),
        Action::ToggleTooltips => toggle_tooltips(session),
        Action::Menu => menu::open(session),
        Action::Advancements => session.advancements_cache().show(session),
        Action::Statistics => show_statistics(session),
        Action::PlayerList => player_list::open(session),
        Action::OpenInventory => open_inventory(session),
    }
    true
}

/// Lets the player join again, at the address they have joined with
fn reconnect(session: &GeyserSession) {
    if let Some(address) = address_to_reconnect(session) {
        session.transfer(&address.host, address.port);
    }
}

/// Who joined a friend or a game in the local network has the number of a NetherNet server instead,
/// where the client can't be sent.
pub(super) fn address_to_reconnect(session: &GeyserSession) -> Option<JoinAddress> {
    session.join_address().filter(|address| !address.host.bytes().all(|byte| byte.is_ascii_digit()))
}

/// The player wants to open the inventory. The client waits until it is told to.
pub(crate) fn press_inventory(session: &GeyserSession) {
    let actions = session.extras().actions;
    if session.sneaking() && run(session, actions.sneak_inventory) {
        // A press just before this one must not open the inventory on top of it
        session.extras().inventory_press.0.lock().is_waiting = false;
        return;
    }
    if actions.double_inventory == Action::Default {
        return open_inventory(session);
    }

    let number = {
        let mut press = session.extras().inventory_press.0.lock();
        press.is_waiting = !press.is_waiting;
        press.number += 1;
        press.is_waiting.then_some(press.number)
    };
    let Some(number) = number else {
        run(session, actions.double_inventory);
        return;
    };
    session.schedule_in_event_loop(DOUBLE_PRESS, move |session| {
        let is_alone = {
            let mut press = session.extras().inventory_press.0.lock();
            let is_alone = press.is_waiting && press.number == number;
            press.is_waiting &= !is_alone;
            is_alone
        };
        if is_alone {
            open_inventory(&session);
        }
    });
}

/// Whether the player sneaks and that does something else than to drop the item
pub(crate) fn keeps_dropped_item(session: &GeyserSession) -> bool {
    if !session.sneaking() || !run(session, session.extras().actions.sneak_drop) {
        return false;
    }
    // The client doesn't have the item anymore
    PlayerInventoryTranslator.update_inventory(session);
    true
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use bedrock_protocol_rs::packet::{
        ContainerOpenPacket, EmotePacket, InventoryActionData, InventoryContentPacket, InventorySource,
        InventorySourceFlag, InventoryTransactionPacket, ItemData, ModalFormRequestPacket, PlayerActionType,
        PlayerAuthInputData, PlayerAuthInputPacket, PlayerBlockActionData, TextPacket, TransferPacket,
    };
    use bytes::{Bytes, BytesMut};
    use geyserite_protocol_java::packets::serverbound::{
        ClientCommand, Direction, PlayerActionStatus, ServerboundClientCommandPacket,
        ServerboundPickItemFromBlockPacket, ServerboundPlayerActionPacket,
    };

    use super::*;
    use crate::auth::ClientData;
    use crate::config::ActionsConfig;
    use crate::extras::testing::session_with;
    use crate::inventory::holder::block::block_state_id;
    use crate::inventory::GeyserItemStack;
    use crate::translator::protocol::bedrock::block_pick_request::{
        BedrockBlockPickRequestTranslator, ServerboundBlockPickRequestPacket,
    };
    use crate::translator::protocol::bedrock::emote::BedrockEmoteTranslator;
    use crate::translator::protocol::bedrock::entity_pick_request::{
        BedrockEntityPickRequestTranslator, ServerboundEntityPickRequestPacket,
    };
    use crate::translator::protocol::bedrock::interact::{
        BedrockInteractTranslator, InteractAction, ServerboundInteractPacket,
    };
    use crate::translator::protocol::bedrock::inventory_transaction::BedrockInventoryTransactionTranslator;
    use crate::translator::PacketTranslator;

    async fn with(actions: ActionsConfig) -> Arc<GeyserSession> {
        let session = session_with(|extras| extras.actions = actions).await;
        session.set_upstream_initialized(true);
        session
    }

    // What the client sends

    fn emote(session: &GeyserSession) {
        BedrockEmoteTranslator.translate(session, EmotePacket::new(1, "4c8ae710-df2e-47cd-814d-cc7bf21a3d67"));
    }

    fn ask_for_inventory(session: &GeyserSession) {
        let packet = ServerboundInteractPacket {
            action: InteractAction::OpenInventory,
            target_runtime_entity_id: session.player_entity().geyser_id(),
            mouse_x: 0.0,
            mouse_y: 0.0,
            mouse_z: 0.0,
        };
        BedrockInteractTranslator.translate(session, packet);
    }

    fn pick_stone(session: &GeyserSession) {
        let stone = block_state_id("minecraft:stone");
        session.chunk_cache().write().add_empty_chunk(0, 0);
        session.chunk_cache().write().update_block(1, 0, 1, stone);
        let packet = ServerboundBlockPickRequestPacket { x: 1, y: 0, z: 1, include_data: false, hotbar_slot: 0 };
        BedrockBlockPickRequestTranslator.translate(session, packet);
    }

    fn drop_item(session: &GeyserSession) {
        let stone = session.item_mappings().get_by_identifier("minecraft:stone").unwrap().java_id;
        session.player_inventory_mut().set_item(36, GeyserItemStack::new(stone, 5));
        let item = |count| ItemData { runtime_id: 1, count, ..ItemData::air() };
        let world = InventorySource::world_interaction(InventorySourceFlag::DropItem);
        let packet = InventoryTransactionPacket {
            actions: vec![
                InventoryActionData::new(InventorySource::container(0), 0, item(5), item(0)),
                InventoryActionData::new(world, 0, item(0), item(5)),
            ],
            ..Default::default()
        };
        BedrockInventoryTransactionTranslator.translate(session, packet);
    }

    /// With the button for a single item, which isn't in the inventory
    fn drop_one(session: &GeyserSession) {
        let mut packet = PlayerAuthInputPacket::default();
        packet.input_data.insert(PlayerAuthInputData::PerformBlockActions);
        packet.player_actions.push(PlayerBlockActionData {
            action: PlayerActionType::DropItem,
            block_position: (0, 0, 0),
            face: 0,
        });
        session.block_break_handler().handle_player_auth_input_packet(session, &packet);
    }

    // What the server gets

    fn sent(session: &GeyserSession) -> Vec<(i32, Bytes)> {
        std::mem::take(&mut *session.sent_java_packets.lock())
    }

    fn player_action(action: PlayerActionStatus) -> (i32, Bytes) {
        let mut data = BytesMut::new();
        ServerboundPlayerActionPacket::new(action, 0, 0, 0, Direction::Down, 0).encode(&mut data);
        (ServerboundPlayerActionPacket::PACKET_ID, data.freeze())
    }

    fn swap() -> (i32, Bytes) {
        player_action(PlayerActionStatus::SwapItemInHand)
    }

    #[tokio::test]
    async fn nothing_changes_by_default() {
        let session = with(ActionsConfig::default()).await;
        for sneaks in [false, true] {
            session.set_sneaking(sneaks);
            pick_stone(&session);
            let picked = sent(&session);
            assert_eq!(picked.len(), 1);
            assert_eq!(picked[0].0, ServerboundPickItemFromBlockPacket::PACKET_ID);

            drop_item(&session);
            assert_eq!(sent(&session), [player_action(PlayerActionStatus::DropItemStack)]);
            assert!(session.player_inventory().read().item_in_hand().is_empty());

            drop_one(&session);
            assert_eq!(sent(&session), [player_action(PlayerActionStatus::DropItem)]);
        }
        emote(&session);
        assert!(sent(&session).is_empty());

        ask_for_inventory(&session);
        assert_eq!(session.take_sent::<ContainerOpenPacket>().len(), 1, "at once");
    }

    #[tokio::test]
    async fn each_button_can_do_something_else() {
        let session = with(ActionsConfig {
            emote: Action::SwapOffhand,
            double_inventory: Action::Default,
            sneak_inventory: Action::SwapOffhand,
            pick_block: Action::SwapOffhand,
            sneak_drop: Action::SwapOffhand,
        })
        .await;
        emote(&session);
        assert_eq!(sent(&session), [swap()]);
        emote(&session);
        assert!(sent(&session).is_empty(), "only one emote each half a second counts");

        pick_stone(&session);
        assert_eq!(sent(&session), [swap()]);
        let packet = ServerboundEntityPickRequestPacket { runtime_entity_id: 1, hotbar_slot: 0 };
        BedrockEntityPickRequestTranslator.translate(&session, packet);
        assert_eq!(sent(&session), [swap()]);

        drop_item(&session);
        assert_eq!(sent(&session), [player_action(PlayerActionStatus::DropItemStack)], "without sneaking");
        ask_for_inventory(&session);
        assert_eq!(session.take_sent::<ContainerOpenPacket>().len(), 1, "without sneaking");
        session.set_current_inventory(None);

        session.set_sneaking(true);
        ask_for_inventory(&session);
        assert_eq!(sent(&session), [swap()]);
        assert!(session.take_sent::<ContainerOpenPacket>().is_empty());

        session.take_sent::<InventoryContentPacket>();
        drop_item(&session);
        assert_eq!(sent(&session), [swap()]);
        assert_eq!(session.player_inventory().read().item_in_hand().amount(), 5);
        assert!(!session.take_sent::<InventoryContentPacket>().is_empty());

        drop_one(&session);
        assert_eq!(sent(&session), [swap()]);
        assert!(!session.take_sent::<InventoryContentPacket>().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn two_presses_in_a_row_are_not_one() {
        let session = with(ActionsConfig { double_inventory: Action::SwapOffhand, ..Default::default() }).await;
        let opened = || session.take_sent::<ContainerOpenPacket>().len();
        let pass = async |time: Duration| {
            tokio::time::sleep(time).await;
            session.wait_for_event_loop().await;
        };

        ask_for_inventory(&session);
        pass(Duration::from_millis(150)).await;
        ask_for_inventory(&session);
        assert_eq!(sent(&session), [swap()]);
        pass(Duration::from_secs(1)).await;
        assert_eq!(opened(), 0, "the first press was a part of the two");

        ask_for_inventory(&session);
        assert_eq!(opened(), 0);
        pass(Duration::from_millis(250)).await;
        assert_eq!(opened(), 1, "nothing else came");
        session.set_current_inventory(None);
        session.set_pending_or_current_bedrock_inventory_id(-1);

        // The timer of the first pair must not open the inventory for the third press
        for _ in 0..3 {
            ask_for_inventory(&session);
            pass(Duration::from_millis(100)).await;
        }
        assert_eq!((sent(&session), opened()), (vec![swap()], 0));
        pass(Duration::from_millis(250)).await;
        assert_eq!((sent(&session), opened()), (vec![], 1));
    }

    #[tokio::test]
    async fn sneaking_ends_the_wait_for_a_second_press() {
        let (double_inventory, sneak_inventory) = (Action::Advancements, Action::SwapOffhand);
        let session = with(ActionsConfig { double_inventory, sneak_inventory, ..Default::default() }).await;
        ask_for_inventory(&session);
        session.set_sneaking(true);
        ask_for_inventory(&session);
        assert_eq!(sent(&session), [swap()]);
        tokio::time::sleep(DOUBLE_PRESS * 2).await;
        session.wait_for_event_loop().await;
        assert!(session.take_sent::<ContainerOpenPacket>().is_empty());

        // The next one is a first press again
        session.set_sneaking(false);
        ask_for_inventory(&session);
        tokio::time::sleep(DOUBLE_PRESS * 2).await;
        session.wait_for_event_loop().await;
        assert_eq!(session.take_sent::<ContainerOpenPacket>().len(), 1);
    }

    #[tokio::test]
    async fn every_action_does_what_it_says() {
        let session = with(ActionsConfig::default()).await;
        assert!(!run(&session, Action::Default));
        assert!(run(&session, Action::Disabled));
        assert!(sent(&session).is_empty() && session.sent_packets.lock().is_empty());

        assert!(run(&session, Action::Statistics));
        let mut expected = BytesMut::new();
        ServerboundClientCommandPacket::new(ClientCommand::RequestStats).encode(&mut expected);
        assert_eq!(sent(&session), [(ServerboundClientCommandPacket::PACKET_ID, expected.freeze())]);

        for shown in [true, false] {
            run(&session, Action::ToggleTooltips);
            assert_eq!(session.advanced_tooltips(), shown);
            assert_eq!(session.take_sent::<TextPacket>().len(), 1);
        }

        run(&session, Action::Advancements);
        assert_eq!(session.take_sent::<ModalFormRequestPacket>().len(), 1);
        session.close_form();

        run(&session, Action::OpenInventory);
        assert_eq!(session.take_sent::<ContainerOpenPacket>().len(), 1);
    }

    #[tokio::test]
    async fn a_player_joins_again_at_the_same_address() {
        let session = with(ActionsConfig::default()).await;
        for (joined, transfer) in [
            ("play.example.com:19133", Some(("play.example.com", 19133))),
            ("http://play.example.com:19132:19132", Some(("play.example.com", 19132))),
            ("[::1]:19132", Some(("::1", 19132))),
            // Over a friend
            ("12345678901234567890", None),
            ("", None),
        ] {
            session.set_client_data_for_test(ClientData { server_address: joined.to_string(), ..Default::default() });
            run(&session, Action::Reconnect);
            let sent = session.take_sent::<TransferPacket>();
            assert_eq!(sent.first().map(|sent| (sent.address.as_str(), sent.port)), transfer, "{joined}");
        }
    }

    #[tokio::test]
    async fn a_disabled_emote_is_not_for_others() {
        use uuid::Uuid;

        use crate::entity::{Entity, PlayerEntity};
        use crate::geyser::Geyser;

        let others = Geyser::init(Default::default(), None).session_manager();
        for (number, action, seen) in [(1, Action::Disabled, 0), (2, Action::SwapOffhand, 1)] {
            let session = with(ActionsConfig { emote: action, ..Default::default() }).await;
            let uuid = Uuid::from_u128(0xE307E + number);
            session.player_entity().base().set_uuid(uuid);
            let other = GeyserSession::shared_for_test().await;
            let player = Arc::new(PlayerEntity::new(70, uuid, Some("Alex".to_string()), None));
            player.base().set_entity_id(7);
            player.base().set_valid(true);
            assert!(other.entity_cache().read().add_player_entity(player));
            let key = Uuid::from_u128(0xE407E + number);
            others.sessions().insert(key, other.clone());
            emote(&session);
            other.wait_for_event_loop().await;
            others.sessions().remove(&key);
            assert_eq!(other.take_sent::<EmotePacket>().len(), seen, "{action:?}");
        }
    }
}
