//! Forms that somebody else than a Java dialog shows: the commands of Geyser and plugins with Floodgate

use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};
use bedrock_protocol_rs::packet::{
    ClientboundCloseFormPacket, GameRuleValue, GameRulesChangedPacket, ModalFormCancelReason, ModalFormRequestPacket,
    ModalFormResponsePacket, ServerSettingsRequestPacket, ServerSettingsResponsePacket, SetTimePacket, TransferPacket,
};
use geyserite_test_harness::client::{Client, Moment, Options};
use geyserite_test_harness::Geyserite;
use serde_json::Value;
use tokio::time::{Duration, Instant};

use crate::live::{errors, Live, GROUND};
use crate::talk::reads;

/// What the client shows. Colors are left out.
pub struct Form {
    id: u32,
    content: Value,
}

impl std::fmt::Display for Form {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.content.fmt(f)
    }
}

impl Form {
    fn new(id: u32, data: &str) -> Result<Self> {
        let plain: Vec<&str> = data.split('§').collect();
        let plain = plain.iter().enumerate().map(|(index, part)| {
            let color = if index == 0 { 0 } else { part.chars().next().map_or(0, char::len_utf8) };
            &part[color..]
        });
        let plain: String = plain.collect();
        Ok(Self { id, content: serde_json::from_str(&plain).with_context(|| format!("no form: {data}"))? })
    }

    /// Waits for a form with a title.
    pub async fn shown(client: &Client, since: Moment, title: &str) -> Result<Self> {
        let is_it =
            |it: &ModalFormRequestPacket| Self::new(it.form_id, &it.form_data).is_ok_and(|it| it.title() == title);
        let packet =
            client.packet(since, &format!("the form \"{title}\" is shown"), is_it).await.with_context(|| {
                let forms = client.packets::<ModalFormRequestPacket>(since);
                format!("they see the forms {:?}", forms.iter().map(|it| &it.form_data).collect::<Vec<_>>())
            })?;
        Self::new(packet.form_id, &packet.form_data)
    }

    fn title(&self) -> &str {
        self.content["title"].as_str().unwrap_or_default()
    }

    /// The text of a simple form
    fn text(&self) -> &str {
        self.content["content"].as_str().unwrap_or_default()
    }

    pub fn contains(&self, text: &str) -> bool {
        self.content.to_string().contains(text)
    }

    fn buttons(&self) -> Vec<&str> {
        let buttons = self.content["buttons"].as_array().map(Vec::as_slice).unwrap_or_default();
        buttons.iter().map(|button| button["text"].as_str().unwrap_or_default().trim()).collect()
    }

    /// What the elements of a custom form are set to, which is also the answer of a player who changes nothing
    fn defaults(&self) -> Vec<Value> {
        self.elements().iter().map(|element| element["default"].clone()).collect()
    }

    /// The elements of a custom form
    fn elements(&self) -> &[Value] {
        self.content["content"].as_array().map(Vec::as_slice).unwrap_or_default()
    }

    pub async fn answer(&self, client: &Client, data: &str) -> Result<()> {
        let form_data = Some(data.to_owned());
        client.send(&ModalFormResponsePacket { form_id: self.id, form_data, cancel_reason: None }).await
    }

    pub async fn close(&self, client: &Client) -> Result<()> {
        let cancel_reason = Some(ModalFormCancelReason::UserClosed);
        client.send(&ModalFormResponsePacket { form_id: self.id, form_data: None, cancel_reason }).await
    }

    /// Presses a button and returns the form that follows.
    async fn press(&self, client: &Client, button: &str, title: &str) -> Result<Self> {
        let index = self.buttons().iter().position(|it| *it == button);
        let index =
            index.with_context(|| format!("\"{}\" has no button {button}, but {:?}", self.title(), self.buttons()))?;
        let since = client.now();
        self.answer(client, &index.to_string()).await?;
        Self::shown(client, since, title).await
    }
}

/// Every page of the statistics, there and back
pub async fn statistics(live: &Live) -> Result<()> {
    let steve = live.join_at("Steve", 4400, 0).await?;
    live.command(&format!("setblock 4400 {GROUND} 2 minecraft:dirt")).await?;
    steve.until("they see the dirt", |state| state.block(4400, GROUND, 2) == Some("minecraft:dirt")).await?;
    steve.break_block(4400, GROUND, 2, 18);
    steve.until("the dirt is gone", |state| state.block(4400, GROUND, 2) == Some("minecraft:air")).await?;

    let since = steve.now();
    steve.run("/geyser statistics").await?;
    let mut menu = Form::shown(&steve, since, "Statistics").await?;
    let categories: Vec<String> = menu.buttons().into_iter().map(str::to_owned).collect();
    ensure!(categories.len() == 9, "there are other categories: {categories:?}");
    for category in &categories {
        let page = menu.press(&steve, category, category).await?;
        let expected = match category.as_str() {
            "General" => "Time Played: ",
            "Items - Times Mined" => "Dirt: ",
            "Items - Times Broken" => "No statistics for this section",
            _ => "",
        };
        ensure!(page.text().contains(expected) && !page.text().is_empty(), "{category} is about: {}", page.text());
        menu = page.press(&steve, "Back", "Statistics").await?;
    }
    menu.close(&steve).await?;
    steve.leave().await;
    Ok(())
}

pub async fn advancements(live: &Live) -> Result<()> {
    let steve = live.join_at("Steve", 4500, 0).await?;
    live.command("advancement revoke Steve everything").await?;
    // The server tells the player once a second at most
    let deadline = Instant::now() + Duration::from_secs(10);
    let none = loop {
        let since = steve.now();
        steve.run("/geyser advancements").await?;
        let form = Form::shown(&steve, since, "Advancements").await?;
        if form.buttons().is_empty() {
            break form;
        }
        ensure!(Instant::now() < deadline, "there are advancements: {:?}", form.buttons());
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    ensure!(!none.text().is_empty(), "nothing says that there are none");
    none.close(&steve).await?;

    live.command("advancement grant Steve until minecraft:story/mine_stone").await?;
    let deadline = Instant::now() + Duration::from_secs(10);
    let categories = loop {
        let since = steve.now();
        steve.run("/geyser advancements").await?;
        let form = Form::shown(&steve, since, "Advancements").await?;
        if form.buttons() == ["Minecraft"] {
            break form;
        }
        ensure!(Instant::now() < deadline, "the granted advancements are not there, but {:?}", form.buttons());
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    let category = categories.press(&steve, "Minecraft", "Minecraft").await?;
    // One can also see what comes next, but not what is further away
    ensure!(category.buttons().contains(&"Getting an Upgrade"), "the next one lacks: {:?}", category.buttons());
    ensure!(!category.buttons().contains(&"Diamonds!"), "Steve sees too much: {:?}", category.buttons());
    let next = category.press(&steve, "Getting an Upgrade", "Getting an Upgrade").await?;
    ensure!(next.contains("Earned: No"), "they have the next one already: {}", next.text());
    let category = next.press(&steve, "Back", "Minecraft").await?;
    let earned = category.press(&steve, "Stone Age", "Stone Age").await?;
    ensure!(
        earned.contains("Mine Stone with your new Pickaxe") && earned.contains("Earned: Yes"),
        "it says: {}",
        earned.text()
    );
    let category = earned.press(&steve, "Back", "Minecraft").await?;
    let categories = category.press(&steve, "Back", "Advancements").await?;
    categories.close(&steve).await?;
    steve.leave().await;
    Ok(())
}

/// Over the command and in the settings of the client, which ask for a page of the server
pub async fn settings(live: &Live) -> Result<()> {
    let steve = live.join_at("Steve", 4600, 0).await?;
    let since = steve.now();
    steve.run("/geyser settings").await?;
    let form = Form::shown(&steve, since, "Settings").await?;
    ensure!(
        form.defaults() == [Value::Null, true.into(), 0.into(), true.into()],
        "the settings are {:?}",
        form.defaults()
    );
    let since = steve.now();
    form.answer(&steve, "[null,false,2,false]").await?;
    shows_coordinates(&steve, since, false).await?;

    let (since, asked) = (steve.now(), Instant::now());
    steve.send(&ServerSettingsRequestPacket).await?;
    let page =
        steve.packet::<ServerSettingsResponsePacket>(since, "they get the settings of the server", |_| true).await?;
    ensure!(
        asked.elapsed() >= Duration::from_secs(1),
        "the client ignores settings that come after {:?}",
        asked.elapsed()
    );
    let page = Form::new(page.form_id, &page.form_data)?;
    ensure!(
        page.defaults() == [Value::Null, false.into(), 2.into(), false.into()],
        "they became {:?}",
        page.defaults()
    );
    let since = steve.now();
    page.answer(&steve, "[null,true,0,true]").await?;
    shows_coordinates(&steve, since, true).await?;

    let since = steve.now();
    steve.run("/geyser tooltips").await?;
    reads(&steve, since, "Advanced tooltips: shown").await?;
    let since = steve.now();
    steve.run("/geyser tooltips").await?;
    reads(&steve, since, "Advanced tooltips: hidden").await?;
    // The server has none of these
    let since = steve.now();
    steve.run("/geyser quickactions").await?;
    reads(&steve, since, "The server did not provide any quick actions").await?;
    steve.leave().await;
    Ok(())
}

async fn shows_coordinates(client: &Client, since: Moment, shown: bool) -> Result<()> {
    let what = format!("the coordinates are {}", if shown { "shown" } else { "hidden" });
    client
        .packet::<GameRulesChangedPacket>(since, &what, |it| {
            it.game_rules.iter().any(|rule| {
                rule.name.eq_ignore_ascii_case("showcoordinates")
                    && matches!(rule.value, GameRuleValue::Bool(it) if it == shown)
            })
        })
        .await?;
    Ok(())
}

/// An operator changes a rule of the server, which the owner of the proxy has to allow.
pub async fn gamerules(live: &Live) -> Result<()> {
    let directory = second_directory()?;
    let allowed = "default-permissions:\n  - geyser.command.gamerules\n";
    std::fs::write(directory.join("permissions.yml"), allowed)?;
    on_second_proxy(live, &directory, "offline", async |options| {
        let steve = live.join_at_with("Steve", options, 4650, 0).await?;
        live.command("gamerule minecraft:keep_inventory false").await?;
        live.command("op Steve").await?;
        let since = steve.now();
        steve.run("/geyser gamerules").await?;
        let form = Form::shown(&steve, since, "Edit Game Rules").await?;
        let keep_inventory = form.elements().iter().position(|it| it["text"] == "Keep inventory after death");
        let keep_inventory = keep_inventory.with_context(|| format!("the rule lacks: {}", form.content))?;
        let mut values = form.defaults();
        ensure!(values[keep_inventory] == false, "the rule is already {}", values[keep_inventory]);
        values[keep_inventory] = true.into();
        form.answer(&steve, &Value::Array(values).to_string()).await?;
        live.server_says("gamerule minecraft:keep_inventory", "true").await?;
        // The rules that nobody changed are as before
        live.server_says("gamerule minecraft:random_tick_speed", " 0").await?;
        live.server_says("gamerule minecraft:advance_time", "false").await?;
        live.command("gamerule minecraft:keep_inventory false").await?;
        live.command("deop Steve").await?;
        steve.leave().await;
        Ok(())
    })
    .await
}

/// Plugins reach the players with Floodgate, for which the proxy needs the key of the server.
pub async fn floodgate(live: &Live) -> Result<()> {
    let directory = second_directory()?;
    live.paper.copy_floodgate_key(&directory.join("key.pem")).await?;
    on_second_proxy(live, &directory, "floodgate", async |options| answer_a_plugin(live, options).await).await
}

fn second_directory() -> Result<PathBuf> {
    let all = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let directory = all.join("second-proxy");
    std::fs::create_dir_all(&directory)?;
    // The original downloads the texts of the game when the first player comes, and shows their keys until it has them.
    // The other proxy has them already, and the skins, without which it would download everything again
    for name in ["locales", "cache"] {
        let (from, to) = (all.join("proxy").join(name), directory.join(name));
        if from.exists() && !to.exists() {
            let copied = std::process::Command::new("cp").arg("-R").args([&from, &to]).status()?;
            ensure!(copied.success(), "{} can not be copied", from.display());
        }
    }
    Ok(directory)
}

/// Plays on a proxy of its own, whose log has to stay free of errors, too.
async fn on_second_proxy(
    live: &Live,
    directory: &Path,
    auth_type: &str,
    play: impl AsyncFnOnce(&Options) -> Result<()>,
) -> Result<()> {
    let port = live.paper.port;
    let config = format!(
        "remote:
  address: 127.0.0.1
  port: {port}
  auth-type: {auth_type}
advanced:
  floodgate-key-file: key.pem
  bedrock:
    validate-bedrock-login: false
"
    );
    let mut proxy = Geyserite::start_with_config(&live.proxy.binary, directory, &config, &[]).await?;
    // Everything before is about the login that nobody checks
    let started = proxy.log_length();
    let played = play(&Options { server: proxy.address, ..live.options() }).await;
    proxy.save_log(&directory.with_extension("log"))?;
    let errors = errors(&proxy, started).join("\n");
    played.with_context(|| format!("the errors in its log: {errors:?}"))?;
    ensure!(errors.is_empty(), "the second proxy: {errors}");
    proxy.stop().await
}

async fn answer_a_plugin(live: &Live, options: &Options) -> Result<()> {
    // That's how the server calls everybody who comes with Floodgate
    let name = ".Steve";
    live.command(&format!("e2e forget {name}")).await?;
    let steve = live.join_with("Steve", options).await?;
    live.server_says("list", name).await?;
    let mut answers = Vec::new();
    for (kind, title, answer, expected) in [
        ("simple", "Where to?", "1", "1 Arena"),
        ("modal", "Leave?", "true", "0 Leave"),
        ("custom", "Your house", "[null,\"Größe\",false,7,2,1]", "Größe false 7.0 2 1"),
    ] {
        let since = steve.now();
        live.command(&format!("e2e form {name} {kind}")).await?;
        let form = Form::shown(&steve, since, title).await?;
        form.answer(&steve, answer).await?;
        answers.push(expected);
        live.server_says(&format!("e2e answers {name}"), &answers.join(", ")).await?;

        let since = steve.now();
        live.command(&format!("e2e form {name} {kind}")).await?;
        Form::shown(&steve, since, title).await?.close(&steve).await?;
        answers.push("closed");
        live.server_says(&format!("e2e answers {name}"), &answers.join(", ")).await?;
    }

    let since = steve.now();
    live.command(&format!("e2e form {name} simple")).await?;
    Form::shown(&steve, since, "Where to?").await?;
    let since = steve.now();
    live.command(&format!("e2e close-form {name}")).await?;
    steve.packet::<ClientboundCloseFormPacket>(since, "the server closes the form", |_| true).await?;
    answers.push("closed");
    live.server_says(&format!("e2e answers {name}"), &answers.join(", ")).await?;

    // A plugin may send packets of its own to the client, here the time
    let since = steve.now();
    live.command(&format!("e2e packet {name} 42")).await?;
    steve.packet::<SetTimePacket>(since, "they get the packet of the plugin", |it| it.time == 21).await?;

    let since = steve.now();
    live.command(&format!("e2e transfer {name} other.example 19133")).await?;
    let transfer = steve.packet::<TransferPacket>(since, "they are transferred", |_| true).await?;
    ensure!((&*transfer.address, transfer.port) == ("other.example", 19133), "they go to {transfer:?}");
    // The client leaves on its own
    steve.leave().await;
    Ok(())
}
