//! From the packet of the server to the form, and from the answer of the player to the packet

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::packet::{ModalFormRequestPacket, ModalFormResponsePacket, VersionedPacket};
use bedrock_protocol_rs::types::VarIntRead;
use geyserite_protocol_java::data::ResourceKey;
use geyserite_protocol_java::packets::clientbound::{
    ClientboundClearDialogPacket, ClientboundServerLinksPacket, ClientboundShowDialogGamePacket, DialogHolder,
    RegistryEntry, ServerLinkEntry, ServerLinkType,
};
use geyserite_protocol_java::packets::serverbound::{
    ServerboundChatCommandSignedPacket, ServerboundCustomClickActionPacket,
};
use geyserite_protocol_java::MinecraftPacket;
use nbtx::Value;
use serde_json::{json, Value as Json};
use serial_test::serial;

use crate::privacy::tests::logged;
use crate::session::GeyserSession;
use crate::text::{GeyserLocale, MinecraftLocale};
use crate::translator::protocol::bedrock::modal_form_response::BedrockModalFormResponseTranslator;
use crate::translator::protocol::java::clear_dialog::JavaClearDialogTranslator;
use crate::translator::protocol::java::registry_data::{ClientboundRegistryDataPacket, JavaRegistryDataTranslator};
use crate::translator::protocol::java::server_links::JavaServerLinksTranslator;
use crate::translator::protocol::java::show_dialog_game::JavaShowDialogGameTranslator;
use crate::translator::PacketTranslator;

/// NBT with the numbers as float or int
fn nbt(json: &Json) -> Value {
    match json {
        Json::Null => panic!("there is no null in NBT"),
        Json::Bool(value) => Value::Byte(i8::from(*value)),
        Json::Number(value) if value.is_f64() => Value::Float(value.as_f64().unwrap() as f32),
        Json::Number(value) => Value::Int(value.as_i64().unwrap() as i32),
        Json::String(value) => Value::String(value.clone()),
        Json::Array(values) => Value::List(values.iter().map(nbt).collect()),
        Json::Object(values) => Value::Compound(values.iter().map(|(key, value)| (key.clone(), nbt(value))).collect()),
    }
}

/// A button that tells the server its name
fn button(name: &str) -> Json {
    json!({ "label": name, "action": { "type": "custom", "id": name } })
}

fn java(key: &str) -> String {
    MinecraftLocale::get_locale_string(key, "en_US")
}

fn geyser(key: &str, args: &[&str]) -> String {
    GeyserLocale::get_player_locale_string(key, "en_US", args)
}

struct Player {
    session: Arc<GeyserSession>,
    form_id: u32,
}

impl Player {
    async fn new() -> Self {
        let session = GeyserSession::shared_for_test().await;
        session.set_upstream_initialized(true);
        session.set_command_names(["say", "stop"].into_iter().collect(), ["stop"].into_iter().collect());
        Self { session, form_id: 0 }
    }

    /// Opens a dialog like `/dialog show` does
    fn show(&mut self, dialog: Json) -> Json {
        let dialog = DialogHolder::Custom(nbt(&dialog));
        JavaShowDialogGameTranslator.translate(&self.session, ClientboundShowDialogGamePacket { dialog });
        self.form()
    }

    /// The form that was opened last, null if there is no new one. Every text of the server starts
    /// with a reset of the format, which is left out here.
    fn form(&mut self) -> Json {
        serde_json::from_str(&self.raw_form().replace("§r", "")).unwrap()
    }

    fn raw_form(&mut self) -> String {
        let form = self.session.take_sent::<ModalFormRequestPacket>().pop();
        form.map_or("null".to_string(), |form| {
            self.form_id = form.form_id;
            form.form_data
        })
    }

    /// Answers the last form, `None` closes it. Gives the form that comes next.
    fn answer(&mut self, answer: Option<Json>) -> Json {
        let form_data = answer.map(|answer| answer.to_string());
        let packet = ModalFormResponsePacket { form_id: self.form_id, form_data, cancel_reason: None };
        BedrockModalFormResponseTranslator.translate(&self.session, packet);
        self.form()
    }

    fn click(&mut self, button: usize) -> Json {
        self.answer(Some(json!(button)))
    }

    fn is_dialog_open(&self) -> bool {
        self.session.has_form_open()
    }

    /// The custom actions that were sent to the server
    fn actions(&self) -> Vec<(String, Value)> {
        let sent = std::mem::take(&mut *self.session.sent_java_packets.lock());
        let read = |(id, mut data)| {
            assert_eq!(id, ServerboundCustomClickActionPacket::PACKET_ID);
            let packet = ServerboundCustomClickActionPacket::deserialize(&mut data).unwrap();
            (packet.id, packet.payload.unwrap())
        };
        sent.into_iter().map(read).collect()
    }

    fn action_ids(&self) -> Vec<String> {
        self.actions().into_iter().map(|(id, _)| id).collect()
    }

    fn commands(&self) -> Vec<String> {
        let sent = std::mem::take(&mut *self.session.sent_java_packets.lock());
        let read = |(_, mut data)| ServerboundChatCommandSignedPacket::deserialize(&mut data).unwrap().command;
        sent.into_iter().map(read).collect()
    }

    /// The registry of dialogs with the keys and the titles of its dialogs, and the tags of it
    fn load_registry(&self, dialogs: Vec<(&str, Json)>, tags: &[(&str, &[i32])]) {
        let entry =
            |(id, dialog): (&str, Json)| RegistryEntry { id: format!("minecraft:{id}"), data: Some(nbt(&dialog)) };
        let entries = dialogs.into_iter().map(entry).collect();
        let packet = ClientboundRegistryDataPacket { registry_id: "minecraft:dialog".to_string(), entries };
        JavaRegistryDataTranslator.translate(&self.session, packet);
        let tags = tags.iter().map(|(tag, ids)| (ResourceKey::new("minecraft", *tag), ids.to_vec())).collect();
        let cache = self.session.java_registry_cache();
        cache.load_tags(HashMap::from([(ResourceKey::new("minecraft", "dialog"), tags)]));
        cache.freeze();
    }

    fn load_links(&self) {
        let link = |link_type, url: &str| ServerLinkEntry { link_type, url: url.to_string() };
        let links = vec![
            link(ServerLinkType::BuiltIn(0), "https://example.org/bugs"),
            link(ServerLinkType::BuiltIn(9), "https://example.org/news"),
            link(ServerLinkType::Custom(json!({ "text": "Map" }).to_string()), "https://example.org/map"),
        ];
        JavaServerLinksTranslator.translate(&self.session, ClientboundServerLinksPacket { links });
    }
}

fn button_texts(form: &Json) -> Vec<&str> {
    form["buttons"].as_array().unwrap().iter().map(|button| button["text"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn a_dialog_without_inputs_is_a_text_with_buttons() {
    let mut player = Player::new().await;
    let form = player.show(json!({
        "type": "minecraft:notice",
        "title": { "text": "News" },
        "body": [
            { "type": "minecraft:plain_message", "contents": "First" },
            { "type": "minecraft:item", "item": { "id": "minecraft:stone" } },
            { "type": "plain_message", "contents": { "text": "Second" } },
        ],
        "action": button("read"),
    }));
    assert_eq!(
        (&form["type"], &form["title"], &form["content"]),
        (&json!("form"), &json!("News"), &json!("First\n\nSecond"))
    );
    assert_eq!(button_texts(&form), ["read"]);
    assert_eq!(player.click(0), Json::Null);
    assert_eq!(player.actions(), [("minecraft:read".to_string(), nbt(&json!({})))]);
    assert!(!player.is_dialog_open());

    // One body can be without a list, and the button isn't necessary
    let form = player.show(json!({
        "type": "notice", "title": "a", "body": { "type": "plain_message", "contents": "Only" },
    }));
    assert_eq!(form["content"], "Only");
    assert_eq!(button_texts(&form), [java("gui.ok")]);
    player.click(0);
    assert!(player.actions().is_empty() && !player.is_dialog_open());

    let form = player.show(json!({ "type": "confirmation", "title": "a", "yes": button("yes"), "no": button("no") }));
    assert_eq!(button_texts(&form), ["yes", "no"]);
    player.click(1);
    assert_eq!(player.action_ids(), ["minecraft:no"]);

    let actions = [button("one"), button("two")];
    let form = player.show(json!({
        "type": "multi_action", "title": "a", "actions": actions, "exit_action": button("exit"),
    }));
    assert_eq!(button_texts(&form), ["one", "two", "exit"]);
    player.click(2);
    assert_eq!(player.action_ids(), ["minecraft:exit"]);
}

#[tokio::test]
async fn the_texts_of_a_form_are_limited_together() {
    use crate::translator::text_budget::growing_text;

    let mut player = Player::new().await;
    let text = growing_text(2);
    let body = json!({ "type": "plain_message", "contents": text });
    let button = json!({ "label": text });
    let option = json!({ "id": "a", "display": text });
    let input = json!({ "type": "single_option", "key": "key", "label": text, "options": vec![option; 10] });
    let dialog = json!({
        "type": "multi_action", "title": text, "body": vec![body; 20], "actions": vec![button; 20],
    });
    let mut with_inputs = dialog.clone();
    with_inputs["inputs"] = json!(vec![input; 10]);
    for dialog in [dialog, with_inputs] {
        let dialog = DialogHolder::Custom(nbt(&dialog));
        JavaShowDialogGameTranslator.translate(&player.session, ClientboundShowDialogGamePacket { dialog });
        // Our own codec doesn't read texts that are as long
        let mut packet = player.session.sent_packets.lock().pop().unwrap();
        assert_eq!(packet.read_unsigned_var_int().unwrap(), ModalFormRequestPacket::packet_id());
        player.form_id = packet.read_unsigned_var_int().unwrap();
        // Without what JSON needs for the line breaks
        let length = String::from_utf8_lossy(&packet).replace("\\n", " ").len();
        assert!((10_000..500_000).contains(&length), "{length}");
        player.answer(None);
    }
}

#[tokio::test]
async fn texts_do_not_take_over_the_format_of_the_form() {
    let mut player = Player::new().await;
    let dialog = nbt(&json!({
        "type": "notice",
        "title": { "text": "Red", "color": "red" },
        "action": { "label": "Plain" },
    }));
    let packet = ClientboundShowDialogGamePacket { dialog: DialogHolder::Custom(dialog) };
    JavaShowDialogGameTranslator.translate(&player.session, packet);
    let form: Json = serde_json::from_str(&player.raw_form()).unwrap();
    assert_eq!((&form["title"], &form["buttons"][0]["text"]), (&json!("§r§cRed"), &json!("§rPlain")));
}

#[tokio::test]
#[serial]
async fn texts_are_translated_when_the_player_sees_them() {
    let translate = |key: &str| json!({ "translate": key });
    let mut player = Player::new().await;
    let text = |name: &str| json!({ "type": "text", "key": name, "label": translate("dialog.label") });
    let options = json!([{ "id": "a", "display": translate("dialog.option") }, { "id": "b" }]);
    let option = json!({ "type": "single_option", "key": "b", "label": translate("dialog.label"), "options": options });
    player.show(json!({
        "type": "multi_action",
        "title": translate("dialog.title"),
        "body": { "type": "plain_message", "contents": translate("dialog.body") },
        "after_action": "none",
        "inputs": [text("a"), option],
        "actions": [{ "label": translate("dialog.button"), "action": { "type": "custom", "id": "a" } }],
    }));
    // The dialog was read in the other language
    let translations = json!({
        "dialog.title": "Titel", "dialog.body": "Inhalt", "dialog.label": "Feld", "dialog.option": "Wahl",
        "dialog.button": "Knopf",
    });
    MinecraftLocale::load_locale_from_string("xx_dialogs", &translations.to_string()).unwrap();
    player.session.set_language_for_test("xx_dialogs");
    let form = player.answer(Some(json!([null, "", 0, 0])));
    let texts: Vec<_> = form["content"].as_array().unwrap().iter().map(|field| &field["text"]).collect();
    assert_eq!(
        (&form["title"], &texts[..3]),
        (&json!("Titel"), &[&json!("Inhalt"), &json!("Feld"), &json!("Feld")][..])
    );
    assert_eq!(
        (&form["content"][2]["options"], &form["content"][3]["options"]),
        (&json!(["Wahl", "b"]), &json!(["Knopf"]))
    );

    // Only components are translated, a text that looks like a key isn't one
    let form = player.show(json!({ "type": "notice", "title": "dialog.title", "action": { "label": "" } }));
    assert_eq!((&form["title"], button_texts(&form)), (&json!("dialog.title"), vec![""]));
}

#[tokio::test]
async fn a_broken_dialog_does_not_close_the_open_one() {
    let mut player = Player::new().await;
    player.show(json!({ "type": "notice", "title": "a", "action": button("ok") }));
    for broken in [
        json!({ "type": "unknown", "title": "a" }),
        json!({ "type": "confirmation", "title": "a", "yes": button("yes") }),
        json!({ "type": "notice", "title": "a", "inputs": [{ "type": "unknown", "key": "a", "label": "a" }] }),
        json!({ "type": "notice", "title": "a", "body": 5 }),
        json!({ "type": "notice", "title": { "unknown": "a" } }),
        json!({ "type": "notice", "title": "a", "action": {
            "label": "a", "action": { "type": "show_dialog", "dialog": "missing" },
        } }),
        json!({ "type": "dialog_list", "title": "a", "dialogs": ["missing"] }),
    ] {
        assert_eq!(player.show(broken), Json::Null);
    }
    player.click(0);
    assert_eq!(player.action_ids(), ["minecraft:ok"]);
}

/// One input of each type and two buttons
fn questions(after_action: &str) -> Json {
    json!({
        "type": "multi_action",
        "title": "Questions",
        "body": { "type": "plain_message", "contents": "Fill in" },
        "after_action": after_action,
        "inputs": [
            { "type": "text", "key": "name", "label": "Name", "initial": "Steve", "max_length": 6 },
            { "type": "text", "key": "hidden", "label": "Hidden", "label_visible": false },
            { "type": "boolean", "key": "pvp", "label": "PvP", "initial": true, "on_true": "on", "on_false": "off" },
            { "type": "number_range", "key": "size", "label": "Size", "start": 1.0, "end": 4.0, "step": 0.5 },
            { "type": "single_option", "key": "team", "label": "Team", "options": [
                { "id": "red" }, { "id": "blue", "display": { "text": "Blue team" }, "initial": true },
            ] },
        ],
        "actions": [
            { "label": "Say", "action": {
                "type": "dynamic/run_command", "template": "/say $(name) $(pvp) $(size) $(team) $(missing)$5",
            } },
            { "label": "Send", "action": {
                "type": "dynamic/custom", "id": "a:b", "additions": { "extra": 7, "pvp": "replaced" },
            } },
        ],
        "exit_action": button("exit"),
    })
}

#[tokio::test]
async fn inputs_are_fields_and_their_values_go_to_the_server() {
    let mut player = Player::new().await;
    let form = player.show(questions("close"));
    let select = geyser("geyser.dialogs.select_action", &[]);
    assert_eq!(
        form,
        json!({ "type": "custom_form", "title": "Questions", "content": [
            { "type": "label", "text": "Fill in" },
            { "type": "input", "text": "Name", "placeholder": "", "default": "Steve" },
            { "type": "input", "text": "", "placeholder": "", "default": "" },
            { "type": "toggle", "text": "PvP", "default": true },
            { "type": "slider", "text": "Size", "min": 1.0, "max": 4.0, "step": 0.5, "default": 2.5 },
            { "type": "dropdown", "text": "Team", "options": ["red", "Blue team"], "default": 1 },
            { "type": "dropdown", "text": select, "options": ["Say", "Send", "exit"], "default": 0 },
        ] })
    );
    assert_eq!(player.answer(Some(json!([null, "Alex", "", false, 3.0, 0, 0]))), Json::Null);
    assert_eq!(player.commands(), ["say Alex off 3 red $5"]);

    player.show(questions("close"));
    player.answer(Some(json!([null, "Alex", "x", true, 1.5, 1, 1])));
    let expected = json!({ "name": "Alex", "hidden": "x", "pvp": "replaced", "size": 1.5, "team": "blue", "extra": 7 });
    assert_eq!(player.actions(), [("a:b".to_string(), nbt(&expected))]);

    player.show(questions("close"));
    player.answer(Some(json!([null, "Alex", "", true, 1.5, 1, 0])));
    assert_eq!(player.commands(), ["say Alex on 1.5 blue $5"]);

    player.show(questions("close"));
    player.answer(Some(json!([null, "Alex", "", true, 1.5, 1, 2])));
    assert_eq!(player.action_ids(), ["minecraft:exit"]);
}

#[tokio::test]
async fn only_texts_and_options_can_hide_their_label() {
    let mut player = Player::new().await;
    let input = |kind: &str| json!({ "type": kind, "key": kind, "label": kind, "label_visible": false, "end": 1.0, "options": [{ "id": "a" }] });
    let inputs = ["text", "single_option", "boolean", "number_range"].map(input);
    // The only button of a notice needs no field to choose it
    let form = player.show(json!({ "type": "notice", "title": "a", "inputs": inputs, "action": button("ok") }));
    let texts: Vec<_> = form["content"].as_array().unwrap().iter().map(|field| &field["text"]).collect();
    assert_eq!(texts, ["", "", "boolean", "number_range"]);
    player.answer(Some(json!(["", 0, false, 0.0])));
    assert_eq!(player.action_ids(), ["minecraft:ok"]);
}

#[tokio::test]
async fn a_text_that_is_too_long_has_to_be_changed() {
    let mut player = Player::new().await;
    player.show(questions("close"));
    // Java counts UTF-16, so the emoji is 2 of the 7
    let form = player.answer(Some(json!([null, "Steve\u{1F600}", "x", false, 4.0, 0, 1])));
    assert!(player.actions().is_empty());
    let limit = geyser("geyser.dialogs.text_input_limit", &["6"]);
    let error = format!("§c{}", geyser("geyser.dialogs.input_validation_error", &[&limit]));
    let adjust = format!("§c{}", geyser("geyser.dialogs.input_adjust", &[]));
    let fields = form["content"].as_array().unwrap();
    assert_eq!((&fields[1]["text"], &fields[2]["text"]), (&json!(error), &json!(adjust)));
    let values: Vec<_> = fields[3..8].iter().map(|field| &field["default"]).collect();
    assert_eq!(values, [&json!("Steve\u{1F600}"), &json!("x"), &json!(false), &json!(4.0), &json!(0)]);

    player.answer(Some(json!([null, null, null, "Alex", "x", false, 4.0, 0, 1])));
    assert_eq!(player.action_ids(), ["a:b"]);
    assert!(!player.is_dialog_open());
}

fn run(command: &str, after_action: &str) -> Json {
    json!({
        "type": "multi_action",
        "title": "Run",
        "after_action": after_action,
        "actions": [{ "label": "Run", "action": { "type": "run_command", "command": command } }],
    })
}

#[tokio::test]
async fn the_player_confirms_unknown_and_restricted_commands() {
    let mut player = Player::new().await;
    player.show(run("say hi", "close"));
    assert_eq!(player.click(0), Json::Null);
    assert_eq!(player.commands(), ["say hi"]);

    for (command, reason) in [("/stop now", "permissions_required"), ("/unknown", "parse_errors")] {
        player.show(run(command, "close"));
        let question = player.click(0);
        assert_eq!(
            (&question["type"], &question["title"]),
            (&json!("modal"), &json!(java("multiplayer.confirm_command.title")))
        );
        let reason = java(&format!("multiplayer.confirm_command.{reason}"));
        let before_the_command = reason.split("%s").next().unwrap();
        assert!(question["content"].as_str().unwrap().starts_with(before_the_command));
        assert_eq!((&question["button1"], &question["button2"]), (&json!(java("gui.yes")), &json!(java("gui.no"))));
        assert!(player.commands().is_empty());

        // Both "no" and closing it lead back to the dialog
        assert_eq!(player.answer(Some(json!(false)))["title"], "Run");
        player.click(0);
        assert_eq!(player.answer(None)["title"], "Run");
        assert!(player.commands().is_empty());

        player.click(0);
        assert_eq!(player.answer(Some(json!(true))), Json::Null);
        assert_eq!(player.commands(), [command.trim_start_matches('/')]);
        assert!(!player.is_dialog_open());
    }
}

#[tokio::test]
async fn a_link_is_shown_and_the_after_action_waits_for_that() {
    let mut player = Player::new().await;
    let show_link = |after_action| {
        let action = json!({ "label": "Link", "action": { "type": "open_url", "url": "https://example.org" } });
        json!({ "type": "notice", "title": "Links", "after_action": after_action, "action": action })
    };
    for (answer, after_action, next) in
        [(Some(json!(0)), "close", Json::Null), (None, "close", Json::Null), (None, "none", json!("Links"))]
    {
        player.show(show_link(after_action));
        let link = player.click(0);
        assert_eq!(link["title"], java("chat.link.open"));
        assert!(link["content"].as_str().unwrap().contains("\n\nhttps://example.org\n\n"));
        assert_eq!(player.answer(answer)["title"], next);
        assert_eq!(player.is_dialog_open(), !next.is_null());
    }
}

#[tokio::test]
async fn closing_a_dialog_counts_as_escape() {
    let mut player = Player::new().await;
    let dialog = |can_close: bool| {
        json!({
            "type": "multi_action", "title": "a", "can_close_with_escape": can_close,
            "actions": [button("one")], "exit_action": button("exit"),
        })
    };
    player.show(dialog(true));
    assert_eq!(player.answer(None), Json::Null);
    assert_eq!(player.action_ids(), ["minecraft:exit"]);
    assert!(!player.is_dialog_open());

    let form = player.show(dialog(false));
    assert_eq!(player.answer(None), form);
    assert!(player.actions().is_empty());

    // Neither another dialog nor the server run the action for closing it
    player.show(dialog(true));
    JavaClearDialogTranslator.translate(&player.session, ClientboundClearDialogPacket);
    assert!(player.actions().is_empty() && !player.is_dialog_open());

    // A command that isn't confirmed keeps the dialog open, a confirmed one closes it
    let mut closing_command = dialog(true);
    closing_command["exit_action"] = run("/unknown", "none")["actions"][0].clone();
    closing_command["after_action"] = json!("none");
    player.show(closing_command);
    player.answer(None);
    assert_eq!(player.answer(Some(json!(false)))["title"], "a");
    player.answer(None);
    assert_eq!(player.answer(Some(json!(true))), Json::Null);
    assert_eq!(player.commands(), ["unknown"]);
    assert!(!player.is_dialog_open());
}

#[tokio::test]
async fn a_dialog_that_stays_open_keeps_what_was_filled_in() {
    let mut player = Player::new().await;
    player.show(questions("none"));
    let form = player.answer(Some(json!([null, "Alex", "x", false, 1.5, 0, 1])));
    assert_eq!(player.action_ids(), ["a:b"]);
    let values: Vec<_> = form["content"].as_array().unwrap()[1..6].iter().map(|field| &field["default"]).collect();
    assert_eq!(values, [&json!("Alex"), &json!("x"), &json!(false), &json!(1.5), &json!(0)]);
}

#[tokio::test(start_paused = true)]
async fn the_player_can_go_back_if_the_server_does_not_respond() {
    let mut player = Player::new().await;
    let dialog =
        json!({ "type": "notice", "title": "a", "after_action": "wait_for_response", "action": button("wait") });
    player.show(dialog.clone());
    let waiting = player.click(0);
    assert_eq!(player.action_ids(), ["minecraft:wait"]);
    assert_eq!(waiting["title"], java("gui.waitingForResponse.title"));
    assert_eq!(waiting["content"], geyser("geyser.dialogs.waiting_for_response", &[]));
    assert!(button_texts(&waiting).is_empty());
    assert_eq!(player.answer(None), waiting);

    tokio::time::advance(Duration::from_secs(5)).await;
    player.session.dialog_manager().tick(&player.session);
    assert_eq!(player.form(), Json::Null);
    tokio::time::advance(Duration::from_millis(50)).await;
    player.session.dialog_manager().tick(&player.session);
    let waiting = player.form();
    assert_eq!(waiting["content"], geyser("geyser.dialogs.waiting_for_a_while", &[]));
    assert_eq!(button_texts(&waiting), [java("gui.back")]);
    player.session.dialog_manager().tick(&player.session);
    assert_eq!(player.form(), Json::Null);
    player.click(0);
    assert!(!player.is_dialog_open());

    // The next dialog of the server replaces the waiting
    player.show(dialog.clone());
    player.click(0);
    assert_eq!(player.show(dialog)["title"], "a");
    tokio::time::advance(Duration::from_secs(6)).await;
    player.session.dialog_manager().tick(&player.session);
    assert_eq!(player.form(), Json::Null);
}

#[tokio::test]
async fn a_list_shows_the_dialogs_of_the_registry() {
    let mut player = Player::new().await;
    let notice = |title: &str| json!({ "type": "notice", "title": title });
    let mut rules = notice("Rules");
    rules["external_title"] = json!("Read the rules");
    player.load_registry(vec![("rules", rules), ("help", notice("Help"))], &[("menu", &[1, 0])]);
    let list = |dialogs: Json| json!({ "type": "dialog_list", "title": "List", "dialogs": dialogs });
    for (dialogs, buttons) in [
        (json!("#menu"), vec!["Help", "Read the rules"]),
        (json!("help"), vec!["Help"]),
        (json!(["minecraft:rules", "help"]), vec!["Read the rules", "Help"]),
        (notice("Inline"), vec!["Inline"]),
        (json!([notice("A"), notice("B")]), vec!["A", "B"]),
        // Both in one list, where NBT needs a compound around the key
        (json!([{ "": "help" }, notice("B")]), vec!["Help", "B"]),
        (json!("#missing"), vec![]),
    ] {
        assert_eq!(button_texts(&player.show(list(dialogs))), buttons);
    }

    player.show(list(json!("#menu")));
    assert_eq!(player.click(1)["title"], "Rules");

    for dialog in [json!("help"), notice("Help")] {
        let action = json!({ "label": "Next", "action": { "type": "show_dialog", "dialog": dialog } });
        player.show(json!({ "type": "notice", "title": "a", "action": action }));
        assert_eq!(player.click(0)["title"], "Help");
    }

    let packet = |id| ClientboundShowDialogGamePacket { dialog: DialogHolder::RegistryId(id) };
    JavaShowDialogGameTranslator.translate(&player.session, packet(0));
    assert_eq!(player.form()["title"], "Rules");
    JavaShowDialogGameTranslator.translate(&player.session, packet(2));
    assert_eq!(player.form(), Json::Null);
}

#[tokio::test]
async fn links_of_the_server_have_a_dialog() {
    let mut player = Player::new().await;
    player.load_links();
    let form = player.show(json!({ "type": "server_links", "title": "Links", "exit_action": button("exit") }));
    let names = [java("known_server_link.report_bug"), java("known_server_link.announcements"), "Map".to_string()];
    assert_eq!(button_texts(&form)[..3], names);
    assert_eq!(button_texts(&form)[3], "exit");
    assert!(player.click(2)["content"].as_str().unwrap().contains("https://example.org/map"));
}

#[tokio::test]
async fn commands_open_the_dialogs_of_the_pause_menu_and_the_quick_actions() {
    let built_in = || {
        ["server_links", "custom_options", "quick_actions"].map(|key| (key, json!({ "type": "notice", "title": key })))
    };
    let extra = |title: &str| json!({ "type": "notice", "title": title });
    let ids: [(&[i32], &str, &str); 3] =
        [(&[], "", ""), (&[3], "one", "one"), (&[3, 4], "custom_options", "quick_actions")];
    for (ids, options, quick_actions) in ids {
        let mut player = Player::new().await;
        let dialogs = built_in().into_iter().chain([("one", extra("one")), ("two", extra("two"))]).collect();
        player.load_registry(dialogs, &[("pause_screen_additions", ids), ("quick_actions", ids)]);

        player.session.open_quick_actions();
        assert_eq!(player.form()["title"].as_str().unwrap_or_default(), quick_actions);
        player.session.dialog_manager().close(&player.session);
        player.session.open_pause_screen_additions();
        assert_eq!(player.form()["title"].as_str().unwrap_or_default(), options);
        player.session.dialog_manager().close(&player.session);

        // Links of the server are only there if it adds nothing else
        player.load_links();
        player.session.open_pause_screen_additions();
        assert_eq!(player.form()["title"], if options.is_empty() { "server_links" } else { options });
    }
}

#[tokio::test]
async fn a_server_cannot_make_up_a_line_of_the_log() {
    let session = GeyserSession::for_test().await;
    let kind = format!("a\n[INFO] b{}", "c".repeat(5000));
    let dialog = DialogHolder::Custom(nbt(&json!({ "type": kind })));
    let log = logged(|| session.dialog_manager().open_holder(&session, &dialog));
    assert!(log.contains("a\\n[INFO] bcc") && log.lines().count() == 1 && log.len() < 1500, "{log}");
}
