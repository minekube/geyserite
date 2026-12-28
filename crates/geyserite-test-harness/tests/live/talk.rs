use anyhow::{ensure, Context, Result};
use bedrock_protocol_rs::packet::{
    AvailableCommandsPacket, ModalFormCancelReason, ModalFormRequestPacket, ModalFormResponsePacket, TextPacket,
    TextType,
};
use geyserite_test_harness::client::{Client, Moment};
use serde_json::{json, Value};

use crate::live::{Live, GROUND};

pub async fn chat(live: &Live) -> Result<()> {
    let steve = live.join_at("Steve", 4000, 0).await?;
    let alex = live.join_at("Alex", 4002, 0).await?;
    let (steve_since, alex_since) = (steve.now(), alex.now());
    steve
        .send(&TextPacket {
            text_type: TextType::Chat,
            source_name: "Steve".to_owned(),
            message: "Grüße an alle".to_owned(),
            xuid: steve.player.xuid.clone(),
            ..Default::default()
        })
        .await?;
    reads(&alex, alex_since, "Grüße an alle").await?;
    reads(&steve, steve_since, "Grüße an alle").await?;
    steve.leave().await;
    alex.leave().await;
    Ok(())
}

/// Everybody may run and complete what they are allowed to, and nothing else.
pub async fn commands(live: &Live) -> Result<()> {
    let steve = live.join_at("Steve", 4100, 0).await?;
    let alex = live.join_at("Alex", 4102, 0).await?;
    live.command(&format!("setblock 4101 {GROUND} 3 minecraft:air")).await?;
    let since = alex.now();
    live.command("op Alex").await?;
    alex.packet::<AvailableCommandsPacket>(since, "they are offered setblock", |it| offers(it, "setblock")).await?;
    let steves = steve.packets::<AvailableCommandsPacket>(Moment::START);
    ensure!(steves.iter().any(|it| offers(it, "me")), "Steve is not offered the command me");
    ensure!(!steves.iter().any(|it| offers(it, "setblock")), "Steve is offered setblock, but is no operator");

    let block = |id: &str| format!("/setblock 4101 {GROUND} 3 minecraft:{id}");
    let since = steve.now();
    steve.run(&block("stone")).await?;
    reads(&steve, since, "Unknown or incomplete command").await?;
    alex.run(&block("bricks")).await?;
    alex.until("their command placed bricks", |state| state.block(4101, GROUND, 3) == Some("minecraft:brick_block"))
        .await?;
    // Everybody may use the one, but the other needs a permission and then is a command for the server
    let since = steve.now();
    steve.run("/geyser ping").await?;
    reads(&steve, since, "Your current ping is").await?;
    let since = steve.now();
    steve.run("/geyser version").await?;
    reads(&steve, since, "Unknown or incomplete command").await?;
    live.command("deop Alex").await?;
    steve.leave().await;
    alex.leave().await;
    Ok(())
}

/// By its name or as another name of it. Commands that take the same are one, and which name comes first is up to the proxy
fn offers(packet: &AvailableCommandsPacket, command: &str) -> bool {
    packet.commands.iter().any(|it| {
        let aliases = it.aliases.iter().flat_map(|it| &it.values);
        it.name == command || aliases.into_iter().any(|(name, _)| name == command)
    })
}

/// Bedrock shows the dialogs of a Java server as forms.
pub async fn dialogs(live: &Live) -> Result<()> {
    let steve = live.join_at("Steve", 4200, 0).await?;
    live.paper.run("scoreboard objectives add answer trigger").await?;
    live.command("scoreboard players set Steve answer 0").await?;
    let command =
        |value: &str| json!({ "type": "minecraft:run_command", "command": format!("/trigger answer set {value}") });

    let sure = json!({
        "type": "minecraft:confirmation",
        "title": "Are you sure?",
        "yes": { "label": "Of course", "action": command("5") },
        "no": { "label": "No way", "action": command("6") },
    });
    let form = shown(live, &steve, &sure).await?;
    ensure!(form.form_data.contains("Of course") && form.form_data.contains("No way"), "the form has no buttons");
    let content: Value = serde_json::from_str(&form.form_data)?;
    let yes = if content["type"] == "modal" { "true" } else { "0" };
    answer(&steve, form.form_id, Some(yes)).await?;
    live.server_says("scoreboard players get Steve answer", "has 5").await?;

    let choice = json!({
        "type": "minecraft:multi_action",
        "title": "How many?",
        "inputs": [{ "type": "minecraft:text", "key": "count", "label": "Number", "initial": "1" }],
        "actions": [
            { "label": "Never mind" },
            { "label": "Send", "action": { "type": "minecraft:dynamic/run_command", "template": "/trigger answer set $(count)" } },
        ],
    });
    let form = shown(live, &steve, &choice).await?;
    let content: Value = serde_json::from_str(&form.form_data)?;
    let elements = content["content"].as_array().context("the form has no elements")?;
    let answers: Vec<Value> = elements
        .iter()
        .map(|element| match element["type"].as_str() {
            Some("input") => json!("42"),
            Some("dropdown") => json!(1),
            _ => Value::Null,
        })
        .collect();
    ensure!(answers.contains(&json!("42")) && answers.contains(&json!(1)), "the form lacks the text or the buttons");
    answer(&steve, form.form_id, Some(&Value::Array(answers).to_string())).await?;
    live.server_says("scoreboard players get Steve answer", "has 42").await?;

    // Closing one is an answer, too
    let form = shown(live, &steve, &sure).await?;
    answer(&steve, form.form_id, None).await?;
    live.server_says("scoreboard players get Steve answer", "has 6").await?;
    live.command("scoreboard objectives remove answer").await?;
    steve.leave().await;
    Ok(())
}

async fn shown(live: &Live, client: &Client, dialog: &Value) -> Result<ModalFormRequestPacket> {
    live.command(&format!("scoreboard players enable {} answer", client.name())).await?;
    let since = client.now();
    live.command(&format!("dialog show {} {dialog}", client.name())).await?;
    let title = dialog["title"].as_str().context("the dialog has no title")?;
    client
        .packet(since, &format!("the dialog \"{title}\" is shown"), |it: &ModalFormRequestPacket| {
            it.form_data.contains(title)
        })
        .await
}

async fn answer(client: &Client, form_id: u32, data: Option<&str>) -> Result<()> {
    client
        .send(&ModalFormResponsePacket {
            form_id,
            form_data: data.map(str::to_owned),
            cancel_reason: data.is_none().then_some(ModalFormCancelReason::UserClosed),
        })
        .await
}

/// Without an extension that knows the Bedrock address of the other server, Geyser has to end the session.
pub async fn transfer(live: &Live) -> Result<()> {
    let steve = live.join_at("Steve", 4300, 0).await?;
    let alex = live.join_at("Alex", 4302, 0).await?;
    live.command("transfer other.example 25565 Steve").await?;
    steve.until("they are told that they have to go", |state| state.ended.is_some()).await?;
    let reason = steve.state().ended.clone().unwrap_or_default();
    ensure!(reason.contains("Transferred to another server"), "Steve is not told about the transfer, but: {reason}");
    ensure!(!alex.has_ended(), "Alex had to go as well");
    let steve = live.join("Steve").await?;
    steve.leave().await;
    alex.leave().await;
    Ok(())
}

pub async fn reads(client: &Client, since: Moment, text: &str) -> Result<()> {
    client
        .packet::<TextPacket>(since, &format!("they read \"{text}\""), |it| {
            it.message.contains(text) || it.parameters.iter().any(|it| it.contains(text))
        })
        .await?;
    Ok(())
}
