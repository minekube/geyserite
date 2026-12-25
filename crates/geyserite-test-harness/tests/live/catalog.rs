//! Every item there is, and what the creative menu does

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

use anyhow::{bail, ensure, Context, Result};
use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::ItemData;
use bedrock_protocol_rs::types::Vector3i;
use futures::future::try_join_all;
use geyserite_test_harness::client::{own, result, Client, ClientState, Moment, CURSOR, INVENTORY, RESULT};
use nbtx::Value;

use crate::live::{Live, GROUND};
use crate::mappings::{self, Item};
use crate::nbt::describe;

/// They share the work, because one alone would take minutes.
const PLAYERS: [&str; 8] = ["Alex", "Ari", "Efe", "Kai", "Makena", "Noor", "Steve", "Zuri"];
const HALF: usize = 18;

fn slot_name(slot: usize) -> String {
    if slot < 9 {
        format!("hotbar.{slot}")
    } else {
        format!("inventory.{}", slot - 9)
    }
}

/// Everybody has a list of items. They get each of them and move it to another slot, as a survival
/// player and as a creative one. The server has to have the same items all the time.
async fn give_and_move(live: &Live, x: i32, name: &str, items: &[Item]) -> Result<()> {
    let functions: Vec<_> = items
        .chunks(HALF)
        .enumerate()
        .map(|(round, items)| {
            let give =
                |(slot, item): (usize, &Item)| format!("item replace entity @s {} with {}\n", slot_name(slot), item.id);
            (format!("{name}_{round}"), items.iter().enumerate().map(give).collect())
        })
        .collect();
    live.paper.add_functions(&functions).await?;
    let shares: Vec<Vec<_>> = (0..PLAYERS.len())
        .map(|player| items.chunks(HALF).enumerate().skip(player).step_by(PLAYERS.len()).collect())
        .collect();
    try_join_all(PLAYERS.iter().zip(shares).enumerate().map(|(index, (player, share))| async move {
        let client = live.join_at(player, x + 2 * index as i32, 0).await?;
        for (round, items) in share {
            live.command(&format!("execute as {player} run function live:{name}_{round}")).await?;
            has_items(&client, items).await?;
            for mode in ["survival", "creative"] {
                let from = if mode == "survival" { 0 } else { HALF };
                live.command(&format!("gamemode {mode} {player}")).await?;
                let game_type = if mode == "survival" { 0 } else { 1 };
                client.until("they have the game mode", |state| state.game_type == game_type).await?;
                let before = live.inventory(&client).await?;
                ensure!(before.len() == items.len(), "the server has {before:?}");
                let since = client.now();
                for slot in from..from + items.len() {
                    let moved = client.move_stack(own(slot as u8), own(((slot + HALF) % (2 * HALF)) as u8)).await;
                    moved.with_context(|| format!("{} can not be moved in {mode}", items[slot - from].id))?;
                }
                let after = live.inventory(&client).await?;
                let mut wrong = Vec::new();
                for (slot, item) in &before {
                    let moved = after.get(&((slot + HALF) % (2 * HALF)));
                    if moved != Some(item) {
                        wrong.push(format!("{item} became {moved:?}"));
                    }
                }
                ensure!(wrong.is_empty(), "moved in {mode}: {}", wrong.join("\n"));
                stays(&client, since, mode, items)?;
            }
            live.command(&format!("gamemode survival {player}")).await?;
            live.command(&format!("clear {player}")).await?;
            client
                .until("they have nothing", |state| (0..2 * HALF).all(|slot| state.slot(INVENTORY, slot).1 == 0))
                .await?;
        }
        client.leave().await;
        Ok::<_, anyhow::Error>(())
    }))
    .await?;
    Ok(())
}

/// The server sends a slot again if it disagrees about what is in it.
fn stays(client: &Client, since: Moment, mode: &str, items: &[Item]) -> Result<()> {
    let again: Vec<_> =
        client.packets::<InventorySlotPacket>(since).into_iter().filter(|it| it.container_id == INVENTORY).collect();
    let names: Vec<_> = again.iter().map(|it| format!("{} ({})", it.slot, items[it.slot as usize % HALF].id)).collect();
    ensure!(names.is_empty(), "the server corrects slots after a move in {mode}: {}", names.join(", "));
    Ok(())
}

/// Waits until somebody has the items in their first slots.
async fn has_items(client: &Client, items: &[Item]) -> Result<()> {
    let wrong = |state: &ClientState| -> Vec<String> {
        let slots = items.iter().enumerate().map(|(slot, item)| (item, state.item(INVENTORY, slot)));
        slots
            .filter_map(|(item, seen)| {
                let (name, damage) = seen.map_or(("nothing", 0), |seen| (state.item_name(seen), seen.damage));
                let is_right = name == item.bedrock && damage == item.damage;
                (!is_right).then(|| {
                    format!("{} is {name} with {damage} instead of {} with {}", item.id, item.bedrock, item.damage)
                })
            })
            .collect()
    };
    let result = client.until("they have the items", |state| wrong(state).is_empty()).await;
    result.with_context(|| wrong(&client.state()).join("\n"))
}

pub async fn every_item(live: &Live) -> Result<()> {
    give_and_move(live, 3600, "item", &mappings::items()?).await
}

/// Items as commands name them, with what the client gets
const COMPONENTS: &[(&str, &str)] = &[
    (r#"stone[custom_name={"text":"Name","color":"gold"},lore=["one",{"text":"two","italic":false}]]"#, ""),
    (r#"diamond_sword[damage=100,enchantments={"minecraft:sharpness":5,"minecraft:looting":3},unbreakable={}]"#, ""),
    (r#"enchanted_book[stored_enchantments={"minecraft:mending":1}]"#, ""),
    (
        r#"stick[custom_data={plugin:{id:7L,list:[1b,2b],name:"x"}},item_model="minecraft:diamond",custom_model_data={floats:[1.5f],strings:["a"]}]"#,
        "",
    ),
    (r#"leather_chestplate[dyed_color=1193046]"#, ""),
    (r#"diamond_chestplate[trim={material:"minecraft:gold",pattern:"minecraft:coast"}]"#, ""),
    (r#"writable_book[writable_book_content={pages:["first","second"]}]"#, ""),
    (
        r#"written_book[written_book_content={title:"Title",author:"Somebody",generation:1,pages:["one",{"text":"two","color":"red"}]}]"#,
        "",
    ),
    (
        r#"firework_rocket[fireworks={flight_duration:3b,explosions:[{shape:"star",colors:[I;11743532],fade_colors:[I;14602026],has_trail:1b,has_twinkle:1b}]}]"#,
        "",
    ),
    (r#"firework_star[firework_explosion={shape:"creeper",colors:[I;11743532,4312372]}]"#, ""),
    (r#"bundle[bundle_contents=[{id:"minecraft:apple",count:3},{id:"minecraft:stick",count:2}]]"#, ""),
    (r#"filled_map[map_id=3,map_color=255]"#, ""),
    (r#"potion[potion_contents={potion:"minecraft:strong_healing"}]"#, ""),
    (
        r#"splash_potion[potion_contents={custom_color:255,custom_effects:[{id:"minecraft:speed",duration:200,amplifier:1b}]}]"#,
        "",
    ),
    (r#"tipped_arrow[potion_contents={potion:"minecraft:poison"}] 5"#, ""),
    (r#"suspicious_stew[suspicious_stew_effects=[{id:"minecraft:blindness",duration:100}]]"#, ""),
    (r#"white_banner[banner_patterns=[{pattern:"minecraft:creeper",color:"red"}]]"#, ""),
    (r#"shield[base_color="blue",banner_patterns=[{pattern:"minecraft:cross",color:"white"}]]"#, ""),
    (r#"shulker_box[container=[{slot:2,item:{id:"minecraft:apple",count:3}}]]"#, ""),
    (r#"chest[container_loot={loot_table:"minecraft:chests/simple_dungeon"}]"#, ""),
    (r#"player_head[profile={name:"Notch",id:[I;110787060,1156138790,-1514210135,238594805]}]"#, ""),
    (r#"decorated_pot[pot_decorations={front:{id:"minecraft:heart_pottery_sherd"}}]"#, ""),
    (r#"crossbow[charged_projectiles=[{id:"minecraft:arrow",count:1}]]"#, ""),
    (r#"goat_horn[instrument="minecraft:sing_goat_horn"]"#, ""),
    (r#"axolotl_bucket[axolotl/variant="gold",bucket_entity_data={Health:9.0f}]"#, ""),
    (r#"compass[lodestone_tracker={target:{pos:[I;1,2,3],dimension:"minecraft:overworld"},tracked:0b}]"#, ""),
    (
        r#"diamond_pickaxe[can_break={blocks:"minecraft:stone"},attribute_modifiers=[{type:"minecraft:luck",slot:"mainhand",id:"a:b",amount:2.0d,operation:"add_value"}]]"#,
        "",
    ),
    (r#"stone[can_place_on={blocks:"minecraft:dirt"}]"#, ""),
    (r#"iron_sword[tooltip_display={hide_tooltip:1b},rarity="epic",max_damage=500,repair_cost=3]"#, ""),
    (r#"golden_apple[food={nutrition:3,saturation:1.0f},consumable={consume_seconds:3.0f},max_stack_size=16] 9"#, ""),
    (
        r#"beehive[bees=[{entity_data:{id:"minecraft:bee"},ticks_in_hive:5,min_ticks_in_hive:100}],block_state={honey_level:"3"}]"#,
        "",
    ),
    (r#"cow_spawn_egg[entity_data={id:"minecraft:cow",Age:-100}]"#, ""),
];

/// Items with more than their type
pub async fn components(live: &Live) -> Result<()> {
    let items: Vec<_> = COMPONENTS.iter().map(|(item, _)| item).collect();
    let give =
        |(slot, item): (usize, &&&str)| format!("item replace entity @s {} with minecraft:{item}\n", slot_name(slot));
    let rounds = items.chunks(HALF).enumerate();
    let functions: Vec<_> = rounds
        .map(|(round, items)| (format!("components_{round}"), items.iter().enumerate().map(give).collect()))
        .collect();
    live.paper.add_functions(&functions).await?;
    let steve = live.join_at("Steve", 3650, 0).await?;
    let mut wrong = Vec::new();
    for (round, items) in COMPONENTS.chunks(HALF).enumerate() {
        live.command(&format!("execute as Steve run function live:components_{round}")).await?;
        let last = items.len() - 1;
        steve.until("they have the items", |state| (0..=last).all(|slot| state.slot(INVENTORY, slot).1 > 0)).await?;
        for (slot, (item, wanted)) in items.iter().enumerate() {
            let seen = describe_item(&steve.state(), slot)?;
            println!("{item}\n   {seen}");
            if seen != *wanted {
                wrong.push(format!("{item} is {seen} instead of {wanted}"));
            }
        }
        for mode in ["survival", "creative"] {
            let from = if mode == "survival" { 0 } else { HALF };
            live.command(&format!("gamemode {mode} Steve")).await?;
            let game_type = if mode == "survival" { 0 } else { 1 };
            steve.until("they have the game mode", |state| state.game_type == game_type).await?;
            let before = live.inventory(&steve).await?;
            let since = steve.now();
            for slot in from..from + items.len() {
                let to = (slot + HALF) % (2 * HALF);
                if let Err(error) = steve.move_stack(own(slot as u8), own(to as u8)).await {
                    wrong.push(format!("{} can not be moved in {mode}: {error:#}", items[slot - from].0));
                }
            }
            let after = live.inventory(&steve).await?;
            for (slot, item) in &before {
                let moved = after.get(&((slot + HALF) % (2 * HALF)));
                if moved != Some(item) {
                    wrong.push(format!("moved in {mode}, {item} became {moved:?}"));
                }
            }
            for again in steve.packets::<InventorySlotPacket>(since).iter().filter(|it| it.container_id == INVENTORY) {
                wrong.push(format!(
                    "the server corrects {} after a move in {mode}",
                    items[again.slot as usize % HALF].0
                ));
            }
        }
        live.command("gamemode survival Steve").await?;
        live.command("clear Steve").await?;
        steve.until("they have nothing", |state| (0..2 * HALF).all(|slot| state.slot(INVENTORY, slot).1 == 0)).await?;
    }
    ensure!(wrong.is_empty(), "{}", wrong.join("\n"));
    steve.leave().await;
    Ok(())
}

pub fn describe_item(state: &ClientState, slot: usize) -> Result<String> {
    let item = state.item(INVENTORY, slot).context("the slot is gone")?;
    describe_data(state, item)
}

/// An item with all the client knows about it, but not what it is called on the network
fn describe_data(state: &ClientState, item: &ItemData) -> Result<String> {
    let mut text = state.item_name(item).to_owned();
    if item.damage != 0 {
        write!(text, " damage {}", item.damage)?;
    }
    if item.count > 1 {
        write!(text, " x{}", item.count)?;
    }
    if !item.can_break.is_empty() || !item.can_place.is_empty() {
        write!(text, " breaks {:?} on {:?}", item.can_break, item.can_place)?;
    }
    if !item.nbt_data.is_empty() {
        let tag: HashMap<String, Value> = nbtx::from_le_bytes(&mut std::io::Cursor::new(&item.nbt_data))?;
        write!(text, " {}", describe(&tag))?;
    }
    Ok(text)
}

/// One player takes everything out of the creative menu, another one gets a copy from the server.
/// It has to look the same as in the menu.
pub async fn creative_menu(live: &Live) -> Result<()> {
    const X: i32 = 3700;
    let mut java = BTreeMap::<(String, i32), Vec<String>>::new();
    for item in mappings::items()? {
        java.entry((item.bedrock, item.damage)).or_default().push(item.id);
    }
    let pairs: Vec<_> = PLAYERS.chunks(2).map(|pair| (pair[0], pair[1])).collect();
    let copies: Vec<_> = pairs
        .iter()
        .map(|(from, to)| {
            let copy = |slot| format!("item replace entity {to} {0} from entity {from} {0}\n", slot_name(slot));
            (format!("copy_{}", from.to_lowercase()), (0..2 * HALF).map(copy).collect())
        })
        .collect();
    live.paper.add_functions(&copies).await?;
    let count = pairs.len();
    let java = &java;
    let wrong = try_join_all(pairs.iter().enumerate().map(|(index, (name, other))| async move {
        let steve = live.join_at(name, X + 4 * index as i32, 0).await?;
        let alex = live.join_at(other, X + 4 * index as i32 + 2, 0).await?;
        live.command(&format!("gamemode creative {name}")).await?;
        steve.until("they are in creative mode", |state| state.game_type == 1).await?;
        let menu =
            steve.packets::<CreativeContentPacket>(Moment::START).pop().context("there is no creative menu")?.contents;
        ensure!(menu.len() > 1500, "only {} items are in the creative menu", menu.len());
        let mut wrong = Vec::new();
        for items in menu.chunks(2 * HALF).skip(index).step_by(count) {
            for (slot, item) in items.iter().enumerate() {
                take_from_menu(&steve, item, slot as u8).await?;
            }
            let on_server = live.inventory(&steve).await?;
            live.command(&format!("function live:copy_{}", name.to_lowercase())).await?;
            let is_there = |state: &ClientState| {
                (0..items.len()).all(|slot| state.slot(INVENTORY, slot).1 > 0 || !on_server.contains_key(&slot))
            };
            alex.until("they have a copy", is_there).await?;
            for (slot, item) in items.iter().enumerate() {
                let state = alex.state();
                let menu = describe_data(&state, &item.item)?;
                let known = java.get(&(state.item_name(&item.item).to_owned(), item.item.damage));
                let seen = describe_item(&state, slot)?;
                let Some(server) = on_server.get(&slot) else {
                    wrong.push(format!("the server does not have {menu}"));
                    continue;
                };
                let is_known = known.is_none_or(|ids| ids.iter().any(|id| server.contains(&format!("id: \"{id}\""))));
                if !is_known || seen != menu {
                    wrong.push(format!("{menu} is {server} on the server and {seen} for others"));
                }
                let (block, copied) =
                    (item.item.block_runtime_id, state.item(INVENTORY, slot).map(|it| it.block_runtime_id));
                if copied != Some(block) {
                    wrong.push(format!("{menu} shows the block {block}, but others see {copied:?}"));
                }
            }
            // Delete it all again
            for slot in 0..items.len() as u8 {
                if steve.state().has(own(slot)).1 > 0 {
                    steve.order(|it| it.destroy(1, own(slot))).await?;
                }
            }
            let left = live.inventory(&steve).await?;
            ensure!(left.is_empty(), "the server still has {left:?}, which was deleted");
        }
        steve.leave().await;
        alex.leave().await;
        Ok::<_, anyhow::Error>(wrong)
    }))
    .await?;
    let wrong = wrong.concat();
    ensure!(wrong.is_empty(), "{} are wrong\n{}", wrong.len(), wrong.join("\n"));
    Ok(())
}

/// Clicks on an item of the creative menu, and puts it into a slot.
async fn take_from_menu(client: &Client, item: &CreativeItemData, slot: u8) -> Result<()> {
    let name = client.state().item_name(&item.item).to_owned();
    let action =
        ItemStackRequestAction::CraftCreative { creative_item_network_id: item.net_id, number_of_requested_crafts: 1 };
    let build = |it: &mut geyserite_test_harness::client::Order| {
        it.craft(action, result(&name, 1), 1, &[]);
        it.move_items(1, RESULT, own(slot));
    };
    if name.ends_with("bundle") {
        // Geyser says no to refresh the inventory, because the bundle gets an id
        client.refused_order(build).await?;
        return client.until("they get the bundle", |state| state.slot(INVENTORY, slot.into()).0 == name).await;
    }
    client.order(build).await.with_context(|| format!("{name} can not be taken from the menu"))
}

/// Dropping and deleting, from the menu, the inventory and the cursor
pub async fn creative_actions(live: &Live) -> Result<()> {
    const X: i32 = 3750;
    let steve = live.join_at("Steve", X, 0).await?;
    live.command("gamemode creative Steve").await?;
    steve.until("they are in creative mode", |state| state.game_type == 1).await?;
    let menu =
        steve.packets::<CreativeContentPacket>(Moment::START).pop().context("there is no creative menu")?.contents;
    let find = |name: &str| {
        let state = steve.state();
        let item = menu.iter().find(|it| state.item_name(&it.item) == name).cloned();
        item.with_context(|| format!("{name} is not in the menu"))
    };
    let on_ground = |id: &str, count: i32| {
        format!("execute if entity @e[type=item,x={X},y={GROUND},z=0,distance=..8,nbt={{Item:{{id:\"minecraft:{id}\",count:{count}}}}}]")
    };
    let take = |item: &CreativeItemData| ItemStackRequestAction::CraftCreative {
        creative_item_network_id: item.net_id,
        number_of_requested_crafts: 1,
    };

    // A whole stack into the hand, then a part of it onto the ground
    let apple = find("minecraft:apple")?;
    steve
        .order(|it| {
            it.craft(take(&apple), result("minecraft:apple", 64), 1, &[]);
            it.move_items(64, RESULT, own(0));
        })
        .await?;
    live.has(&steve, 0, "id:\"minecraft:apple\",count:64").await?;
    steve.order(|it| it.drop_items(10, own(0))).await?;
    live.has(&steve, 0, "id:\"minecraft:apple\",count:54").await?;
    live.server_says(&on_ground("apple", 10), "Test passed").await?;

    // Straight from the menu onto the ground
    let bread = find("minecraft:bread")?;
    steve
        .order(|it| {
            it.craft(take(&bread), result("minecraft:bread", 5), 1, &[]);
            it.drop_items(5, RESULT);
        })
        .await?;
    live.server_says(&on_ground("bread", 5), "Test passed").await?;

    // Over the cursor, which only the client knows in creative mode
    let bone = find("minecraft:bone")?;
    steve
        .order(|it| {
            it.craft(take(&bone), result("minecraft:bone", 3), 1, &[]);
            it.move_items(3, RESULT, CURSOR);
        })
        .await?;
    steve.order(|it| it.move_items(2, CURSOR, own(20))).await?;
    live.has(&steve, 20, "id:\"minecraft:bone\",count:2").await?;
    steve.order(|it| it.destroy(1, CURSOR)).await?;
    steve.order(|it| it.swap(own(0), own(20))).await?;
    live.has(&steve, 0, "id:\"minecraft:bone\",count:2").await?;
    live.has(&steve, 20, "id:\"minecraft:apple\",count:54").await?;
    steve.order(|it| it.destroy(2, own(0))).await?;
    live.has_nothing(&steve, 0).await?;
    steve.order(|it| it.destroy(50, own(20))).await?;
    live.has(&steve, 20, "id:\"minecraft:apple\",count:4").await?;
    live.command("kill @e[type=item]").await?;
    steve.leave().await;
    Ok(())
}

/// The middle mouse button, with and without the control key
pub async fn pick_block(live: &Live) -> Result<()> {
    const X: i32 = 3800;
    let steve = live.join_at("Steve", X, 0).await?;
    let blocks = [
        ("oak_door[half=upper]", "id:\"minecraft:oak_door\"", ""),
        ("redstone_wire", "id:\"minecraft:redstone\"", ""),
        (
            r#"chest{CustomName:"Mine",Items:[{Slot:3b,id:"minecraft:apple",count:2}]}"#,
            "id:\"minecraft:chest\"",
            r#"components:{"minecraft:container":[{slot:3,item:{id:"minecraft:apple",count:2}}],"minecraft:custom_name":"Mine"}"#,
        ),
        (
            r#"white_banner{patterns:[{pattern:"minecraft:creeper",color:"red"}]}"#,
            "id:\"minecraft:white_banner\"",
            r#"components:{"minecraft:banner_patterns":[{pattern:"minecraft:creeper",color:"red"}]}"#,
        ),
        (
            r#"oak_sign{front_text:{messages:["Hello","","",""]}}"#,
            "id:\"minecraft:oak_sign\"",
            r#"components:{"minecraft:block_entity_data":{front_text:{messages:["Hello","","",""]}}}"#,
        ),
        (
            r#"player_head{profile:{name:"Notch",id:[I;110787060,1156138790,-1514210135,238594805]}}"#,
            "id:\"minecraft:player_head\"",
            r#"components:{"minecraft:profile":{name:"Notch"}}"#,
        ),
    ];
    live.command("tick freeze").await?;
    for (index, (block, ..)) in (0..).zip(&blocks) {
        live.command(&format!("setblock {} {GROUND} 3 minecraft:{block} strict", X + index)).await?;
    }
    let last = X + blocks.len() as i32 - 1;
    steve
        .until("the blocks are there", |state| state.block(last, GROUND, 3).is_some_and(|it| it != "minecraft:air"))
        .await?;
    live.command("gamemode creative Steve").await?;
    steve.until("they are in creative mode", |state| state.game_type == 1).await?;
    let pick = |x: i32, add_user_data: bool| {
        let hotbar_slot = steve.state().hotbar_slot;
        BlockPickRequestPacket { block_position: Vector3i::new(x, GROUND, 3), add_user_data, hotbar_slot }
    };
    for (index, (block, id, data)) in (0..).zip(&blocks) {
        for with_data in [false, true] {
            live.command("clear Steve").await?;
            steve.until("they have nothing", |state| state.slot(INVENTORY, state.hotbar_slot.into()).1 == 0).await?;
            steve.send(&pick(X + index, with_data)).await?;
            let slot = steve.state().hotbar_slot;
            let has_data = with_data && !data.is_empty();
            let item = if has_data { format!("{id},{data}") } else { (*id).to_owned() };
            live.has(&steve, slot, &item).await.with_context(|| format!("{block} was picked"))?;
            if !has_data {
                // A head always has its owner
                if !block.starts_with("player_head") {
                    let components = format!("entity Steve Inventory[{{Slot:{slot}b}}].components");
                    live.has_no_data(&components).await.with_context(|| format!("{block} was picked without data"))?;
                }
            }
            steve.until("they see it in their hand", |state| state.slot(INVENTORY, slot.into()).1 == 1).await?;
        }
    }

    // A survival player only gets what they have
    live.command("clear Steve").await?;
    live.command("gamemode survival Steve").await?;
    steve.until("they are in survival mode", |state| state.game_type == 0).await?;
    live.give(&steve, 30, "minecraft:redstone 7").await?;
    steve.send(&pick(X, false)).await?;
    steve.send(&pick(X + 1, false)).await?;
    steve
        .until("they have the redstone in their hand", |state| {
            state.slot(INVENTORY, state.hotbar_slot.into()).0 == "minecraft:redstone"
        })
        .await?;
    let on_server = live.inventory(&steve).await?;
    ensure!(on_server.len() == 1, "they only had redstone, but now they have {on_server:?}");

    // Item frames are entities in Java
    live.command(&format!("setblock {X} {GROUND} -3 minecraft:stone")).await?;
    live.command(&format!(
        "summon minecraft:item_frame {X} {GROUND} -2 {{Facing:3b,Item:{{id:\"minecraft:clock\",count:1}}}}"
    ))
    .await?;
    steve.until("they see the item frame", |state| state.block(X, GROUND, -2) == Some("minecraft:frame")).await?;
    live.command("clear Steve").await?;
    live.command("gamemode creative Steve").await?;
    steve.until("they are in creative mode", |state| state.game_type == 1).await?;
    let hotbar_slot = steve.state().hotbar_slot;
    steve
        .send(&BlockPickRequestPacket {
            block_position: Vector3i::new(X, GROUND, -2),
            add_user_data: false,
            hotbar_slot,
        })
        .await?;
    live.has(&steve, steve.state().hotbar_slot, "id:\"minecraft:clock\"").await?;
    live.command("kill @e[type=item_frame]").await?;
    steve.leave().await;
    Ok(())
}

impl Live {
    /// Everything somebody has on the server, by the slot
    pub async fn inventory(&self, client: &Client) -> Result<BTreeMap<usize, String>> {
        let answer = self.paper.run(&format!("data get entity {} Inventory", client.name())).await?;
        let Some((_, list)) = answer.split_once("has the following entity data: ") else {
            bail!("the server does not say what {} has: {answer}", client.name());
        };
        let mut slots = BTreeMap::new();
        for item in compounds(list) {
            let (_, rest) = item.split_once("Slot: ").with_context(|| format!("{item} is in no slot"))?;
            let (slot, _) = rest.split_once('b').context("the slot is no byte")?;
            slots.insert(slot.parse()?, item.replacen(&format!("Slot: {slot}b"), "", 1));
        }
        Ok(slots)
    }
}

/// The compounds in a list, as the server writes it
fn compounds(list: &str) -> Vec<&str> {
    let (mut depth, mut start, mut quote, mut is_escaped) = (0, 0, None, false);
    let mut found = Vec::new();
    for (index, character) in list.char_indices() {
        if let Some(end) = quote {
            match character {
                _ if is_escaped => is_escaped = false,
                '\\' => is_escaped = true,
                _ if character == end => quote = None,
                _ => {}
            }
            continue;
        }
        match character {
            '"' | '\'' => quote = Some(character),
            '{' => {
                if depth == 0 {
                    start = index;
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    found.push(&list[start..=index]);
                }
            }
            _ => {}
        }
    }
    found
}
