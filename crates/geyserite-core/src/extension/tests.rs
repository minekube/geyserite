//! Runs the commands of the test extension like a player does, and checks what the client gets.

#[path = "../../../geyserite-standalone/examples/test_extension/extension.rs"]
mod extension;

use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    CameraInstructionPacket, CameraShakeAction, CameraShakePacket, EmotePacket, HudVisibility, ModalFormRequestPacket,
    ModalFormResponsePacket, MoveEntityAbsolutePacket, PlayerFogPacket, PlayerListAction, PlayerListPacket,
    SetEntityDataPacket, SetHudPacket, TextPacket, ToastRequestPacket, TransferPacket,
};
use bedrock_protocol_rs::types::entity_data_id;
use bedrock_protocol_rs::types::EntityDataValue;
use geyserite_api::{EventBus, EventRegistrar, ServerSpawnEntityEvent, SessionDefineCameraPresetsEvent};
use geyserite_protocol_java::data::EntityType;
use geyserite_protocol_java::packets::serverbound::ServerboundPlayerActionPacket;
use uuid::Uuid;

use super::{Extension, GeyserEventBus};
use crate::command::{CommandRegistry, GeyserCommandSource};
use crate::geyser::Geyser;
use crate::session::GeyserSession;
use crate::text::GeyserLocale;
use crate::translator::protocol::bedrock::player_auth_input::tests::spawn;
use extension::TestExtension;

struct Player {
    session: Arc<GeyserSession>,
    commands: CommandRegistry,
}

impl Player {
    async fn join() -> Self {
        GeyserLocale::load("en_US").unwrap();
        let session = GeyserSession::shared_for_test().await;
        let uuid = Uuid::new_v4();
        session.player_entity().base().set_uuid(uuid);
        session.set_upstream_initialized(true);
        session.set_sent_spawn_packet(true);

        let extension = Arc::new(TestExtension::default());
        let events = Arc::new(GeyserEventBus::new());
        extension.enable(&events).unwrap();
        // All tests share the bus of Geyser, so the extension only gets the events of this player
        let geyser = Geyser::instance().event_bus();
        let own = events.clone();
        geyser.subscribe(move |event: &mut ServerSpawnEntityEvent| {
            if event.connection().uuid() == uuid {
                own.fire(event);
            }
        });
        let own = events.clone();
        geyser.subscribe(move |event: &mut SessionDefineCameraPresetsEvent| {
            if event.connection().uuid() == uuid {
                own.fire(event);
            }
        });
        session.define_camera_presets();

        let folder = tempfile::tempdir().unwrap();
        let commands = CommandRegistry::new(Vec::new(), &[extension], &events, folder.path());
        commands.register_permissions(&events);
        Self { session, commands }
    }

    /// Types a command, and returns what the chat says then
    fn types(&self, command: &str) -> String {
        let source: Arc<dyn GeyserCommandSource> = self.session.clone();
        self.commands.run_command(&source, command);
        self.chat()
    }

    fn chat(&self) -> String {
        let lines: Vec<_> = self.session.take_sent::<TextPacket>().into_iter().map(|packet| packet.message).collect();
        assert_eq!(lines.len(), 1, "{lines:?}");
        lines.into_iter().next().unwrap()
    }

    /// What the form shows, after the player answered it
    async fn answers(&self, response: &str) -> String {
        let form = self.session.wait_for_sent::<ModalFormRequestPacket>().await;
        let form_data = Some(response.to_owned()).filter(|response| !response.is_empty());
        let response = ModalFormResponsePacket { form_id: form.form_id, form_data, ..Default::default() };
        self.session.form_cache().handle_response(&self.session, &response);
        form.form_data
    }

    fn camera(&self) -> CameraInstructionPacket {
        self.session.take_sent().pop().expect("the camera didn't change")
    }
}

#[tokio::test]
async fn the_commands_complete_themselves() {
    let player = Player::join().await;
    let source: Arc<dyn GeyserCommandSource> = player.session.clone();
    let cases = player.commands.suggestions(&*source, "exttest ");
    let all = "camera dialog emote entity fog form gui help info offhand skin toast transfer";
    assert_eq!(cases, all.split(' ').collect::<Vec<_>>());
    assert_eq!(player.commands.suggestions(&*source, "exttest camera p"), ["position", "preset"]);
    assert!(player.types("exttest camera").contains("exttest camera"), "it needs an argument");
}

#[tokio::test]
async fn forms_are_answered_in_the_chat() {
    let player = Player::join().await;
    player.types("exttest form");
    let menu = player.answers("0").await;
    assert!(menu.contains(r#""type":"url""#) && menu.contains(r#""data":"textures/items/apple""#), "{menu}");
    let fields = player.answers(r#"[null,false,"Hello",2,0,2.5]"#).await;
    for kind in ["label", "toggle", "input", "dropdown", "step_slider", "slider"] {
        assert!(fields.contains(&format!(r#""type":"{kind}""#)), "{fields}");
    }
    let answer = "You answered: toggle false, input \"Hello\", dropdown Blue, step slider Small, slider 2.5";
    assert_eq!(player.chat(), answer);

    player.types("exttest form");
    player.answers("1").await;
    player.answers("true").await;
    assert_eq!(player.chat(), "You answered: Yes");
    player.types("exttest form");
    player.answers("").await;
    assert_eq!(player.chat(), "You closed the form.");
}

#[tokio::test]
async fn the_nearest_cow_changes_and_changes_back() {
    let player = Player::join().await;
    assert_eq!(player.types("exttest entity"), "§cThere is no cow near you.");
    let position = player.session.player_entity().position();
    let at = |distance: f64| (f64::from(position.x) + distance, f64::from(position.y), f64::from(position.z));
    spawn(&player.session, 6, EntityType::Pig, at(1.0));
    let near = spawn(&player.session, 7, EntityType::Cow, at(3.0));
    spawn(&player.session, 8, EntityType::Cow, at(9.0));

    let changed = |id| {
        player.session.tick();
        let sent = player.session.take_sent::<SetEntityDataPacket>();
        let entries = sent.into_iter().filter(|packet| packet.runtime_entity_id == near.geyser_id());
        entries.filter_map(|mut packet| packet.metadata.entries.remove(&id)).next()
    };
    changed(entity_data_id::WIDTH);
    player.session.take_sent::<MoveEntityAbsolutePacket>();
    assert!(player.types("exttest entity").contains("floats"));
    let moved = player.session.take_sent::<MoveEntityAbsolutePacket>().pop().unwrap();
    assert_eq!((moved.runtime_entity_id, moved.position.y), (near.geyser_id(), position.y + 1.5));
    assert_eq!(changed(entity_data_id::WIDTH), Some(EntityDataValue::Float(4.0)));

    assert!(player.types("exttest entity").contains("back on the ground"));
    let moved = player.session.take_sent::<MoveEntityAbsolutePacket>().pop().unwrap();
    assert_eq!(moved.position.y, position.y);
    assert_eq!(changed(entity_data_id::WIDTH), Some(EntityDataValue::Float(0.9)));
}

#[tokio::test(start_paused = true)]
async fn skins_and_emotes_are_for_the_player_and_the_mannequin() {
    let player = Player::join().await;
    assert!(player.types("exttest skin").contains("no mannequin"));
    let mannequin = spawn(&player.session, 9, EntityType::Mannequin, (0.0, 64.0, 0.0));
    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    player.session.take_sent::<PlayerListPacket>();

    assert_eq!(
        player.types("exttest skin"),
        "You and the nearest mannequin are checkered in green and white, look at yourself from behind."
    );
    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    let own = player.session.player_entity().base().uuid();
    let mut shown = Vec::new();
    for packet in player.session.take_sent::<PlayerListPacket>() {
        if let PlayerListAction::Add(entries) = packet.action {
            shown.extend(
                entries.into_iter().filter(|entry| entry.skin.skin_id == "exttest:green").map(|entry| entry.uuid),
            );
        }
    }
    assert!(shown.contains(&own) && shown.contains(&mannequin.uuid()), "{shown:?}");

    player.types("exttest emote 1234");
    let emotes = player.session.take_sent::<EmotePacket>();
    let ids: Vec<_> = emotes.iter().map(|emote| (emote.runtime_entity_id, emote.emote_id.as_str())).collect();
    assert_eq!(ids, [(player.session.player_entity().geyser_id(), "1234"), (mannequin.geyser_id(), "1234")]);
}

#[tokio::test]
async fn the_camera_moves_and_comes_back() {
    let player = Player::join().await;
    player.types("exttest camera preset");
    let set = player.camera().set_instruction.unwrap();
    assert_eq!(set.preset_id, 10, "the first one after those of Geyser");
    player.types("exttest camera fade");
    assert!(player.camera().fade_instruction.is_some());
    player.types("exttest camera shake");
    let shake = player.session.take_sent::<CameraShakePacket>().pop().unwrap();
    assert_eq!((shake.duration, shake.shake_action), (3.0, CameraShakeAction::Add));

    player.types("exttest camera position");
    let set = player.camera().set_instruction.unwrap();
    assert_eq!(set.ease.unwrap().time, 3.0);
    assert!(set.facing.is_some());
    player.types("exttest camera clear");
    let shake = player.session.take_sent::<CameraShakePacket>().pop().unwrap();
    assert_eq!(shake.shake_action, CameraShakeAction::Stop);
    assert!(player.types("exttest camera nothing").starts_with("§c"));
}

#[tokio::test]
async fn fog_and_gui_come_and_go() {
    let player = Player::join().await;
    let fog = || player.session.take_sent::<PlayerFogPacket>().pop().unwrap().fog_stack;
    player.types("exttest fog add");
    assert_eq!(fog(), ["minecraft:fog_crimson_forest"]);
    assert_eq!(player.types("exttest fog remove"), "The red fog is gone.");
    assert!(fog().is_empty());

    let hud = || player.session.take_sent::<SetHudPacket>().pop().unwrap();
    player.types("exttest gui hide");
    let hidden = hud();
    assert_eq!((hidden.elements.len(), hidden.visibility), (5, HudVisibility::Hide));
    assert_eq!(player.types("exttest gui reset"), "The whole GUI is there again.");
    assert_eq!(hud().visibility, HudVisibility::Reset);
}

#[tokio::test]
async fn the_rest_reaches_the_client_and_the_server() {
    let player = Player::join().await;
    player.types("exttest toast");
    assert_eq!(player.session.take_sent::<ToastRequestPacket>()[0].title, "Extension test");

    player.types("exttest offhand");
    let sent = std::mem::take(&mut *player.session.sent_java_packets.lock());
    assert!(sent.iter().any(|(id, _)| *id == ServerboundPlayerActionPacket::PACKET_ID), "{sent:?}");

    for kind in ["pause", "quick"] {
        assert_eq!(player.types(&format!("exttest dialog {kind}")), "§cThe Java server has no such dialog.");
    }
    let info = player.types("exttest info");
    assert_eq!(info.lines().count(), 6, "{info}");

    assert!(player.types("exttest transfer example.com nothing").starts_with("§c"));
    player.types("exttest transfer example.com 19133");
    let transfer = player.session.take_sent::<TransferPacket>().pop().unwrap();
    assert_eq!((transfer.address.as_str(), transfer.port), ("example.com", 19133));
}
