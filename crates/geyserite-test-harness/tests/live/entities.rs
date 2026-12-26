use anyhow::{ensure, Context, Result};
use bedrock_protocol_rs::packet::{AddPaintingPacket, EntityLinkType, PlayerAuthInputData, SetEntityLinkPacket, UpdateTradePacket};
use geyserite_test_harness::client::{Client, ClientState, EntityClick, SeenEntity};
use geyserite_test_harness::process::is_original;

use crate::live::{Live, GROUND};

/// A mob appears, moves, is renamed, is hit and dies.
pub async fn mob(live: &Live) -> Result<()> {
    let steve = arrive(live, 3000).await?;
    live.command(&summon("pig", 3003, "NoAI:1b,CustomName:\"Oinky\",CustomNameVisible:1b")).await?;
    let pig = "minecraft:pig";
    sees(&steve, pig, "at its place", |_, it| stands_at(it, 3003.5, 0.5)).await?;
    sees(&steve, pig, "with its name", |_, it| it.name_tag() == "Oinky").await?;
    live.command("tp @e[type=pig,tag=live] 3002.5 -60 1.5").await?;
    sees(&steve, pig, "after a small step", |_, it| stands_at(it, 3002.5, 1.5)).await?;
    live.command("tp @e[type=pig,tag=live] 3010.5 -60 6.5").await?;
    sees(&steve, pig, "after a big step", |_, it| stands_at(it, 3010.5, 6.5)).await?;
    live.command("data merge entity @e[type=pig,tag=live,limit=1] {CustomName:\"Porky\"}").await?;
    sees(&steve, pig, "with its new name", |_, it| it.name_tag() == "Porky").await?;

    live.command("tp @e[type=pig,tag=live] 3002.5 -60 0.5").await?;
    sees(&steve, pig, "next to them", |_, it| stands_at(it, 3002.5, 0.5)).await?;
    steve.click_entity(id_of(&steve, pig)?, EntityClick::Attack).await?;
    live.server_says("execute if entity @e[type=pig,tag=live,nbt={Health:10.0f}]", "Test failed").await?;
    live.command("kill @e[type=pig,tag=live]").await?;
    is_gone(&steve, pig).await?;
    steve.leave().await;
    Ok(())
}

pub async fn dropped_item(live: &Live) -> Result<()> {
    let steve = arrive(live, 3100).await?;
    let item = "Item:{id:\"minecraft:emerald\",count:3},PickupDelay:32767";
    live.command(&summon("item", 3102, item)).await?;
    sees(&steve, "minecraft:item", "as three emeralds", |state, it| {
        state.item_name(&it.hand) == "minecraft:emerald" && it.hand.count == 3
    })
    .await?;
    live.command("data merge entity @e[type=item,tag=live,limit=1] {PickupDelay:0}").await?;
    steve.walk_to(3102.5, 0.5).await?;
    is_gone(&steve, "minecraft:item").await?;
    steve
        .until("they have the emeralds", |state| state.slot(0, 0) == ("minecraft:emerald", 3))
        .await?;
    steve.leave().await;
    Ok(())
}

/// On Bedrock an item frame is a block with a block entity.
pub async fn item_frame(live: &Live) -> Result<()> {
    const X: i32 = 3200;
    let steve = arrive(live, X).await?;
    live.command(&format!("setblock {X} {GROUND} 4 minecraft:stone")).await?;
    // It hangs on the side of the stone that looks to the player
    live.command(&format!(
        "summon minecraft:item_frame {X} {GROUND} 3 {{Tags:[\"live\"],Facing:2b,Item:{{id:\"minecraft:clock\",count:1}}}}"
    ))
    .await?;
    let place = (X, GROUND, 3);
    steve
        .until("there is an item frame", |state| state.block(X, GROUND, 3) == Some("minecraft:frame"))
        .await?;
    let shows = |state: &ClientState, item: &str| {
        state.block_entities.get(&place).is_some_and(|it| format!("{it:?}").contains(item))
    };
    steve.until("a clock is in the item frame", |state| shows(state, "minecraft:clock")).await?;
    steve.click_block(X, GROUND, 3).await?;
    steve
        .until("the clock is turned", |state| {
            state.block_entities.get(&place).is_some_and(|it| it.get("ItemRotation") == Some(&nbtx::Value::Float(45.0)))
        })
        .await?;
    live.command("data merge entity @e[type=item_frame,tag=live,limit=1] {Item:{id:\"minecraft:map\",count:1}}").await?;
    steve.until("an empty map is in the item frame", |state| shows(state, "map")).await?;
    live.command("kill @e[type=item_frame,tag=live]").await?;
    steve.until("the item frame is gone", |state| state.block(X, GROUND, 3) == Some("minecraft:air")).await?;
    steve.leave().await;
    Ok(())
}

/// Paper doesn't send the variant of this one, as it is the default.
pub async fn first_painting(live: &Live) -> Result<()> {
    const X: i32 = 3250;
    if is_original() {
        println!("        the original does not show it");
        return Ok(());
    }
    let steve = arrive(live, X).await?;
    live.command(&format!("fill {X} {GROUND} 4 {X} {} 4 minecraft:stone", GROUND + 1)).await?;
    let since = steve.now();
    live.command(&format!("summon minecraft:painting {X} {GROUND} 3 {{Tags:[\"live\"],facing:2b,variant:\"minecraft:alban\"}}")).await?;
    let painting = steve.packet::<AddPaintingPacket>(since, "there is a painting", |_| true).await?;
    ensure!(painting.motive == "Alban", "they see {painting:?}");
    live.command("kill @e[type=painting,tag=live]").await?;
    is_gone(&steve, "minecraft:painting").await?;
    steve.leave().await;
    Ok(())
}

pub async fn armor_stand(live: &Live) -> Result<()> {
    let steve = arrive(live, 3300).await?;
    let armor = "ShowArms:1b,equipment:{head:{id:\"minecraft:diamond_helmet\",count:1},mainhand:{id:\"minecraft:stick\",count:1}}";
    live.command(&summon("armor_stand", 3302, armor)).await?;
    let stand = "minecraft:armor_stand";
    sees(&steve, stand, "with its helmet", |state, it| {
        it.armor.first().is_some_and(|item| state.item_name(item) == "minecraft:diamond_helmet")
    })
    .await?;
    sees(&steve, stand, "with its stick", |state, it| state.item_name(&it.hand) == "minecraft:stick").await?;
    live.command("tp @e[type=armor_stand,tag=live] 3303.5 -60 2.5").await?;
    sees(&steve, stand, "at its new place", |_, it| stands_at(it, 3303.5, 2.5)).await?;
    live.command("kill @e[type=armor_stand,tag=live]").await?;
    is_gone(&steve, stand).await?;
    steve.leave().await;
    Ok(())
}

/// Two players see who rides, and the rider steers.
pub async fn horse(live: &Live) -> Result<()> {
    let steve = arrive(live, 3400).await?;
    let alex = live.join_at("Alex", 3405, 0).await?;
    let saddle = "Tame:1b,NoAI:0b,equipment:{saddle:{id:\"minecraft:saddle\",count:1}}";
    live.command(&summon("horse", 3402, saddle)).await?;
    let horse = "minecraft:horse";
    sees(&steve, horse, "near them", |_, _| true).await?;
    sees(&alex, horse, "near them", |_, _| true).await?;

    let (alex_since, steve_since) = (alex.now(), steve.now());
    steve.click_entity(id_of(&steve, horse)?, EntityClick::Interact).await?;
    live.server_says("execute as Steve on vehicle run data get entity @s Tame", "1b").await?;
    let own_id = steve.state().unique_id;
    let id_for_alex = alex.state().player("Steve").context("Alex does not see Steve")?.unique_id;
    for (client, since, rider) in [(&steve, steve_since, own_id), (&alex, alex_since, id_for_alex)] {
        let mount = client.state().entities_of(horse).next().context("the horse is gone")?.unique_id;
        client
            .packet::<SetEntityLinkPacket>(since, "Steve sits on the horse", |it| {
                let link = &it.entity_link;
                link.from == mount && link.to == rider && link.link_type != EntityLinkType::Remove
            })
            .await?;
    }

    let since = steve.now();
    steve.input(|input| {
        input.input_data.insert(PlayerAuthInputData::StartSneaking);
        input.input_data.insert(PlayerAuthInputData::SneakDown);
        input.input_data.insert(PlayerAuthInputData::Sneaking);
    });
    steve
        .packet::<SetEntityLinkPacket>(since, "they are off the horse", |it| {
            it.entity_link.link_type == EntityLinkType::Remove
        })
        .await?;
    // Not earlier: the server only looks once per tick whether they sneak
    steve.input(|input| {
        input.input_data.insert(PlayerAuthInputData::StopSneaking);
    });
    live.server_says("execute as Steve on vehicle run data get entity @s Tame", "").await?;
    live.command("kill @e[type=horse,tag=live]").await?;
    is_gone(&steve, horse).await?;
    steve.leave().await;
    alex.leave().await;
    Ok(())
}

pub async fn villager(live: &Live) -> Result<()> {
    let steve = arrive(live, 3500).await?;
    let offers = "NoAI:1b,VillagerData:{profession:\"minecraft:farmer\",level:2,type:\"minecraft:plains\"},\
        Offers:{Recipes:[{buy:{id:\"minecraft:wheat\",count:20},sell:{id:\"minecraft:emerald\",count:1},maxUses:16}]}";
    live.command(&summon("villager", 3502, offers)).await?;
    let villager = "minecraft:villager_v2";
    sees(&steve, villager, "near them", |_, _| true).await?;
    let since = steve.now();
    steve.click_entity(id_of(&steve, villager)?, EntityClick::Interact).await?;
    let trade = steve.packet::<UpdateTradePacket>(since, "the villager trades with them", |_| true).await?;
    let own = steve.state().unique_id;
    ensure!(trade.player_unique_entity_id == own, "the trade is for the player {}", trade.player_unique_entity_id);
    let offers = format!("{:?}", geyserite_test_harness::client::read_nbt(&trade.offers)?);
    ensure!(offers.contains("minecraft:wheat") && offers.contains("minecraft:emerald"), "the trade is missing");
    live.command("kill @e[type=villager,tag=live]").await?;
    is_gone(&steve, villager).await?;
    steve.leave().await;
    Ok(())
}

/// Steve at a place without entities of an earlier run
async fn arrive(live: &Live, x: i32) -> Result<Client> {
    let steve = live.join_at("Steve", x, 0).await?;
    live.paper.run("kill @e[tag=live]").await?;
    Ok(steve)
}

fn summon(entity: &str, x: i32, data: &str) -> String {
    format!("summon minecraft:{entity} {x}.5 {GROUND} 0.5 {{Tags:[\"live\"],{data}}}")
}

async fn sees(
    client: &Client,
    entity: &str,
    what: &str,
    mut check: impl FnMut(&ClientState, &SeenEntity) -> bool,
) -> Result<()> {
    client
        .until(&format!("they see {entity} {what}"), |state| state.entities_of(entity).any(|it| check(state, it)))
        .await
}

async fn is_gone(client: &Client, entity: &str) -> Result<()> {
    client.until(&format!("{entity} is gone"), |state| state.entities_of(entity).next().is_none()).await
}

fn id_of(client: &Client, entity: &str) -> Result<u64> {
    let state = client.state();
    let found = state.entities.iter().find(|(_, it)| it.identifier == entity);
    Ok(*found.with_context(|| format!("{} does not see {entity}", client.name()))?.0)
}

fn stands_at(entity: &SeenEntity, x: f32, z: f32) -> bool {
    let at = &entity.position;
    (at.x - x).abs() < 0.1 && (at.z - z).abs() < 0.1 && (at.y - GROUND as f32).abs() < 0.1
}
