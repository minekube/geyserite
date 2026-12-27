//! A shield, and everything a player throws

use anyhow::{ensure, Result};
use bedrock_protocol_rs::packet::PlayerStartItemCooldownPacket;
use bedrock_protocol_rs::types::EntityFlag;
use geyserite_test_harness::client::{Client, ClientState, Keys};

use crate::live::{Live, GROUND};
use crate::movement::{arrive, heal, is_where_the_server_thinks, number, walk};

const SOUTH: f32 = 0.0;
const NORTH: f32 = 180.0;

/// Sneaking raises the shield, which stops hits from the front until somebody hits it with an axe.
pub async fn shield(live: &Live) -> Result<()> {
    const X: i32 = 7000;
    let steve = arrive(live, X).await?;
    live.command("item replace entity Steve weapon.mainhand with minecraft:shield").await?;
    live.command(&format!("summon minecraft:husk {X}.5 {GROUND} 3.5 {{Tags:[\"live\"],NoAI:1b,Silent:1b}}")).await?;
    steve.until("they hold the shield", |state| state.slot(0, 0).0 == "minecraft:shield").await?;

    ensure!(hit(live, &steve, SOUTH).await? > 0.0, "a shield that is not raised stops the hit");
    raise(&steve).await?;
    ensure!(hit(live, &steve, SOUTH).await? == 0.0, "the raised shield does not stop the hit");
    let damage = number(&live.command("data get entity Steve SelectedItem.components.\"minecraft:damage\"").await?)?;
    ensure!(damage > 0.0, "the shield has no damage");
    ensure!(hit(live, &steve, NORTH).await? > 0.0, "the shield stops a hit from behind");
    ensure!(is_blocking(&steve), "the hit from behind lowers the shield");

    let since = steve.now();
    live.command("item replace entity @e[type=husk,tag=live,limit=1] weapon.mainhand with minecraft:iron_axe").await?;
    ensure!(hit(live, &steve, SOUTH).await? == 0.0, "the shield does not stop the axe");
    let is_shield = |it: &PlayerStartItemCooldownPacket| it.item_category == "shield";
    let cooldown =
        steve.packet::<PlayerStartItemCooldownPacket>(since, "the axe disables the shield", is_shield).await?;
    ensure!(cooldown.cooldown_duration == 100, "the shield is disabled for {} ticks", cooldown.cooldown_duration);
    steve.until("the shield is lowered", |state| !state.metadata.has_flag(EntityFlag::Blocking)).await?;
    ensure!(hit(live, &steve, SOUTH).await? > 0.0, "the disabled shield stops a hit");
    lower(&steve).await?;
    steve.press(Keys::SNEAK, 10).await?;
    ensure!(!is_blocking(&steve), "they can raise a shield that is disabled");
    lower(&steve).await?;

    steve.press(Keys::NONE, 100).await?;
    raise(&steve).await?;
    ensure!(hit(live, &steve, SOUTH).await? == 0.0, "the shield does not work anymore afterwards");
    lower(&steve).await?;
    ensure!(hit(live, &steve, SOUTH).await? > 0.0, "the shield is still raised");
    steve.leave().await;
    Ok(())
}

async fn raise(client: &Client) -> Result<()> {
    client.press(Keys::SNEAK, 1).await?;
    client.until("they raise the shield", |state| state.metadata.has_flag(EntityFlag::Blocking)).await?;
    // It only works after 5 ticks
    client.press(Keys::SNEAK, 10).await
}

async fn lower(client: &Client) -> Result<()> {
    if let Some(body) = &mut client.state().body {
        body.keys = Keys::NONE;
    }
    client.press(Keys::NONE, 5).await?;
    client.until("they lower the shield", |state| !state.metadata.has_flag(EntityFlag::Blocking)).await
}

fn is_blocking(client: &Client) -> bool {
    client.state().metadata.has_flag(EntityFlag::Blocking)
}

/// How much health a hit of the husk costs, which is in the south
async fn hit(live: &Live, client: &Client, looks: f32) -> Result<f64> {
    heal(live, client).await?;
    client.look(looks, 0.0);
    // Nobody is hurt twice within half a second
    let keys = client.state().body.as_ref().map_or(Keys::NONE, |body| body.keys);
    client.press(keys, 15).await?;
    live.command("damage Steve 5 minecraft:mob_attack by @e[type=husk,tag=live,limit=1]").await?;
    client.press(keys, 5).await?;
    Ok(20.0 - number(&live.command("data get entity Steve Health").await?)?)
}

/// Snowballs and eggs fly, a pearl takes the player along, and potions break where they land.
pub async fn throwing(live: &Live) -> Result<()> {
    const X: i32 = 7100;
    let steve = arrive(live, X).await?;
    live.command(&format!("fill {} {GROUND} 11 {} {} 11 minecraft:stone", X - 2, X + 2, GROUND + 6)).await?;
    for item in ["minecraft:snowball", "minecraft:egg"] {
        take(live, &steve, item, 3).await?;
        steve.look(SOUTH, 0.0);
        for left in [2, 1] {
            steve.press(Keys::NONE, 5).await?;
            steve.use_item().await?;
            steve.until(&format!("they see the {item} fly"), |state| state.entities_of(item).next().is_some()).await?;
            has_left(live, &steve, item, left).await?;
            steve.until(&format!("the {item} breaks"), |state| state.entities_of(item).next().is_none()).await?;
        }
    }

    take(live, &steve, "minecraft:ender_pearl", 3).await?;
    let since = steve.now();
    steve.look(SOUTH, -5.0);
    steve.press(Keys::NONE, 3).await?;
    steve.use_item().await?;
    let is_pearl = |it: &PlayerStartItemCooldownPacket| it.item_category == "minecraft:ender_pearl";
    let cooldown =
        steve.packet::<PlayerStartItemCooldownPacket>(since, "they can not throw again right away", is_pearl).await?;
    ensure!(cooldown.cooldown_duration == 20, "they have to wait {} ticks", cooldown.cooldown_duration);
    steve.use_item().await?;
    steve.until("the pearl takes them to the wall", |state| state.feet().z > 9.0).await?;
    has_left(live, &steve, "minecraft:ender_pearl", 2).await?;
    is_where_the_server_thinks(live, &steve).await?;
    walk(&steve, NORTH, 20).await?;
    ensure!(steve.state().feet().z < 8.0, "they can not walk away from the wall");
    is_where_the_server_thinks(live, &steve).await?;
    steve.use_item().await?;
    steve.until("they see the pearl fly", |state| state.entities_of("minecraft:ender_pearl").next().is_some()).await?;
    has_left(live, &steve, "minecraft:ender_pearl", 1).await?;
    // Or it takes them away from where the next command puts them
    steve.until("the pearl lands", |state| state.entities_of("minecraft:ender_pearl").next().is_none()).await?;

    live.teleport(&steve, X, GROUND, 0).await?;
    let potion = "minecraft:splash_potion[minecraft:potion_contents={potion:\"minecraft:swiftness\"}]";
    live.command(&format!("item replace entity Steve weapon.mainhand with {potion}")).await?;
    steve.until("they hold the potion", |state| state.slot(0, 0).0 == "minecraft:splash_potion").await?;
    let speed = steve.state().attributes.get("minecraft:movement").copied();
    steve.look(SOUTH, 90.0);
    steve.press(Keys::NONE, 3).await?;
    steve.use_item().await?;
    live.server_says("data get entity Steve active_effects", "minecraft:speed").await?;
    steve
        .until("the potion makes them faster", |state| state.attributes.get("minecraft:movement").copied() > speed)
        .await?;

    // With the 7 points that a level needs at first, only the level is more
    let experience = |state: &ClientState| {
        ["minecraft:player.level", "minecraft:player.experience"].map(|name| state.attributes.get(name).copied())
    };
    let before = experience(&steve.state());
    take(live, &steve, "minecraft:experience_bottle", 2).await?;
    steve.look(SOUTH, 90.0);
    steve.press(Keys::NONE, 3).await?;
    steve.use_item().await?;
    has_left(live, &steve, "minecraft:experience_bottle", 1).await?;
    steve.until("they get experience", |state| experience(state) > before).await?;
    steve.leave().await;
    Ok(())
}

async fn take(live: &Live, client: &Client, item: &str, count: u16) -> Result<()> {
    live.command(&format!("item replace entity Steve weapon.mainhand with {item} {count}")).await?;
    has(client, item, count).await
}

async fn has(client: &Client, item: &str, count: u16) -> Result<()> {
    client.until(&format!("they have {count} {item}"), |state| state.slot(0, 0) == (item, count)).await
}

/// The same for the client and the server
async fn has_left(live: &Live, client: &Client, item: &str, count: u16) -> Result<()> {
    has(client, item, count).await?;
    live.server_says("data get entity Steve SelectedItem", &format!("count: {count}")).await
}
