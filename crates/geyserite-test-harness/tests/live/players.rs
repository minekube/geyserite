use anyhow::{ensure, Result};
use bedrock_protocol_rs::packet::{Ability, AbilityCommandPermission, TextPacket};
use geyserite_test_harness::client::{Client, ClientState, Moment, SeenEntity, ARMOR, INVENTORY};

use crate::live::{Live, GROUND};

/// What the server says about one player must only reach that player, however many there are.
pub async fn keep_what_is_theirs(live: &Live) -> Result<()> {
    let (steve, alex, kai) = tokio::try_join!(
        live.join_at("Steve", 100, 0),
        live.join_at("Alex", 104, 0),
        live.join_at("Kai", 108, 0),
    )?;

    live.command("op Alex").await?;
    live.command("gamemode creative Alex").await?;
    live.command("give Steve minecraft:dirt 5").await?;
    live.command("give Alex minecraft:diamond_sword").await?;
    live.command("item replace entity Kai armor.head with minecraft:golden_helmet").await?;
    live.command("damage Steve 4 minecraft:generic").await?;
    live.command("experience set Kai 7 levels").await?;

    steve.until("they have 5 dirt", |state| state.slot(INVENTORY, 0) == ("minecraft:dirt", 5)).await?;
    steve.until("they have 16 health", |state| state.attributes.get("minecraft:health") == Some(&16.0)).await?;
    alex.until("they have a sword", |state| state.slot(INVENTORY, 0) == ("minecraft:diamond_sword", 1)).await?;
    alex.until("they are an operator", is_operator).await?;
    alex.until("they are in creative mode", |state| state.game_type == 1 && may_fly(state)).await?;
    kai.until("they wear a helmet", |state| state.slot(ARMOR, 0) == ("minecraft:golden_helmet", 1)).await?;
    kai.until("they have 7 levels", |state| state.attributes.get("minecraft:player.level") == Some(&7.0)).await?;

    for (client, x) in [(&steve, 100), (&alex, 104), (&kai, 108)] {
        let name = client.name();
        let state = client.state();
        ensure!(state.abilities.is_some(), "{name} got no abilities of their own");
        ensure!((state.feet().x - x as f32 - 0.5).abs() < 0.1, "{name} was moved to {}", state.feet().x);
        let is_alex = name == "Alex";
        ensure!(is_operator(&state) == is_alex, "{name} has the wrong permission level");
        ensure!((state.game_type == 1) == is_alex, "{name} has the game mode {}", state.game_type);
        ensure!(may_fly(&state) == is_alex, "{name} has the abilities of somebody else");
        let health = if name == "Steve" { 16.0 } else { 20.0 };
        ensure!(state.attributes.get("minecraft:health") == Some(&health), "{name} has the health of somebody else");
        let first = match name {
            "Steve" => "minecraft:dirt",
            "Alex" => "minecraft:diamond_sword",
            _ => "minecraft:air",
        };
        ensure!(state.slot(INVENTORY, 0).0 == first, "{name} has {} in the first slot", state.slot(INVENTORY, 0).0);
    }

    // It has to be taken away again as well
    live.command("deop Alex").await?;
    live.command("gamemode survival Alex").await?;
    alex.until("they are nobody special again", |state| !is_operator(state) && !may_fly(state)).await?;

    let moment = kai.now();
    live.command("tellraw Kai \"only for Kai\"").await?;
    kai.packet::<TextPacket>(moment, "they are told something", |it| it.message.contains("only for Kai")).await?;
    for other in [&steve, &alex] {
        let heard = other.packets::<TextPacket>(Moment::START).iter().any(|it| it.message.contains("only for Kai"));
        ensure!(!heard, "{} reads what is only for Kai", other.name());
    }
    steve.leave().await;
    alex.leave().await;
    kai.leave().await;
    Ok(())
}

fn is_operator(state: &ClientState) -> bool {
    state.abilities.as_ref().is_some_and(|it| it.command_permission != AbilityCommandPermission::Any)
}

fn may_fly(state: &ClientState) -> bool {
    state.has_ability(Ability::MayFly)
}

pub async fn see_each_other(live: &Live) -> Result<()> {
    let steve = live.join_at("Steve", 200, 0).await?;
    let alex = live.join_at("Alex", 203, 0).await?;
    live.command("item replace entity Steve weapon.mainhand with minecraft:diamond_pickaxe").await?;
    live.command("item replace entity Steve armor.chest with minecraft:iron_chestplate").await?;
    live.command("item replace entity Alex weapon.mainhand with minecraft:torch 3").await?;

    sees(&alex, &steve, "a pickaxe", |state, steve| state.item_name(&steve.hand) == "minecraft:diamond_pickaxe").await?;
    sees(&alex, &steve, "a chestplate", |state, steve| {
        steve.armor.get(1).is_some_and(|item| state.item_name(item) == "minecraft:iron_chestplate")
    })
    .await?;
    sees(&steve, &alex, "a torch", |state, alex| state.item_name(&alex.hand) == "minecraft:torch").await?;
    has_skin_of(&alex, &steve).await?;
    has_skin_of(&steve, &alex).await?;

    steve.walk_to(200.5, 4.5).await?;
    sees(&alex, &steve, "the new position", |_, steve| stands_at(steve, 200.5, 4.5)).await?;
    alex.walk_to(206.5, 2.5).await?;
    sees(&steve, &alex, "the new position", |_, alex| stands_at(alex, 206.5, 2.5)).await?;
    live.server_says("data get entity Alex Pos", "206.5").await?;

    // Out of sight and back
    live.teleport(&alex, 600, GROUND, 0).await?;
    steve.until("Alex is out of sight", |state| state.player("Alex").is_none()).await?;
    live.teleport(&alex, 202, GROUND, 0).await?;
    sees(&steve, &alex, "them again", |_, alex| stands_at(alex, 202.5, 0.5)).await?;
    sees(&steve, &alex, "the torch again", |state, alex| state.item_name(&alex.hand) == "minecraft:torch").await?;
    steve.leave().await;
    alex.leave().await;
    Ok(())
}

/// Somebody new sees everybody who is there, and nobody sees who is gone.
pub async fn come_and_go(live: &Live) -> Result<()> {
    let steve = live.join_at("Steve", 300, 0).await?;
    live.command("item replace entity Steve weapon.offhand with minecraft:shield").await?;
    let alex = live.join_at("Alex", 302, 0).await?;
    let kai = live.join_at("Kai", 304, 0).await?;
    for (one, other) in [(&kai, &steve), (&kai, &alex), (&steve, &kai), (&alex, &kai), (&alex, &steve)] {
        sees(one, other, "them", |_, _| true).await?;
        has_skin_of(one, other).await?;
    }
    alex.leave().await;
    for client in [&steve, &kai] {
        client.until("Alex is gone", |state| state.player("Alex").is_none()).await?;
        let is_unlisted = |state: &ClientState| state.players.values().all(|player| player.name != "Alex");
        client.until("Alex is no longer in the player list", is_unlisted).await?;
        ensure!(client.state().player(if client.name() == "Kai" { "Steve" } else { "Kai" }).is_some());
    }
    let alex = live.join_at("Alex", 302, 0).await?;
    sees(&steve, &alex, "them again", |_, _| true).await?;
    sees(&alex, &kai, "them", |_, _| true).await?;
    steve.leave().await;
    alex.leave().await;
    kai.leave().await;
    Ok(())
}

async fn sees(
    client: &Client,
    other: &Client,
    what: &str,
    mut check: impl FnMut(&ClientState, &SeenEntity) -> bool,
) -> Result<()> {
    let name = other.name();
    let what = format!("they see {what} of {name}");
    client.until(&what, |state| state.player(name).is_some_and(|other| check(state, other))).await
}

async fn has_skin_of(client: &Client, other: &Client) -> Result<()> {
    let player = &other.player;
    client
        .until(&format!("they see the skin of {}", player.name), |state| {
            let uuid = state.player(&player.name).and_then(|seen| seen.player.as_ref()).map(|(uuid, _)| *uuid);
            uuid.and_then(|uuid| state.players.get(&uuid))
                .is_some_and(|listed| listed.name == player.name && listed.skin.skin_data == player.skin_pixels())
        })
        .await
}

fn stands_at(entity: &SeenEntity, x: f32, z: f32) -> bool {
    let at = &entity.position;
    (at.x - x).abs() < 0.05 && (at.z - z).abs() < 0.05 && (at.y - GROUND as f32).abs() < 0.05
}
