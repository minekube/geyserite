use std::sync::Arc;
use std::time::{Duration, Instant};

use bedrock_protocol_rs::packet::{ClientboundCloseFormPacket, ModalFormRequestPacket};
use geyserite_protocol_java::packets::clientbound::ServerLinkType;
use nbtx::Value;
use serde_json::{json, Value as Json};

use super::*;
use crate::session::GeyserSession;
use crate::text::MinecraftLocale;

/// Makes NBT from JSON, where whole numbers are integers and booleans are bytes
fn nbt(value: Json) -> Value {
    match value {
        Json::Bool(value) => Value::Byte(i8::from(value)),
        Json::Number(value) if value.is_i64() => Value::Int(value.as_i64().unwrap() as i32),
        Json::Number(value) => Value::Float(value.as_f64().unwrap() as f32),
        Json::String(value) => Value::String(value),
        Json::Array(values) => Value::List(values.into_iter().map(nbt).collect()),
        Json::Object(map) => Value::Compound(map.into_iter().map(|(key, value)| (key, nbt(value))).collect()),
        Json::Null => unreachable!(),
    }
}

/// A player that knows the command `help`, and `op` which needs permission
struct Player(Arc<GeyserSession>);

impl Player {
    async fn new() -> Self {
        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        // A language of its own, so that other tests don't see the translations
        session.set_client_data(crate::auth::ClientData { language_code: "dialog_test".to_string(), ..Default::default() });
        let translations = r#"{"multiplayer.confirm_command.permissions_required": "Run %s?"}"#;
        MinecraftLocale::load_locale_from_string("dialog_test", translations).unwrap();
        session.set_upstream_initialized(true);
        session.set_known_commands(vec!["help".to_string(), "op".to_string()]);
        session.set_restricted_commands(vec!["op".to_string()]);
        Self(session)
    }

    fn open(&self, dialog: Json) {
        self.0.dialog_manager().open_reference(&self.0, &DialogReference::Inline(nbt(dialog)));
    }

    fn is_open(&self) -> bool {
        self.0.dialog_manager().open().is_some()
    }

    /// The only form that was sent since the last call
    fn form(&self) -> (u32, Json) {
        let forms = self.0.take_sent::<ModalFormRequestPacket>();
        assert_eq!(forms.len(), 1, "expected one form");
        (forms[0].form_id, serde_json::from_str(&forms[0].form_data).unwrap())
    }

    fn no_form(&self) -> bool {
        self.0.take_sent::<ModalFormRequestPacket>().is_empty() && !self.0.has_form_open()
    }

    /// Answers the form that was just sent, and gives it back
    fn answer(&self, answer: &str) -> Json {
        let (id, form) = self.form();
        assert!(self.0.form_cache().handle_response(id, Some(answer).filter(|it| !it.is_empty())));
        form
    }
}

fn texts(form: &Json, list: &str) -> Vec<String> {
    form[list].as_array().unwrap().iter().map(|it| it["text"].as_str().unwrap().replace("§r", "")).collect()
}

fn notice(after_action: &str, action: Json) -> Json {
    json!({
        "type": "minecraft:notice",
        "title": "Title",
        "body": [{"type": "minecraft:plain_message", "contents": "One"},
                 {"type": "minecraft:item", "item": {}},
                 {"type": "plain_message", "contents": {"text": "Two"}}],
        "after_action": after_action,
        "action": {"label": "Go", "action": action},
    })
}

#[tokio::test]
async fn a_notice_shows_its_text_and_closes() {
    let player = Player::new().await;
    player.open(notice("close", json!({"type": "run_command", "command": "/help"})));
    let form = player.answer("0");
    assert_eq!(form["type"], "form");
    assert_eq!(form["content"].as_str().unwrap().replace("§r", ""), "One\n\nTwo");
    assert_eq!(texts(&form, "buttons"), ["Go"]);
    assert!(!player.is_open() && player.no_form());
}

#[tokio::test]
async fn after_action_none_keeps_the_dialog_open() {
    let player = Player::new().await;
    player.open(notice("none", json!({"type": "run_command", "command": "help"})));
    player.answer("0");
    assert!(player.is_open());
    // Escape closes it anyway
    player.answer("");
    assert!(!player.is_open() && player.no_form());
}

#[tokio::test]
async fn a_dialog_that_can_not_be_closed_opens_again() {
    let player = Player::new().await;
    let mut dialog = notice("close", json!({"type": "run_command", "command": "help"}));
    dialog["can_close_with_escape"] = false.into();
    player.open(dialog);
    player.answer("");
    player.answer("");
    player.answer("0");
    assert!(!player.is_open() && player.no_form());
}

#[tokio::test]
async fn commands_that_need_permission_are_confirmed() {
    let player = Player::new().await;
    player.open(notice("close", json!({"type": "run_command", "command": "/op me"})));
    player.answer("0");
    let form = player.answer("false");
    assert_eq!(form["type"], "modal");
    assert!(form["content"].as_str().unwrap().contains("op me"));
    // No goes back to the dialog
    player.answer("0");
    player.answer("true");
    assert!(!player.is_open() && player.no_form());
}

#[tokio::test]
async fn unknown_commands_are_confirmed_when_closing_too() {
    let player = Player::new().await;
    player.open(notice("none", json!({"type": "run_command", "command": "secret"})));
    player.answer("");
    player.answer("");
    // Closing the question also goes back to the dialog
    player.answer("");
    player.answer("true");
    assert!(!player.is_open() && player.no_form());
}

#[tokio::test]
async fn links_are_shown_as_text() {
    let player = Player::new().await;
    player.open(notice("close", json!({"type": "open_url", "url": "https://example.com"})));
    player.answer("0");
    let form = player.answer("0");
    assert!(form["content"].as_str().unwrap().contains("\n\nhttps://example.com\n\n"), "{form}");
    assert!(!player.is_open() && player.no_form());
}

#[tokio::test]
async fn waiting_for_the_server_gets_a_button_after_five_seconds() {
    let player = Player::new().await;
    player.open(notice("wait_for_response", json!({"type": "custom", "id": "a:b"})));
    player.answer("0");
    let form = player.answer("");
    assert_eq!(texts(&form, "buttons"), Vec::<String>::new());
    // It can't be closed yet
    player.form();
    player.0.dialog_manager().tick(&player.0);
    assert!(player.0.take_sent::<ModalFormRequestPacket>().is_empty());

    player.0.take_sent::<ClientboundCloseFormPacket>();
    let holder = player.0.dialog_manager().open().unwrap();
    holder.wait_since(Instant::now().checked_sub(Duration::from_secs(6)).unwrap());
    player.0.dialog_manager().tick(&player.0);
    assert_eq!(player.0.take_sent::<ClientboundCloseFormPacket>().len(), 1);
    let form = player.answer("0");
    assert_eq!(texts(&form, "buttons").len(), 1);
    assert!(!player.is_open() && player.no_form());
}

#[tokio::test]
async fn a_new_dialog_replaces_the_open_one() {
    let player = Player::new().await;
    player.open(notice("close", json!({"type": "run_command", "command": "op"})));
    player.form();
    player.open(notice("close", json!({"type": "show_dialog", "dialog": notice("close", json!({}))})));
    let form = player.answer("0");
    assert_eq!(form["title"].as_str().unwrap().replace("§r", ""), "Title");
    player.answer("0");
    assert!(!player.is_open() && player.no_form());

    player.open(notice("close", json!({})));
    player.form();
    player.0.close_dialog();
    assert!(!player.is_open() && player.no_form());
}

fn with_inputs(action: Json) -> Json {
    json!({
        "type": "multi_action",
        "title": "Title",
        "after_action": "none",
        "body": {"type": "plain_message", "contents": "Text"},
        "inputs": [
            {"type": "text", "key": "name", "label": "Name", "max_length": 5, "initial": "abc"},
            {"type": "boolean", "key": "flag", "label": "Flag", "on_true": "yes", "on_false": "no"},
            {"type": "number_range", "key": "size", "label": "Size", "start": 2, "end": 10},
            {"type": "single_option", "key": "color", "label": "Color", "label_visible": false,
             "options": [{"id": "r", "display": "Red"}, {"id": "g", "initial": true}]},
        ],
        "actions": [{"label": "First", "action": {}}, {"label": "Second", "action": action}],
        "exit_action": {"label": "Exit"},
    })
}

#[tokio::test]
async fn inputs_replace_the_variables_of_a_command() {
    let player = Player::new().await;
    let command = "op $(name) $(flag) $(size) $(color) $(other)!";
    player.open(with_inputs(json!({"type": "dynamic/run_command", "template": command})));
    let form = player.answer(r#"[null, "Alex", true, 7.0, 0, 1]"#);
    let kinds: Vec<_> = form["content"].as_array().unwrap().iter().map(|it| it["type"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["label", "input", "toggle", "slider", "dropdown", "dropdown"]);
    let part = |index: usize| &form["content"][index];
    assert_eq!((part(1)["default"].as_str(), part(3)["default"].as_f64()), (Some("abc"), Some(6.0)));
    assert_eq!((part(4)["default"].as_u64(), part(4)["text"].as_str()), (Some(1), Some("")));
    assert_eq!(part(5)["options"].as_array().unwrap().len(), 3);

    let question = player.answer("false");
    assert!(question["content"].as_str().unwrap().contains("op Alex yes 7 r !"), "{question}");
    // The dialog is back with what the player entered
    let (_, form) = player.form();
    assert_eq!(form["content"][1]["default"], "Alex");
    assert_eq!(form["content"][2]["default"], true);
    assert_eq!(form["content"][4]["default"], 0);
}

#[tokio::test]
async fn a_text_that_is_too_long_must_be_changed() {
    let player = Player::new().await;
    player.open(with_inputs(json!({"type": "run_command", "command": "op"})));
    // Newer clients leave out the labels
    player.answer(r#"["too long", false, 2, 1, 1]"#);
    let (_, form) = player.form();
    let labels = texts(&form, "content");
    assert!(labels[1].starts_with("§c") && labels[2].starts_with("§c"), "{labels:?}");
    assert_eq!(form["content"][3]["default"], "too long");
}

#[tokio::test]
async fn the_last_option_is_the_exit_action() {
    let player = Player::new().await;
    let mut dialog = with_inputs(json!({}));
    dialog["after_action"] = "close".into();
    player.open(dialog.clone());
    player.answer(r#"["a", false, 2, 1, 2]"#);
    assert!(!player.is_open() && player.no_form());
    // An answer that doesn't fit the form is like closing it
    player.open(dialog);
    player.answer(r#"["a"]"#);
    assert!(!player.is_open() && player.no_form());
}

#[test]
fn inputs_are_sent_as_nbt() {
    let map = nbt(with_inputs(json!({})));
    let dialog = Dialog::read(&map).unwrap();
    let expected = nbt(json!({"name": "abc", "flag": false, "size": 6.0, "color": "g"}));
    assert_eq!(Value::Compound(dialog.default_inputs().to_nbt()), expected);
}

#[test]
fn invalid_dialogs_do_not_leak_their_texts() {
    for dialog in [
        json!({"type": "secret"}),
        json!({"type": "confirmation", "title": "secret", "yes": {"label": "secret"}}),
        json!({"type": "notice", "body": ["secret"]}),
        json!({"type": "notice", "action": {"action": {"type": "show_dialog"}, "label": "secret"}}),
    ] {
        let error = Dialog::read(&nbt(dialog)).unwrap_err();
        assert!(!error.contains("secret"), "{error}");
    }
}

fn list(tag: &str) -> Json {
    json!({"type": "dialog_list", "title": "List", "dialogs": tag, "exit_action": {"label": "Back"}})
}

fn load(player: &Player, quick_actions: Vec<i32>, additions: Vec<i32>) {
    use geyserite_protocol_java::data::ResourceKey;
    let mut second = notice("close", json!({}));
    second["external_title"] = "Second".into();
    let dialogs = vec![
        ("minecraft:custom_options".to_string(), nbt(list("#pause_screen_additions"))),
        ("minecraft:quick_actions".to_string(), nbt(list("#minecraft:quick_actions"))),
        ("minecraft:server_links".to_string(), nbt(json!({"type": "server_links", "title": "Links"}))),
        ("a:first".to_string(), nbt(notice("close", json!({"type": "show_dialog", "dialog": "a:second"})))),
        ("a:second".to_string(), nbt(second)),
    ];
    player.0.registry_cache().write().load_dialogs(dialogs);
    let tags = [("quick_actions", quick_actions), ("pause_screen_additions", additions)];
    let tags = tags.into_iter().map(|(tag, ids)| (ResourceKey::minecraft(tag), ids)).collect();
    player.0.tag_cache().load_tags([(ResourceKey::minecraft("dialog"), tags)].into());
}

#[tokio::test]
async fn quick_actions_open_the_dialog_or_a_list() {
    let player = Player::new().await;
    load(&player, vec![], vec![]);
    player.0.open_quick_actions();
    assert!(!player.is_open() && player.no_form());

    load(&player, vec![3], vec![]);
    player.0.open_quick_actions();
    player.answer("0");
    let form = player.answer("0");
    assert_eq!(texts(&form, "buttons"), ["Go"]);
    assert!(!player.is_open());

    load(&player, vec![3, 4], vec![]);
    player.0.open_quick_actions();
    let form = player.answer("1");
    assert_eq!(texts(&form, "buttons"), ["Title", "Second", "Back"]);
    player.answer("0");
    assert!(!player.is_open());
}

#[tokio::test]
async fn pause_screen_additions_can_be_the_server_links() {
    use crate::translator::protocol::java::JavaServerLinksTranslator;
    use crate::translator::PacketTranslator;
    use geyserite_protocol_java::packets::clientbound::{ClientboundServerLinksPacket, ServerLinkEntry};

    let player = Player::new().await;
    load(&player, vec![], vec![]);
    player.0.open_pause_screen_additions();
    assert!(player.no_form());

    let link = |link_type| ServerLinkEntry { link_type, url: "https://example.com".to_string() };
    let links = vec![link(ServerLinkType::BuiltIn(0)), link(ServerLinkType::Custom(r#"{"text":"Shop"}"#.to_string()))];
    JavaServerLinksTranslator.translate(&player.0, ClientboundServerLinksPacket { links });
    player.0.open_pause_screen_additions();
    let form = player.answer("1");
    assert_eq!(texts(&form, "buttons")[1], "Shop");
    assert!(player.answer("0")["content"].as_str().unwrap().contains("https://example.com"));

    load(&player, vec![], vec![3, 4]);
    player.0.open_pause_screen_additions();
    assert_eq!(texts(&player.form().1, "buttons"), ["Title", "Second", "Back"]);
}
