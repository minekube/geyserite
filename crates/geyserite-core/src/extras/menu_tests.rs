//! What a player sees in the menu and in the player list, and what their clicks do

use bedrock_protocol_rs::packet::{ModalFormRequestPacket, ModalFormResponsePacket, ShowProfilePacket, TransferPacket};
use bytes::BytesMut;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::{
    ClientboundPlayerInfoRemovePacket, ClientboundPlayerInfoUpdatePacket, ClientboundServerLinksPacket,
    ClientboundSetPlayerTeamPacket, NameTagVisibility, PlayerListEntry, PlayerListEntryAction, ServerLinkEntry,
    ServerLinkType, TeamAction, TeamColor,
};
use geyserite_protocol_java::packets::serverbound::{
    GameMode, ServerboundClientCommandPacket, ServerboundPlayerActionPacket,
};
use geyserite_protocol_java::packets::ClientboundTabListPacket;
use geyserite_protocol_java::{MinecraftPacket, ProtocolState, MINECRAFT_CODEC};
use serde_json::Value;
use uuid::Uuid;

use super::testing::session_with;
use super::*;
use crate::auth::ClientData;
use crate::command::{CommandRegistry, GeyserCommandSource};
use crate::config::ExtrasConfig;
use crate::event::GeyserEventBus;
use crate::network::java_handler::JavaPacketHandler;
use crate::session::GeyserSession;
use crate::text::MinecraftLocale;
use crate::translator::protocol::bedrock::modal_form_response::BedrockModalFormResponseTranslator;
use crate::translator::protocol::java::finish_configuration::{
    ClientboundFinishConfigurationPacket, JavaFinishConfigurationTranslator,
};
use crate::translator::PacketTranslator;

struct Player {
    session: Arc<GeyserSession>,
    form_id: u32,
}

impl Player {
    async fn new(change: impl FnOnce(&mut ExtrasConfig)) -> Self {
        let session = session_with(change).await;
        session.set_upstream_initialized(true);
        let server_address = "play.example.com:19133".to_string();
        session.set_client_data_for_test(ClientData { server_address, ..Default::default() });
        Self { session, form_id: 0 }
    }

    /// The form that was opened last, null if there is no new one
    fn form(&mut self) -> Value {
        let Some(form) = self.session.take_sent::<ModalFormRequestPacket>().pop() else { return Value::Null };
        self.form_id = form.form_id;
        serde_json::from_str(&form.form_data).unwrap()
    }

    fn open(&mut self, action: Action) -> Value {
        actions::run(&self.session, action);
        self.form()
    }

    /// Clicks on a button of the last form, or closes it. Gives the form that comes next.
    fn click(&mut self, button: Option<usize>) -> Value {
        let form_data = button.map(|button| button.to_string());
        let packet = ModalFormResponsePacket { form_id: self.form_id, form_data, cancel_reason: None };
        BedrockModalFormResponseTranslator.translate(&self.session, packet);
        self.form()
    }

    fn receive<P: MinecraftPacket + 'static>(&self, packet: P) {
        let id = MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap().get_clientbound_id::<P>().unwrap();
        let mut data = BytesMut::new();
        packet.serialize(&mut data);
        JavaPacketHandler::new(self.session.clone()).handle_packet(RawPacket::new(id, data.freeze()));
    }

    fn sent_to_java(&self) -> Vec<i32> {
        self.session.sent_java_packets.lock().drain(..).map(|(id, _)| id).collect()
    }
}

fn buttons(form: &Value) -> Vec<&str> {
    form["buttons"].as_array().unwrap().iter().map(|button| button["text"].as_str().unwrap()).collect()
}

fn java(key: &str) -> String {
    MinecraftLocale::get_locale_string(key, "en_US")
}

const MENU: fn(&mut ExtrasConfig) = |extras| extras.menu = true;

#[tokio::test]
async fn every_entry_of_the_menu_does_what_it_says() {
    let mut player = Player::new(MENU).await;
    let menu = player.open(Action::Menu);
    assert_eq!(menu["title"], java("menu.game"));
    let expected = [
        java("key.swapOffhand"),
        "%profileScreen.reload".to_string(),
        "%menu.settings".to_string(),
        java("gui.advancements"),
        java("gui.stats"),
        java("key.playerlist"),
    ];
    assert_eq!(buttons(&menu), expected);
    assert!(menu["buttons"].as_array().unwrap().iter().all(|button| button["image"]["type"] == "path"));

    assert_eq!(player.click(None), Value::Null);
    assert!(player.sent_to_java().is_empty());

    let mut choose = |button| {
        player.open(Action::Menu);
        let next = player.click(Some(button));
        (next, player.sent_to_java(), player.session.take_sent::<TransferPacket>())
    };
    assert_eq!(choose(0), (Value::Null, vec![ServerboundPlayerActionPacket::PACKET_ID], vec![]));

    let (next, java_packets, transfers) = choose(1);
    assert_eq!((next, java_packets), (Value::Null, vec![]));
    assert_eq!((transfers[0].address.as_str(), transfers[0].port), ("play.example.com", 19133));

    let (settings, ..) = choose(2);
    assert_eq!(settings["type"], "custom_form");
    let (advancements, ..) = choose(3);
    assert_eq!(advancements["title"], java("gui.advancements"));
    // The form for these comes with the answer of the server
    assert_eq!(choose(4), (Value::Null, vec![ServerboundClientCommandPacket::PACKET_ID], vec![]));
    let (list, ..) = choose(5);
    assert_eq!(list["title"], java("key.playerlist"));
}

#[tokio::test]
async fn the_menu_only_has_what_is_possible() {
    let mut player = Player::new(MENU).await;
    // Over a friend, where nobody can be sent to
    let server_address = "12345678901234567890".to_string();
    player.session.set_client_data_for_test(ClientData { server_address, ..Default::default() });
    let link = |link_type, url: &str| ServerLinkEntry { link_type, url: url.to_string() };
    player.receive(ClientboundServerLinksPacket {
        links: vec![
            link(ServerLinkType::BuiltIn(6), "https://example.com"),
            link(ServerLinkType::Custom(r#"{"text":"Map"}"#.to_string()), "https://example.com/map"),
        ],
    });

    let menu = player.open(Action::Menu);
    let texts = buttons(&menu);
    assert!(!texts.contains(&"%profileScreen.reload"), "{texts:?}");
    assert_eq!(texts.last(), Some(&java("menu.server_links.title").as_str()));

    let links = player.click(Some(texts.len() - 1));
    assert_eq!(links["title"].as_str().unwrap().replace("§r", ""), java("menu.server_links.title"));
    let names: Vec<_> = buttons(&links).iter().map(|text| text.replace("§r", "")).collect();
    assert_eq!(names, [java("known_server_link.website"), "Map".to_string()]);
    let shown = player.click(Some(1));
    assert!(shown["content"].as_str().unwrap().contains("https://example.com/map"));
}

#[tokio::test]
async fn the_command_is_only_there_with_the_menu() {
    let folder = tempfile::tempdir().unwrap();
    for is_on in [false, true] {
        let config = ExtrasConfig { menu: is_on, ..Default::default() };
        let mut player = Player::new(|extras| *extras = config.clone()).await;
        let events = GeyserEventBus::new();
        let registry = CommandRegistry::new(menu::commands(&config).into_iter().collect(), &[], &events, folder.path());
        registry.register_permissions(&events);
        let is_known = registry.commands("geyser").iter().any(|command| command.name == "menu");
        assert_eq!(is_known, is_on);

        let source: Arc<dyn GeyserCommandSource> = player.session.clone();
        registry.run_command(&source, "geyser menu");
        assert_eq!(player.form()["title"] == java("menu.game"), is_on);
    }
}

fn update(actions: u8, entries: Vec<PlayerListEntry>) -> ClientboundPlayerInfoUpdatePacket {
    ClientboundPlayerInfoUpdatePacket { actions: PlayerListEntryAction::new(actions), entries }
}

fn entry(id: u128, name: &str) -> PlayerListEntry {
    let uuid = if id < 100 { Uuid::from_u128(id) } else { Uuid::from_u128(0x4000_8000_0000_0000_0000 + id) };
    PlayerListEntry { name: Some(name.to_string()), listed: true, latency: 20, ..PlayerListEntry::new(uuid) }
}

const ALL: u8 = PlayerListEntryAction::ADD_PLAYER
    | PlayerListEntryAction::UPDATE_GAME_MODE
    | PlayerListEntryAction::UPDATE_LISTED
    | PlayerListEntryAction::UPDATE_LATENCY
    | PlayerListEntryAction::UPDATE_DISPLAY_NAME
    | PlayerListEntryAction::UPDATE_LIST_ORDER;

/// The names, and below them the pings, without the gray and the ends of colors
fn rows(form: &Value) -> Vec<(String, String)> {
    let texts = buttons(form).into_iter().map(|text| text.replace("§r", "").replace("§8", ""));
    texts.map(|text| text.split_once('\n').map(|(name, ping)| (name.to_owned(), ping.to_owned())).unwrap()).collect()
}

fn listed(form: &Value) -> Vec<String> {
    rows(form).into_iter().map(|(name, _)| name).collect()
}

fn team(name: &str, prefix: &str, color: Option<TeamColor>, player: &str) -> ClientboundSetPlayerTeamPacket {
    ClientboundSetPlayerTeamPacket {
        team_name: name.to_owned(),
        action: TeamAction::Create,
        display_name: Some(r#""a team""#.to_owned()),
        player_prefix: Some(format!(r#""{prefix}""#)),
        player_suffix: None,
        friendly_fire: false,
        see_friendly_invisibles: false,
        name_tag_visibility: Some(NameTagVisibility::Always),
        collision_rule: None,
        color,
        players: vec![player.to_owned()],
    }
}

#[tokio::test]
async fn the_player_list_has_teams_and_pings() {
    // Tests don't have the texts of the game
    MinecraftLocale::load_locale_from_string("qx_qx", r#"{"multiplayer.status.ping": "%s ms"}"#).unwrap();
    let mut player = Player::new(MENU).await;
    player.session.set_language_for_test("qx_QX");
    let laggy = PlayerListEntry { latency: 345, ..entry(101, "Amy") };
    player.receive(update(ALL, vec![laggy, entry(102, "Bob"), entry(103, "Zed")]));
    player.receive(team("a_admins", "[Admin] ", Some(TeamColor::Red), "Zed"));
    player.receive(team("b_guests", "", None, "Amy"));

    let list = player.open(Action::PlayerList);
    let expected = [("Bob", "20 ms"), ("§c[Admin] §cZed§c", "20 ms"), ("Amy", "345 ms")];
    assert_eq!(rows(&list), expected.map(|(name, ping)| (name.to_owned(), ping.to_owned())));
}

#[tokio::test]
async fn the_player_list_of_the_last_server_is_gone() {
    let mut player = Player::new(MENU).await;
    player.receive(update(ALL, vec![entry(101, "carl")]));
    let text = r#"{"text":"The last server"}"#.to_owned();
    player.receive(ClientboundTabListPacket { header: text.clone(), footer: text });
    assert_eq!(listed(&player.open(Action::PlayerList)), ["carl"]);

    JavaFinishConfigurationTranslator.translate(&player.session, ClientboundFinishConfigurationPacket);
    let list = player.open(Action::PlayerList);
    assert!(listed(&list).is_empty());
    assert_eq!(list["content"].as_str().unwrap().replace("§r", "").trim(), "");
}

#[tokio::test]
async fn the_player_list_shows_what_java_shows() {
    let mut player = Player::new(MENU).await;
    let hidden = PlayerListEntry { listed: false, ..entry(103, "Vanished") };
    let first = PlayerListEntry { list_order: 5, ..entry(104, "Zoe") };
    let spectator = PlayerListEntry { game_mode: GameMode::Spectator, ..entry(105, "Aaron") };
    let named = PlayerListEntry {
        display_name: Some(r#"{"text":"[Admin] Bob","color":"gray"}"#.to_string()),
        ..entry(102, "Bob")
    };
    // The XUID of a Bedrock player is in the UUID that Floodgate gives them
    let bedrock = entry(42, ".alex");
    player.receive(update(ALL, vec![named, hidden, spectator, first, entry(101, "carl"), bedrock]));
    let [header, footer] = ["Welcome", "Have fun"].map(|text| format!(r#"{{"text":"{text}"}}"#));
    player.receive(ClientboundTabListPacket { header, footer });

    let list = player.open(Action::PlayerList);
    assert_eq!(list["content"].as_str().unwrap().replace("§r", ""), "Welcome\n\nHave fun");
    assert_eq!(listed(&list), ["Zoe", ".alex", "[Admin] Bob", "carl", "Aaron"]);
    assert!(!buttons(&list)[2].contains("§7"), "gray on gray");

    assert_eq!(player.click(Some(1)), Value::Null);
    assert_eq!(player.session.take_sent::<ShowProfilePacket>(), [ShowProfilePacket { xuid: "42".to_string() }]);

    // A Java player has no profile, so the list comes again as it is by now
    player.open(Action::PlayerList);
    let hide = PlayerListEntry { listed: false, ..entry(102, "") };
    player.receive(update(PlayerListEntryAction::UPDATE_LISTED, vec![hide]));
    player.receive(ClientboundPlayerInfoRemovePacket { profile_ids: vec![entry(104, "").profile_id] });
    assert_eq!(listed(&player.click(Some(0))), [".alex", "carl", "Aaron"]);
    assert!(player.session.take_sent::<ShowProfilePacket>().is_empty());
}

#[tokio::test]
async fn a_server_can_not_make_the_player_list_endless() {
    let mut player = Player::new(MENU).await;
    // A single text can't be longer than 64 KB, but a component can have many
    let part = format!(r#"{{"text":"{}"}}"#, "x".repeat(60_000));
    let mut entries: Vec<_> = (0..500).map(|id| entry(1000 + id, &format!("Player{id:03}"))).collect();
    entries[0].display_name = Some(part.clone());
    player.receive(update(ALL, entries));
    player.receive(ClientboundTabListPacket { header: format!("[{part},{part}]"), footer: part });
    let list = player.open(Action::PlayerList);
    let names = listed(&list);
    assert_eq!((names.len(), names[0].as_str(), names[79].as_str()), (80, "Player000", "Player079"));
    assert!(list["content"].as_str().unwrap().len() < 100);
}

#[tokio::test]
async fn nobody_keeps_a_list_that_can_not_be_opened() {
    let player = Player::new(|_| ()).await;
    assert!(player.session.extras().player_list.is_none());
    // Reading them must not need it
    player.receive(update(ALL, vec![entry(101, "carl")]));
    player.receive(ClientboundTabListPacket { header: String::new(), footer: String::new() });

    let with_button = Player::new(|extras| extras.actions.pick_block = Action::PlayerList).await;
    assert!(with_button.session.extras().player_list.is_some());
}
