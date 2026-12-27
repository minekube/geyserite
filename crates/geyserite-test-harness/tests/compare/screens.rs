use std::time::Duration;

use anyhow::{Context, Result};
use bedrock_protocol_rs::packet::{ModalFormCancelReason, ModalFormRequestPacket, ModalFormResponsePacket};
use geyserite_test_harness::client::{Client, Moment};
use serde_json::{json, Value};
use tokio::time::sleep;

use crate::stage::{Stage, GROUND};

/// How a player answers a form: with the JSON a client sends, or by closing it
type Answer = Option<&'static str>;

/// Every kind of dialog, and what comes after each button
pub async fn dialogs(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    let run = |command: &str| json!({ "type": "run_command", "command": command });
    let button = |label: &str, action: Value| json!({ "label": label, "action": action });
    let close = |label: &str| json!({ "label": label });
    let text = |contents: &str| json!({ "type": "plain_message", "contents": contents });
    let notice =
        json!({ "type": "notice", "title": "Inner", "external_title": "Called differently", "body": text("Inside") });
    let inputs = json!([
        { "type": "text", "key": "text", "label": "Text", "initial": "a", "max_length": 5 },
        { "type": "text", "key": "lines", "label": "Lines", "label_visible": false, "multiline": { "max_lines": 3 }, "width": 50 },
        { "type": "boolean", "key": "yes", "label": "Yes?", "initial": true, "on_true": "on", "on_false": "off" },
        { "type": "number_range", "key": "number", "label": "Number", "start": 1, "end": 9, "step": 2, "initial": 3 },
        { "type": "number_range", "key": "half", "label": "Half", "label_format": "%s: %s!", "start": 0.5, "end": 2.5 },
        { "type": "single_option", "key": "option", "label": "Option", "options": ["x", { "id": "y", "display": "Why", "initial": true }] },
    ]);
    let dialogs: Vec<(&str, Value, Vec<Answer>)> = vec![
        ("a notice", json!({ "type": "notice", "title": "Hello" }), vec![Some("0")]),
        (
            "a notice that is closed",
            json!({ "type": "notice", "title": "Hello", "body": [text("One"), text("Two")] }),
            vec![None],
        ),
        (
            "a notice with an item",
            json!({
                "type": "notice", "title": { "text": "Hello", "color": "red" },
                "body": [{ "type": "item", "item": { "id": "stone", "count": 1 }, "description": "A stone" }, { "type": "plain_message", "contents": { "text": "Blue", "color": "blue" } }],
                "action": button("Run", run("/trigger answer set 2")),
            }),
            vec![Some("0")],
        ),
        (
            "one that stays",
            json!({
                "type": "notice", "title": "Stay", "after_action": "none", "pause": false, "action": button("Run", run("trigger answer set 3")),
            }),
            vec![Some("0"), None],
        ),
        (
            "one that can not be closed",
            json!({ "type": "notice", "title": "Must", "can_close_with_escape": false, "action": close("Fine") }),
            vec![None, Some("0")],
        ),
        (
            "a confirmation",
            json!({
                "type": "confirmation", "title": "Sure?", "yes": button("Yes", run("trigger answer set 4")), "no": button("No", run("trigger answer set 5")),
            }),
            vec![Some("0")],
        ),
        (
            "a confirmation that is declined",
            json!({
                "type": "confirmation", "title": "Sure?", "yes": close("Yes"), "no": button("No", run("trigger answer set 6")),
            }),
            vec![Some("1")],
        ),
        (
            "a confirmation that is closed",
            json!({
                "type": "confirmation", "title": "Sure?", "yes": close("Yes"), "no": button("No", run("trigger answer set 7")),
            }),
            vec![None],
        ),
        (
            "an unknown command",
            json!({ "type": "notice", "title": "Unknown", "action": button("Run", run("nothing at all")) }),
            vec![Some("0"), Some("false"), Some("0"), Some("true")],
        ),
        (
            "a command for operators",
            json!({ "type": "notice", "title": "Operators", "action": button("Run", run("stop it")) }),
            vec![Some("0"), None, None],
        ),
        (
            "a link",
            json!({ "type": "notice", "title": "Link", "action": button("Open", json!({ "type": "open_url", "url": "https://example.com/a" })) }),
            vec![Some("0"), Some("0")],
        ),
        (
            "things Bedrock can not do",
            json!({
                "type": "multi_action", "title": "Text", "columns": 3,
                "actions": [button("Copy", json!({ "type": "copy_to_clipboard", "value": "text" })), button("Suggest", json!({ "type": "suggest_command", "command": "help" }))],
            }),
            vec![Some("1")],
        ),
        (
            "one that waits",
            json!({
                "type": "multi_action", "title": "Wait", "after_action": "wait_for_response",
                "actions": [button("Send", json!({ "type": "custom", "id": "compare:a", "payload": { "a": 1 } }))], "exit_action": close("Leave"),
            }),
            vec![Some("0"), None],
        ),
        (
            "another dialog",
            json!({ "type": "notice", "title": "Outer", "action": button("Next", json!({ "type": "show_dialog", "dialog": notice })) }),
            vec![Some("0"), Some("0")],
        ),
        (
            "a list",
            json!({ "type": "dialog_list", "title": "List", "dialogs": [notice, { "type": "notice", "title": "Second" }], "exit_action": close("Back") }),
            vec![Some("0"), Some("0")],
        ),
        (
            "a list that is left",
            json!({ "type": "dialog_list", "title": "List", "dialogs": "minecraft:server_links", "exit_action": close("Back") }),
            vec![Some("1")],
        ),
        (
            "the links of the server",
            json!({ "type": "server_links", "title": "Links", "exit_action": close("Back") }),
            vec![Some("0")],
        ),
        (
            "inputs",
            json!({
                "type": "multi_action", "title": "Inputs", "body": text("Fill it"), "inputs": inputs,
                "actions": [
                    close("Nothing"),
                    button("Command", json!({ "type": "dynamic/run_command", "template": "trigger answer set $(number)" })),
                    button("Custom", json!({ "type": "dynamic/custom", "id": "compare:b", "additions": { "more": 1 } })),
                ],
            }),
            vec![Some(r#"[null,"abc","l",false,2,1,0,1]"#)],
        ),
        (
            "inputs with a text that is too long",
            json!({
                "type": "confirmation", "title": "Inputs", "inputs": inputs, "after_action": "none", "pause": false,
                "yes": button("Say", json!({ "type": "dynamic/run_command", "template": "me says $(text) $(lines) $(yes) $(half) $(option) $(none)" })), "no": close("No"),
            }),
            vec![Some(r#"["much too long","l",false,2,1,0,0]"#), None, Some("true")],
        ),
        ("inputs that are closed", json!({ "type": "notice", "title": "Inputs", "inputs": inputs }), vec![None]),
    ];
    // Of an earlier run
    stage.paper.run("scoreboard objectives remove answer").await?;
    stage.step(&steve, "an objective", &["scoreboard objectives add answer trigger"]).await?;
    for (name, dialog, answers) in dialogs {
        let shown = stage.command(&format!("dialog show Steve {dialog}")).await?;
        anyhow::ensure!(!shown.contains("<--[HERE]"), "{name}: {shown}");
        stage.command("scoreboard players enable Steve answer").await?;
        stage.end_step(&steve, name).await?;
        for (count, given) in (1..).zip(answers) {
            answer(&steve, given).await?;
            stage.settle(&steve).await?;
            stage.command("scoreboard players get Steve answer").await?;
            stage.end_step(&steve, &format!("{name}, answer {count}")).await?;
        }
        stage.step(&steve, &format!("no more: {name}"), &["dialog clear Steve"]).await?;
    }
    let waits = json!({
        "type": "notice", "title": "Wait", "after_action": "wait_for_response", "action": button("Send", run("trigger answer set 8")),
    });
    stage.step(&steve, "a long wait", &[format!("dialog show Steve {waits}")]).await?;
    answer(&steve, Some("0")).await?;
    // After five seconds there is a button to go back
    sleep(Duration::from_millis(5300)).await;
    stage.end_step(&steve, "nobody answers").await?;
    answer(&steve, None).await?;
    stage.end_step(&steve, "can go back").await?;
    answer(&steve, Some("0")).await?;
    stage.end_step(&steve, "goes back").await?;
    let screens =
        ["dialog show Steve minecraft:server_links", "dialog show Steve minecraft:quick_actions", "dialog clear Steve"];
    stage.step(&steve, "one after the other", &screens).await?;
    stage.step(&steve, "no objective", &["scoreboard objectives remove answer"]).await?;
    stage.leave(steve).await
}

/// Answers the form that came last.
async fn answer(client: &Client, data: Option<&str>) -> Result<()> {
    let forms = client.packets::<ModalFormRequestPacket>(Moment::START);
    let form_id = forms.last().context("there was no form")?.form_id;
    client
        .send(&ModalFormResponsePacket {
            form_id,
            form_data: data.map(str::to_owned),
            cancel_reason: data.is_none().then_some(ModalFormCancelReason::UserClosed),
        })
        .await
}

/// Titles, boss bars and scores in the forms that `people::screens` does not have
pub async fn on_top(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    let alex = stage.join_over(stage.elsewhere, "Alex").await?;
    stage.settle(&alex).await?;
    stage.command(&format!("tp Alex 3.5 {GROUND} 3.5 0 0")).await?;
    stage.settle(&alex).await?;
    stage.end_step(&steve, "Alex is there").await?;
    for (name, commands) in [
        ("a title alone", vec!["title Steve title \"Only\""]),
        ("a subtitle alone", vec!["title Steve subtitle \"Below\""]),
        ("a title with the old subtitle", vec!["title Steve title \"\""]),
        ("a title without time", vec!["title Steve times 0 0 0", "title Steve title \"Gone\""]),
        (
            "a title with times in seconds",
            vec![
                "title Steve times 1s 2s 1s",
                "title Steve title [\"\",{\"text\":\"§aGreen\"},{\"selector\":\"Steve\"}]",
            ],
        ),
        ("a title of many lines", vec!["title Steve title \"One\\nTwo\"", "title Steve actionbar \"One\\nTwo\""]),
        (
            "no title",
            vec!["title Steve clear", "title Steve reset", "title Steve title \"Again\"", "title Steve clear"],
        ),
        ("an empty actionbar", vec!["title Steve actionbar \"\""]),
        (
            "a sprite",
            vec!["title Steve actionbar {\"sprite\":\"block/stone\"}", "tellraw Steve {\"player\":\"Steve\"}"],
        ),
        (
            "a full boss bar",
            vec![
                "bossbar add compare:c \"C\"",
                "bossbar set compare:c players Steve",
                "bossbar set compare:c value 100",
            ],
        ),
        ("a boss bar of ten", vec!["bossbar set compare:c max 10", "bossbar set compare:c value 3"]),
        (
            "another name for a boss bar",
            vec!["bossbar set compare:c name {\"text\":\"§lBold\",\"color\":\"gold\",\"extra\":[\" and more\"]}"],
        ),
        (
            "each style of a boss bar",
            vec![
                "bossbar set compare:c style notched_6",
                "bossbar set compare:c style notched_10",
                "bossbar set compare:c style notched_12",
                "bossbar set compare:c style notched_20",
                "bossbar set compare:c style progress",
            ],
        ),
        ("a boss bar nobody sees", vec!["bossbar set compare:c visible false"]),
        ("a boss bar that is changed in secret", vec!["bossbar set compare:c value 9"]),
        ("a boss bar that is back", vec!["bossbar set compare:c visible true"]),
        ("a boss bar for nobody", vec!["bossbar set compare:c players"]),
        ("a boss bar for all", vec!["bossbar set compare:c players @a"]),
        ("no boss bar", vec!["bossbar remove compare:c"]),
        (
            "an objective without scores",
            vec!["scoreboard objectives add one dummy \"One\"", "scoreboard objectives setdisplay sidebar one"],
        ),
        (
            "equal, negative and big scores",
            vec![
                "scoreboard players set b one 0",
                "scoreboard players set a one 0",
                "scoreboard players set C one 0",
                "scoreboard players set low one -5",
                "scoreboard players set high one 2147483647",
                "scoreboard players set Steve one 4",
            ],
        ),
        ("a score that stays the same", vec!["scoreboard players set a one 0"]),
        ("a score that goes up", vec!["scoreboard players set a one 9"]),
        (
            "another objective",
            vec![
                "scoreboard objectives add two dummy {\"text\":\"Two\",\"bold\":true}",
                "scoreboard players set a two 1",
                "scoreboard objectives setdisplay sidebar two",
            ],
        ),
        ("the first objective", vec!["scoreboard objectives setdisplay sidebar one"]),
        (
            "number formats",
            vec![
                "scoreboard objectives modify one numberformat styled {\"color\":\"blue\",\"bold\":true}",
                "scoreboard players display numberformat a one blank",
                "scoreboard players display numberformat b one styled {\"color\":\"red\"}",
                "scoreboard players display numberformat C one fixed {\"text\":\"fixed\",\"color\":\"green\"}",
            ],
        ),
        (
            "no number formats",
            vec![
                "scoreboard objectives modify one numberformat",
                "scoreboard players display numberformat a one",
                "scoreboard players display name b one",
            ],
        ),
        (
            "a team in the sidebar",
            vec![
                "team add greens {\"text\":\"Greens\"}",
                "team modify greens color green",
                "team modify greens prefix {\"text\":\"<\",\"color\":\"red\"}",
                "team modify greens suffix \">\"",
                "team join greens a b Steve",
            ],
        ),
        (
            "the sidebar of the team",
            vec!["scoreboard objectives setdisplay sidebar.team.green two", "scoreboard players set Steve two 3"],
        ),
        ("another team", vec!["team add grays", "team modify grays color gray", "team join grays Steve"]),
        (
            "back in the team",
            vec!["team join greens Steve", "team modify greens color white", "team modify greens color green"],
        ),
        ("no sidebar of the team", vec!["scoreboard objectives setdisplay sidebar.team.green"]),
        ("the team leaves", vec!["team leave a", "team empty greens"]),
        ("no teams", vec!["team remove greens", "team remove grays"]),
        (
            "hearts in the list",
            vec![
                "scoreboard objectives add life health",
                "scoreboard objectives setdisplay list life",
                "scoreboard objectives setdisplay below_name life",
                "damage Alex 3 minecraft:generic",
            ],
        ),
        (
            "numbers in the list",
            vec!["scoreboard objectives modify life rendertype integer", "damage Alex 1 minecraft:generic"],
        ),
        (
            "a format below the name",
            vec!["scoreboard objectives modify life numberformat fixed {\"text\":\"alive\",\"color\":\"green\"}"],
        ),
        (
            "another name below the name",
            vec!["scoreboard objectives modify life displayname {\"text\":\"Life\",\"color\":\"red\"}"],
        ),
        (
            "nothing in the list",
            vec!["scoreboard objectives setdisplay list", "scoreboard objectives setdisplay below_name"],
        ),
        (
            "the list again",
            vec![
                "scoreboard objectives setdisplay list one",
                "scoreboard players set Alex one 7",
                "scoreboard players reset Alex one",
            ],
        ),
        (
            "no objectives",
            vec![
                "scoreboard objectives remove life",
                "scoreboard objectives remove two",
                "scoreboard objectives remove one",
            ],
        ),
    ] {
        stage.step(&steve, name, &commands).await?;
    }
    stage.leave(alex).await?;
    sleep(Duration::from_millis(500)).await;
    stage.end_step(&steve, "Alex left").await?;
    stage.leave(steve).await
}

/// The sky and the clock, also when they change on their own
pub async fn sky(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    for (name, commands) in [
        ("rain for a second", vec!["weather rain 1s"]),
        ("thunder after rain", vec!["weather thunder"]),
        ("rain after thunder", vec!["weather rain"]),
        ("clear after rain", vec!["weather clear"]),
        ("thunder at once", vec!["weather thunder"]),
        ("clear after thunder", vec!["weather clear"]),
        ("day", vec!["time set day"]),
        ("night", vec!["time set night"]),
        ("a moment", vec!["time set 5000"]),
        ("a day later", vec!["time add 1d"]),
        ("a moment later", vec!["time add 100"]),
        ("the time goes on", vec!["gamerule minecraft:advance_time true"]),
        ("the time stands", vec!["gamerule minecraft:advance_time false"]),
        (
            "the weather goes on",
            vec!["gamerule minecraft:advance_weather true", "gamerule minecraft:advance_weather false"],
        ),
        ("midnight", vec!["time set midnight"]),
    ] {
        for command in commands {
            stage.command(command).await?;
        }
        // Rain needs 100 ticks to become strong or weak
        sleep(Duration::from_millis(5200)).await;
        stage.end_step(&steve, name).await?;
    }
    stage.leave(steve).await
}

/// The menus of Geyser itself, down to the last page and back
pub async fn menus(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    // Something to count, for every page of the statistics
    let deeds = [
        "advancement grant Steve only minecraft:story/root",
        "advancement grant Steve only minecraft:story/mine_stone",
        "advancement grant Steve only minecraft:husbandry/root",
        "advancement grant Steve only minecraft:husbandry/balanced_diet apple",
        "item replace entity Steve hotbar.0 with minecraft:bread 2",
    ];
    stage.step(&steve, "does something", &deeds).await?;

    let since = steve.now();
    steve.run("/geyser statistics").await?;
    shown(&steve, since).await?;
    stage.end_step(&steve, "the statistics").await?;
    for page in ["0", "1", "2", "3", "4", "5", "6", "7", "8"] {
        press(&steve, Some(page)).await?;
        stage.end_step(&steve, &format!("the statistics, page {page}")).await?;
        press(&steve, Some("0")).await?;
        stage.end_step(&steve, &format!("the statistics after page {page}")).await?;
    }
    answer(&steve, None).await?;
    stage.end_step(&steve, "no statistics").await?;

    let since = steve.now();
    steve.run("/geyser advancements").await?;
    shown(&steve, since).await?;
    stage.end_step(&steve, "the advancements").await?;
    for (step, button) in [
        ("a tab", "Husbandry"),
        ("an advancement", "A Balanced Diet"),
        ("back to the tab", "Back"),
        ("back to all", "Back"),
    ] {
        press_the_one(&steve, button).await?;
        stage.end_step(&steve, step).await?;
    }
    stage.step(&steve, "loses everything meanwhile", &["advancement revoke Steve everything"]).await?;
    answer(&steve, None).await?;
    stage.end_step(&steve, "no advancements").await?;

    let since = steve.now();
    steve.run("/geyser settings").await?;
    shown(&steve, since).await?;
    stage.end_step(&steve, "the settings").await?;
    answer(&steve, Some("[null,false,1,false]")).await?;
    stage.end_step(&steve, "other settings").await?;
    let since = steve.now();
    steve.run("/geyser settings").await?;
    shown(&steve, since).await?;
    stage.end_step(&steve, "the settings again").await?;
    answer(&steve, None).await?;
    stage.end_step(&steve, "no settings").await?;

    let since = steve.now();
    steve.run("/geyser gamerules").await?;
    shown(&steve, since).await?;
    stage.end_step(&steve, "the game rules").await?;
    answer(&steve, None).await?;
    stage.end_step(&steve, "no game rules").await?;

    // One form is still open when the next one comes
    let notice = json!({ "type": "notice", "title": "Over it" });
    steve.run("/geyser settings").await?;
    stage.settle(&steve).await?;
    stage.step(&steve, "a dialog over the settings", &[format!("dialog show Steve {notice}")]).await?;
    answer(&steve, None).await?;
    stage.end_step(&steve, "no dialog over the settings").await?;
    stage.command(&format!("setblock 0 {GROUND} 2 minecraft:chest")).await?;
    stage.settle(&steve).await?;
    steve.click_block(0, GROUND, 2).await?;
    steve.until("the chest is open", |state| state.open_container.is_some()).await?;
    stage.step(&steve, "a dialog over a chest", &[format!("dialog show Steve {notice}")]).await?;
    answer(&steve, None).await?;
    stage.end_step(&steve, "no dialog over a chest").await?;
    stage.step(&steve, "no chest", &[format!("setblock 0 {GROUND} 2 minecraft:air")]).await?;
    stage.leave(steve).await
}

/// Waits for a form that comes after a moment.
async fn shown(client: &Client, since: Moment) -> Result<()> {
    client.packet::<ModalFormRequestPacket>(since, "a form is shown", |_| true).await?;
    Ok(())
}

/// Presses a button with a text. The advancements come in another order from the Java Geyser.
async fn press_the_one(client: &Client, text: &str) -> Result<()> {
    let forms = client.packets::<ModalFormRequestPacket>(Moment::START);
    let form: Value = serde_json::from_str(&forms.last().context("there was no form")?.form_data)?;
    let buttons = form["buttons"].as_array().context("the form has no buttons")?;
    let is_it = |button: &Value| button["text"].as_str().is_some_and(|it| it.contains(text));
    let index = buttons.iter().position(is_it).with_context(|| format!("no button {text} in {form}"))?;
    press(client, Some(&index.to_string())).await
}

/// Presses a button that leads to another form.
async fn press(client: &Client, data: Option<&str>) -> Result<()> {
    let since = client.now();
    answer(client, data).await?;
    shown(client, since).await
}
