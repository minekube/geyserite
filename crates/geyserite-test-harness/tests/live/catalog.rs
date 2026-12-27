//! Every item there is, and what the creative menu does

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::Vector3i;
use futures::future::try_join_all;
use geyserite_test_harness::client::{own, result, Client, ClientState, Moment, Slot, CURSOR, INVENTORY, RESULT};
use nbtx::Value;
use tokio::time::{sleep, Instant};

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
        client.open_inventory().await?;
        let mut wrong_items = Vec::new();
        for (round, items) in share {
            live.command(&format!("execute as {player} run function live:{name}_{round}")).await?;
            if let Err(error) = has_items(&client, items).await {
                wrong_items.push(format!("{error:#}"));
            }
            for mode in ["survival", "creative"] {
                let from = if mode == "survival" { 0 } else { HALF };
                live.command(&format!("gamemode {mode} {player}")).await?;
                let game_type = if mode == "survival" { 0 } else { 1 };
                client.until("they have the game mode", |state| state.game_type == game_type).await?;
                let before = live.inventory(&client).await?;
                ensure!(before.len() == items.len(), "the server has {before:?}");
                let since = client.now();
                for slot in from..from + items.len() {
                    let moved = move_at_once(&client, own(slot as u8), own(((slot + HALF) % (2 * HALF)) as u8)).await;
                    moved.with_context(|| format!("{} can not be moved in {mode}", items[slot - from].id))?;
                }
                let after = live.inventory_when(&client, |after| not_moved(&before, after).is_empty()).await?;
                let wrong = not_moved(&before, &after);
                ensure!(wrong.is_empty(), "moved in {mode}: {}", wrong.join("\n"));
                let names: Vec<_> =
                    corrected(live, &client, since).await?.iter().map(|slot| &*items[slot % HALF].id).collect();
                ensure!(names.is_empty(), "the server corrects these after a move in {mode}: {}", names.join(", "));
            }
            live.command(&format!("gamemode survival {player}")).await?;
            live.command(&format!("clear {player}")).await?;
            client
                .until("they have nothing", |state| (0..2 * HALF).all(|slot| state.slot(INVENTORY, slot).1 == 0))
                .await?;
        }
        client.leave().await;
        ensure!(wrong_items.is_empty(), "{}", wrong_items.join("\n"));
        Ok::<_, anyhow::Error>(())
    }))
    .await?;
    Ok(())
}

/// Moves a stack with the cursor.
async fn move_at_once(client: &Client, from: Slot, to: Slot) -> Result<()> {
    let count = u8::try_from(client.state().has(from).1)?;
    client.order_at_once(|it| it.move_items(count, from, CURSOR)).await?;
    client.order_at_once(|it| it.move_items(count, CURSOR, to)).await
}

/// The items that are not the same in the other half of the inventory
fn not_moved(before: &BTreeMap<usize, String>, after: &BTreeMap<usize, String>) -> Vec<String> {
    let moved = before.iter().map(|(slot, item)| (item, after.get(&((slot + HALF) % (2 * HALF)))));
    moved
        .filter(|(item, moved)| *moved != Some(*item))
        .map(|(item, moved)| format!("{item} became {moved:?}"))
        .collect()
}

/// The slots that the server sends again, because it disagrees about what is in them
async fn corrected(live: &Live, client: &Client, since: Moment) -> Result<Vec<usize>> {
    // It may do so a tick later. The answer to a question comes after all of it.
    sleep(Duration::from_millis(100)).await;
    live.inventory(client).await?;
    let again = client.packets::<InventorySlotPacket>(since).into_iter().filter(|it| it.container_id == INVENTORY);
    Ok(again.map(|it| it.slot as usize).collect())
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
    (
        r#"stone[custom_name={"text":"Name","color":"gold"},lore=["one",{"text":"two","italic":false}]]"#,
        r#"minecraft:stone {display:{Lore:["one","§r§5two"],Name:"§6Name"}}"#,
    ),
    (
        r#"diamond_sword[damage=100,enchantments={"minecraft:sharpness":5,"minecraft:looting":3},unbreakable={}]"#,
        r#"minecraft:diamond_sword {Damage:100,Unbreakable:1b,display:{Lore:["§r§9Unbreakable"]},ench:[{id:9s,lvl:5s},{id:14s,lvl:3s}]}"#,
    ),
    (
        r#"enchanted_book[stored_enchantments={"minecraft:mending":1}]"#,
        r#"minecraft:enchanted_book {ench:[{id:26s,lvl:1s}]}"#,
    ),
    (
        r#"stick[custom_data={plugin:{id:7L,list:[1b,2b],name:"x"}},item_model="minecraft:diamond",custom_model_data={floats:[1.5f],strings:["a"]}]"#,
        r#"minecraft:stick"#,
    ),
    (r#"leather_chestplate[dyed_color=1193046]"#, r#"minecraft:leather_chestplate {Damage:0,customColor:1193046}"#),
    (
        r#"diamond_chestplate[trim={material:"minecraft:gold",pattern:"minecraft:coast"}]"#,
        r#"minecraft:diamond_chestplate {Damage:0,Trim:{Material:"gold",Pattern:"coast"}}"#,
    ),
    (
        r#"writable_book[writable_book_content={pages:["first","second"]}]"#,
        r#"minecraft:writable_book {pages:[{photoname:"",text:"§rfirst"},{photoname:"",text:"§rsecond"}]}"#,
    ),
    (
        r#"written_book[written_book_content={title:"Title",author:"Somebody",generation:1,pages:["one",{"text":"two","color":"red"}]}]"#,
        r#"minecraft:written_book {author:"Somebody",display:{Name:"§r§fTitle"},generation:1,pages:[{photoname:"",text:"§rone"},{photoname:"",text:"§r§ctwo"}],title:"Title"}"#,
    ),
    (
        r#"firework_rocket[fireworks={flight_duration:3b,explosions:[{shape:"star",colors:[I;11743532],fade_colors:[I;14602026],has_trail:1b,has_twinkle:1b}]}]"#,
        r#"minecraft:firework_rocket {Fireworks:{Explosions:[{FireworkColor:[1]b,FireworkFade:[11]b,FireworkFlicker:1b,FireworkTrail:1b,FireworkType:2b}],Flight:3b},display:{Lore:["{\"rawtext\":[{\"translate\":\"§r\"},{\"translate\":\"item.fireworks.flight\"},{\"translate\":\" 3\"}]}","{\"rawtext\":[{\"translate\":\"§r  \"},{\"translate\":\"item.fireworksCharge.type.2\"}]}","{\"rawtext\":[{\"translate\":\"§r  \"},{\"translate\":\"item.fireworksCharge.red\"},{\"translate\":\" \"}]}","{\"rawtext\":[{\"translate\":\"§r  \"},{\"translate\":\"item.fireworksCharge.fadeTo\"},{\"translate\":\" \"},{\"translate\":\"item.fireworksCharge.yellow\"},{\"translate\":\" \"}]}","{\"rawtext\":[{\"translate\":\"§r  \"},{\"translate\":\"item.fireworksCharge.trail\"}]}","{\"rawtext\":[{\"translate\":\"§r  \"},{\"translate\":\"item.fireworksCharge.flicker\"}]}"]}}"#,
    ),
    (
        r#"firework_star[firework_explosion={shape:"creeper",colors:[I;11743532,4312372]}]"#,
        r#"minecraft:firework_star {FireworksItem:{FireworkColor:[1, 10]b,FireworkFade:[]b,FireworkFlicker:0b,FireworkTrail:0b,FireworkType:3b},customColor:8027952}"#,
    ),
    (
        r#"bundle[bundle_contents=[{id:"minecraft:apple",count:3},{id:"minecraft:stick",count:2}]]"#,
        r#"minecraft:bundle {bundle_id:0}"#,
    ),
    (r#"filled_map[map_id=3]"#, r#"minecraft:filled_map {map_display_players:1b,map_name_index:3,map_uuid:3L}"#),
    (r#"potion[potion_contents={potion:"minecraft:strong_healing"}]"#, r#"minecraft:potion damage 22"#),
    (
        r#"splash_potion[potion_contents={custom_color:255,custom_effects:[{id:"minecraft:speed",duration:200,amplifier:1b}]}]"#,
        r#"minecraft:splash_potion {display:{Name:"§r§fSplash Uncraftable Potion\n§r§9Speed II (00:10)"}}"#,
    ),
    (
        r#"tipped_arrow[potion_contents={potion:"minecraft:poison"}] 5"#,
        r#"minecraft:arrow damage 26 x5 {display:{Name:"§r§fTipped Arrow"}}"#,
    ),
    (
        r#"suspicious_stew[suspicious_stew_effects=[{id:"minecraft:blindness",duration:100}]]"#,
        r#"minecraft:suspicious_stew"#,
    ),
    (
        r#"white_banner[banner_patterns=[{pattern:"minecraft:creeper",color:"red"}]]"#,
        r#"minecraft:banner damage 15 {Patterns:[{Color:1,Pattern:"cre"}]}"#,
    ),
    (
        r#"shield[base_color="blue",banner_patterns=[{pattern:"minecraft:cross",color:"white"}]]"#,
        r#"minecraft:shield {Base:4,Damage:0,Patterns:[{Color:15,Pattern:"cr"}]}"#,
    ),
    (
        r#"shulker_box[container=[{slot:2,item:{id:"minecraft:apple",count:3}}]]"#,
        r#"minecraft:undyed_shulker_box {Items:[{Count:3b,Damage:0s,Name:"minecraft:apple",Slot:2b,WasPickedUp:0b}]}"#,
    ),
    (r#"chest[container_loot={loot_table:"minecraft:chests/simple_dungeon"}]"#, r#"minecraft:chest"#),
    (
        r#"player_head[profile={name:"Notch",id:[I;110787060,1156138790,-1514210135,238594805]}]"#,
        r#"minecraft:player_head {display:{Name:"§r§eNotch's Head"}}"#,
    ),
    (
        r#"decorated_pot[pot_decorations={front:{id:"minecraft:heart_pottery_sherd"}}]"#,
        r#"minecraft:decorated_pot {sherds:["minecraft:brick","minecraft:brick","minecraft:brick","minecraft:heart_pottery_sherd"]}"#,
    ),
    (
        r#"crossbow[charged_projectiles=[{id:"minecraft:arrow",count:1}]]"#,
        r#"minecraft:crossbow {Damage:0,chargedItem:{Count:1b,Damage:0s,Name:"minecraft:arrow"}}"#,
    ),
    (r#"goat_horn[instrument="minecraft:sing_goat_horn"]"#, r#"minecraft:goat_horn damage 1"#),
    (
        r#"axolotl_bucket[axolotl/variant="gold",bucket_entity_data={Health:9.0f}]"#,
        r#"minecraft:axolotl_bucket {AppendCustomName:1b,BodyID:"",ColorID:"",CustomName:"Axolotl"}"#,
    ),
    (
        r#"compass[lodestone_tracker={target:{pos:[I;1,2,3],dimension:"minecraft:overworld"},tracked:0b}]"#,
        r#"minecraft:lodestone_compass {trackingHandle:1}"#,
    ),
    (
        r#"diamond_pickaxe[can_break={blocks:"minecraft:stone"},attribute_modifiers=[{type:"minecraft:luck",slot:"mainhand",id:"a:b",amount:2.0d,operation:"add_value"}]]"#,
        r#"minecraft:diamond_pickaxe breaks ["stone"] on [] {Damage:0,display:{Lore:["§r§7\n§7When in Main Hand:","§r§9+2 Luck"]}}"#,
    ),
    (r#"stone[can_place_on={blocks:"minecraft:dirt"}]"#, r#"minecraft:stone breaks [] on ["dirt"]"#),
    (
        r#"iron_sword[tooltip_display={hide_tooltip:1b},rarity="epic",max_damage=500,repair_cost=3]"#,
        r#"minecraft:iron_sword {Damage:0,RepairCost:3,display:{Name:""}}"#,
    ),
    (
        r#"golden_apple[food={nutrition:3,saturation:1.0f},consumable={consume_seconds:3.0f},max_stack_size=16] 9"#,
        r#"minecraft:golden_apple x9"#,
    ),
    (
        r#"beehive[bees=[{entity_data:{id:"minecraft:bee"},ticks_in_hive:5,min_ticks_in_hive:100}],block_state={honey_level:"3"}]"#,
        r#"minecraft:beehive"#,
    ),
    (r#"cow_spawn_egg[entity_data={id:"minecraft:cow",Age:-100}]"#, r#"minecraft:cow_spawn_egg"#),
    (r#"oak_sign[sign_text_front={messages:["Hello","","",""],color:"red"},waxed={}]"#, r#"minecraft:oak_sign"#),
    (r#"ominous_bottle[ominous_bottle_amplifier=3]"#, r#"minecraft:ominous_bottle damage 3"#),
    (r#"painting[painting/variant="minecraft:kebab"]"#, r#"minecraft:painting"#),
    (
        r#"tropical_fish_bucket[tropical_fish/pattern="kob",tropical_fish/base_color="red"]"#,
        r#"minecraft:tropical_fish_bucket {AppendCustomName:1b,CustomName:"Tropical Fish",display:{Lore:["§r§7§oTomato Clownfish"]}}"#,
    ),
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
    steve.open_inventory().await?;
    let mut wrong = Vec::new();
    for (round, items) in COMPONENTS.chunks(HALF).enumerate() {
        let bundle_id = format!("bundle_id:{}", next_bundle_id(&steve)?);
        live.command(&format!("execute as Steve run function live:components_{round}")).await?;
        let last = items.len() - 1;
        steve.until("they have the items", |state| (0..=last).all(|slot| state.slot(INVENTORY, slot).1 > 0)).await?;
        for (slot, (item, wanted)) in items.iter().enumerate() {
            // The hash only keeps the client from stacking different items
            let seen = without_hash(&describe_item(&steve.state(), slot)?);
            let wanted = wanted.replace("bundle_id:0", &bundle_id);
            if seen != wanted {
                wrong.push(format!("{item} is {seen} instead of {wanted}"));
            }
        }
        for mode in ["survival", "creative"] {
            let from = if mode == "survival" { 0 } else { HALF };
            live.command(&format!("gamemode {mode} Steve")).await?;
            let game_type = if mode == "survival" { 0 } else { 1 };
            steve.until("they have the game mode", |state| state.game_type == game_type).await?;
            let before = live.inventory(&steve).await?;
            ensure!(before.len() == items.len(), "the server has {before:?}");
            let since = steve.now();
            for slot in from..from + items.len() {
                let to = (slot + HALF) % (2 * HALF);
                if let Err(error) = steve.move_stack(own(slot as u8), own(to as u8)).await {
                    wrong.push(format!("{} can not be moved in {mode}: {error:#}", items[slot - from].0));
                }
            }
            let after = live.inventory_when(&steve, |after| not_moved(&before, after).is_empty()).await?;
            wrong.extend(not_moved(&before, &after).iter().map(|it| format!("moved in {mode}: {it}")));
            for slot in corrected(live, &steve, since).await? {
                wrong.push(format!("the server corrects {} after a move in {mode}", items[slot % HALF].0));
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

/// Bundles are counted from the join on, and Steve may still have some of another scene at that time.
/// A bundle keeps its number, so a new one comes right after those the client has seen.
fn next_bundle_id(client: &Client) -> Result<i32> {
    let contents = client.packets::<InventoryContentPacket>(Moment::START).into_iter().flat_map(|it| it.contents);
    let slots = client.packets::<InventorySlotPacket>(Moment::START).into_iter().map(|it| it.item);
    let mut next = 0;
    for item in contents.chain(slots) {
        if let Some(Value::Int(id)) = tag_of(&item)?.get("bundle_id") {
            next = next.max(id + 1);
        }
    }
    Ok(next)
}

fn without_hash(item: &str) -> String {
    let Some((before, rest)) = item.split_once("GeyserHash:") else { return item.to_owned() };
    let rest = rest.trim_start_matches(|it: char| it == '-' || it.is_ascii_digit());
    let all = format!("{before}{}", rest.strip_prefix(',').unwrap_or(rest));
    all.replace(",}", "}").trim_end_matches(" {}").to_owned()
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
        write!(text, " {}", describe(&tag_of(item)?))?;
    }
    Ok(text)
}

/// They are in the menu, but as in Java nobody can take them, because Geyser finds no item of Java for them
const NOT_IN_JAVA: [(&str, i32); 3] =
    [("minecraft:cocoa_beans", 0), ("minecraft:empty_map", 2), ("geysermc:furnace_minecart", 0)];

/// What Geyser writes on an item although the one in the menu does not have it, as in Java
const ADDED: &[(&str, &str)] = &[
    ("minecraft:arrow", r#"{display:{Name:"§r§fTipped Arrow"}}"#),
    ("minecraft:axolotl_bucket", "{AppendCustomName:1b}"),
    ("minecraft:axolotl_bucket", r#"{BodyID:""}"#),
    ("minecraft:axolotl_bucket", r#"{ColorID:""}"#),
    ("minecraft:axolotl_bucket", r#"{CustomName:"Axolotl"}"#),
    ("minecraft:banner", "{Patterns:[]}"),
    ("minecraft:banner", r#"{display:{Name:"§r§eOminous Banner"}}"#),
    (
        "minecraft:decorated_pot",
        r#"{sherds:["minecraft:brick","minecraft:brick","minecraft:brick","minecraft:brick"]}"#,
    ),
    ("minecraft:shield", "{Patterns:[]}"),
    ("minecraft:tropical_fish_bucket", "{AppendCustomName:1b}"),
    ("minecraft:tropical_fish_bucket", r#"{CustomName:"Tropical Fish"}"#),
    ("minecraft:writable_book", "{pages:[]}"),
];

fn is_added(name: &str, damage: i32, menu_tag: &HashMap<String, Value>, key: &str, value: &Value) -> bool {
    match (key, value) {
        // Other arrows and banners have no name
        ("display", _) if name == "minecraft:arrow" && damage == 0 => false,
        ("display", _) if name == "minecraft:banner" && menu_tag.get("Type") != Some(&Value::Int(1)) => false,
        ("GeyserHash", Value::Int(_)) | ("Damage", Value::Int(0)) => true,
        ("bundle_id", Value::Int(_)) => name.ends_with("bundle"),
        _ => ADDED.contains(&(name, &describe(&HashMap::from([(key.to_owned(), value.clone())])))),
    }
}

/// How an item is not what it was in the menu
fn differences(state: &ClientState, seen: &ItemData, menu: &ItemData) -> Result<Vec<String>> {
    let name = state.item_name(menu);
    let loses_damage = match name {
        // As in Java: it only gets the color, and there are no effects for the numbers of the stews
        "minecraft:firework_star" | "minecraft:suspicious_stew" => true,
        // Java has no potion of decay, and no arrow either
        "minecraft:arrow" => menu.damage == 37,
        "minecraft:potion" | "minecraft:splash_potion" | "minecraft:lingering_potion" => menu.damage == 36,
        _ => false,
    };
    let damage = if loses_damage { 0 } else { menu.damage };
    let mut differences = Vec::new();
    if (state.item_name(seen), seen.damage, seen.count) != (name, damage, menu.count) {
        differences.push("type".to_owned());
    }
    if (&seen.can_break, &seen.can_place) != (&menu.can_break, &menu.can_place) {
        differences.push("blocks to break or place on".to_owned());
    }
    let (seen_tag, menu_tag) = (tag_of(seen)?, tag_of(menu)?);
    let keeps = |key: &str, value: &Value| match key {
        // Only the banner of the pillagers has another type
        "Type" if *value == Value::Int(0) => !seen_tag.contains_key(key),
        // Bedrock has other shades of the colors than Java
        "customColor" if name == "minecraft:firework_star" => seen_tag.contains_key(key),
        _ => seen_tag.get(key) == Some(value),
    };
    let lost = menu_tag.iter().filter(|(key, value)| !keeps(key, value));
    let is_new =
        |key: &str, value: &Value| !menu_tag.contains_key(key) && !is_added(name, damage, &menu_tag, key, value);
    let added = seen_tag.iter().filter(|(key, value)| is_new(key, value));
    differences.extend(lost.chain(added).map(|(key, _)| key.clone()));
    Ok(differences)
}

fn tag_of(item: &ItemData) -> Result<HashMap<String, Value>> {
    if item.nbt_data.is_empty() {
        return Ok(HashMap::new());
    }
    Ok(nbtx::from_le_bytes(&mut std::io::Cursor::new(&item.nbt_data))?)
}

/// One player takes everything out of the creative menu, another one gets a copy from the server.
/// It has to show the same as in the menu.
pub async fn creative_menu(live: &Live) -> Result<()> {
    const X: i32 = 3700;
    let mut java = BTreeMap::<(String, i32), Vec<String>>::new();
    let (mut damages, mut by_name) = (HashMap::new(), HashMap::<_, Vec<_>>::new());
    for item in mappings::items()? {
        damages.insert(item.id.clone(), item.damage);
        by_name.entry(item.bedrock.clone()).or_default().push(item.id.clone());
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
    let (java, damages, by_name) = (&java, &damages, &by_name);
    let wrong = try_join_all(pairs.iter().enumerate().map(|(index, (name, other))| async move {
        let steve = live.join_at(name, X + 4 * index as i32, 0).await?;
        let alex = live.join_at(other, X + 4 * index as i32 + 2, 0).await?;
        live.command(&format!("gamemode creative {name}")).await?;
        steve.until("they are in creative mode", |state| state.game_type == 1).await?;
        steve.open_inventory().await?;
        let mut menu =
            steve.packets::<CreativeContentPacket>(Moment::START).pop().context("there is no creative menu")?.contents;
        menu.retain(|it| !NOT_IN_JAVA.contains(&(steve.state().item_name(&it.item), it.item.damage)));
        ensure!(menu.len() > 1500, "only {} items are in the creative menu", menu.len());
        let mut wrong = Vec::new();
        for items in menu.chunks(2 * HALF).skip(index).step_by(count) {
            for (slot, item) in items.iter().enumerate() {
                if let Err(error) = take_from_menu(&steve, item, slot as u8).await {
                    wrong.push(format!("{error:#}"));
                }
            }
            // They still have what was in the menu before
            live.command(&format!("clear {other}")).await?;
            let has_nothing = |state: &ClientState| (0..2 * HALF).all(|slot| state.slot(INVENTORY, slot).1 == 0);
            alex.until("they have nothing", has_nothing).await?;
            let on_server = live.inventory_when(&steve, |has| has.len() == items.len()).await?;
            live.command(&format!("function live:copy_{}", name.to_lowercase())).await?;
            let is_there = |state: &ClientState| {
                (0..items.len()).all(|slot| state.slot(INVENTORY, slot).1 > 0 || !on_server.contains_key(&slot))
            };
            alex.until("they have a copy", is_there).await?;
            for (slot, item) in items.iter().enumerate() {
                let state = alex.state();
                let Some(server) = on_server.get(&slot) else {
                    wrong.push(format!("the server does not have {}", describe_data(&state, &item.item)?));
                    continue;
                };
                let mut wanted = item.item.clone();
                // The number of a block can be 0, too, so beds and banners without one look like that block
                let is_block = {
                    let palette = state.palette.as_ref().context("no blocks")?;
                    wanted.block_runtime_id != 0 || palette.name(0) == state.item_name(&wanted)
                };
                if wanted.damage == 0 && is_block {
                    // The block tells what it is, so the menu goes without the damage that Geyser has for it
                    let id = server.split_once("id: \"").and_then(|(_, rest)| rest.split_once('"'));
                    wanted.damage = id.and_then(|(id, _)| damages.get(id).copied()).unwrap_or(0);
                }
                let menu = describe_data(&state, &wanted)?;
                let name = state.item_name(&wanted).to_owned();
                // The mappings don't have the damage of potions and the like, which are components in Java
                let ids = java.get(&(name.clone(), wanted.damage)).or(by_name.get(&name));
                let ids = ids.with_context(|| format!("no item of Java is {menu}"))?;
                let seen = describe_item(&state, slot)?;
                let copied = state.item(INVENTORY, slot).context("the slot is gone")?;
                let mut differences = differences(&state, copied, &wanted)?;
                if !ids.iter().any(|id| server.contains(&format!("id: \"{id}\""))) {
                    differences.push("type on the server".to_owned());
                }
                if !differences.is_empty() {
                    let differences = differences.join(", ");
                    wrong.push(format!("{menu} is {server} on the server and {seen} for others: {differences}"));
                }
                let (block, copied) = (item.item.block_runtime_id, copied.block_runtime_id);
                if copied != block {
                    wrong.push(format!("{menu} shows the block {block}, but others see {copied:?}"));
                }
            }
            // Delete it all again
            for slot in 0..items.len() as u8 {
                if steve.state().has(own(slot)).1 > 0 {
                    steve.order_at_once(|it| it.destroy(1, own(slot))).await?;
                }
            }
            let left = live.inventory_when(&steve, BTreeMap::is_empty).await?;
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
    client.order_at_once(build).await.with_context(|| format!("{name} can not be taken from the menu"))
}

/// Dropping and deleting, from the menu, the inventory and the cursor
pub async fn creative_actions(live: &Live) -> Result<()> {
    const X: i32 = 3750;
    let steve = live.join_at("Steve", X, 0).await?;
    live.command("gamemode creative Steve").await?;
    steve.until("they are in creative mode", |state| state.game_type == 1).await?;
    steve.open_inventory().await?;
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
            r#"components:{"minecraft:sign_text_front":{messages:["Hello","","",""]}}"#,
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
                // A head always has its owner, and a banner its patterns
                if !block.starts_with("player_head") && !block.starts_with("white_banner") {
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
    live.has(&steve, hotbar_slot, "id:\"minecraft:clock\"").await?;
    live.command("kill @e[type=item_frame]").await?;
    steve.leave().await;
    Ok(())
}

impl Live {
    /// What somebody has on the server, as soon as it is right. The console can be faster than what the
    /// player did, so it is not always at once.
    async fn inventory_when(
        &self,
        client: &Client,
        is_right: impl Fn(&BTreeMap<usize, String>) -> bool,
    ) -> Result<BTreeMap<usize, String>> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let has = self.inventory(client).await?;
            if is_right(&has) || Instant::now() > deadline {
                return Ok(has);
            }
            sleep(Duration::from_millis(100)).await;
        }
    }

    /// Everything somebody has on the server, by the slot. The chat tells them, because the console
    /// only gets the first part of long data.
    pub async fn inventory(&self, client: &Client) -> Result<BTreeMap<usize, String>> {
        let since = client.now();
        let list = r#"{"nbt":"Inventory","entity":"@s","plain":true}"#;
        self.command(&format!("execute as {0} run tellraw {0} {list}", client.name())).await?;
        let is_list = |packet: &TextPacket| packet.message.starts_with("\u{a7}r[");
        let list = client.packet(since, "the server tells them what they have", is_list).await?.message;
        let mut slots = BTreeMap::new();
        for item in compounds(&list) {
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
