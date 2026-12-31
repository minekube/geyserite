use std::collections::BTreeMap;

use anyhow::{ensure, Context, Result};
use bedrock_protocol_rs::packet::AddEntityPacket;
use geyserite_test_harness::client::{Client, EntityClick};

use tokio::time::sleep;

use crate::stage::{Stage, DYING, GROUND};

const SLOTS: usize = 36;

fn all_items() -> Result<Vec<String>> {
    let mappings = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/mappings/items.json");
    let items: BTreeMap<String, serde_json::Value> = serde_json::from_slice(&std::fs::read(mappings)?)?;
    Ok(items.into_keys().filter(|item| item != "minecraft:air").collect())
}

/// The inventory full of one item after the other
pub async fn every_item(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    for items in all_items()?.chunks(SLOTS) {
        stage.step(&steve, items.first().context("no item")?, &put(items)).await?;
    }
    stage.leave(steve).await
}

/// Commands that fill the inventory
fn put(items: &[impl AsRef<str>]) -> Vec<String> {
    let slot = |slot: usize| if slot < 9 { format!("hotbar.{slot}") } else { format!("inventory.{}", slot - 9) };
    let put = |(index, item): (usize, _)| {
        format!("item replace entity Steve {} with {}", slot(index), AsRef::<str>::as_ref(item))
    };
    items.iter().enumerate().map(put).collect()
}

/// Everything an item can have in addition to what it is
pub async fn with_components(stage: &Stage<'_>) -> Result<()> {
    let mut items: Vec<String> = [
        r#"diamond_sword[enchantments={sharpness:5,looting:3,mending:1,sweeping_edge:2},damage=100]"#,
        r#"diamond_sword[enchantments={sharpness:255},rarity=epic,custom_name={text:"Blade",color:"gold",bold:true}]"#,
        r#"netherite_pickaxe[unbreakable={},repair_cost=5]"#,
        r#"stick[lore=["one",{text:"two",color:"green"},{translate:"item.minecraft.stick"}]]"#,
        r#"stick[item_name={text:"Wand",color:"aqua"},enchantment_glint_override=true]"#,
        r#"stick[custom_name="",tooltip_display={hide_tooltip:true}]"#,
        r#"stick[attribute_modifiers=[{type:"attack_damage",id:"compare:a",amount:4,operation:"add_value",slot:"mainhand"},{type:"movement_speed",id:"compare:b",amount:-0.25,operation:"add_multiplied_base",slot:"any"}]]"#,
        r#"stick[max_stack_size=1,max_damage=50,damage=10]"#,
        r##"stick[can_break=[{blocks:"stone"}],can_place_on=[{blocks:"#minecraft:logs"},{blocks:["dirt","stone"]}]]"##,
        r#"stick[item_model="minecraft:diamond",custom_model_data={floats:[1.0f]}]"#,
        r#"enchanted_book[stored_enchantments={protection:4,soul_speed:3,breach:4,density:5,wind_burst:2}]"#,
        r#"leather_chestplate[dyed_color=1193046]"#,
        r#"leather_horse_armor[dyed_color=16711680]"#,
        r#"wolf_armor[dyed_color=255]"#,
        r#"iron_chestplate[trim={material:"minecraft:gold",pattern:"minecraft:ward"}]"#,
        r#"netherite_boots[trim={material:"minecraft:netherite",pattern:"minecraft:sentry"}]"#,
        r#"diamond_helmet[trim={material:"minecraft:resin",pattern:"minecraft:bolt"},enchantments={respiration:3}]"#,
        r#"white_banner[banner_patterns=[{pattern:"minecraft:creeper",color:"red"},{pattern:"minecraft:flow",color:"lime"},{pattern:"minecraft:gradient",color:"black"}]]"#,
        r#"white_banner[banner_patterns=[{pattern:"minecraft:rhombus",color:"cyan"},{pattern:"minecraft:stripe_bottom",color:"light_gray"},{pattern:"minecraft:stripe_center",color:"gray"},{pattern:"minecraft:border",color:"light_gray"},{pattern:"minecraft:stripe_middle",color:"black"},{pattern:"minecraft:half_horizontal",color:"light_gray"},{pattern:"minecraft:circle",color:"light_gray"},{pattern:"minecraft:border",color:"black"}]]"#,
        r#"shield[base_color="blue",banner_patterns=[{pattern:"minecraft:skull",color:"white"}],damage=20]"#,
        r#"writable_book[writable_book_content={pages:["one","two\nlines"]}]"#,
        r#"written_book[written_book_content={title:"T",author:"A",generation:2,pages:["one",{text:"red",color:"red"},{translate:"block.minecraft.stone"}]}]"#,
        r#"firework_rocket[fireworks={flight_duration:3,explosions:[{shape:"star",colors:[I;11743532,1973019],fade_colors:[I;4312372],has_trail:true,has_twinkle:true},{shape:"creeper",colors:[I;16777215]}]}]"#,
        r#"firework_star[firework_explosion={shape:"burst",colors:[I;2437522,14602026],has_trail:true}]"#,
        r#"firework_star[firework_explosion={shape:"large_ball",colors:[I;1193046]}]"#,
        r#"bundle[bundle_contents=[{id:"minecraft:stone",count:12},{id:"minecraft:diamond_sword",count:1,components:{"minecraft:damage":5}}]]"#,
        r#"red_bundle"#,
        r#"white_shulker_box[container=[{slot:0,item:{id:"minecraft:apple",count:3}},{slot:26,item:{id:"minecraft:written_book",count:1,components:{"minecraft:written_book_content":{title:"In",author:"A",pages:["x"]}}}}]]"#,
        r#"chest[container=[{slot:0,item:{id:"minecraft:apple",count:3}}]]"#,
        r#"crossbow[charged_projectiles=[{id:"minecraft:arrow",count:1}]]"#,
        r#"crossbow[charged_projectiles=[{id:"minecraft:firework_rocket",count:1}]]"#,
        r#"player_head[profile={name:"Notch",id:[I;110787060,1156138790,-1514210135,238594805],properties:[]}]"#,
        r#"compass[lodestone_tracker={target:{dimension:"minecraft:overworld",pos:[I;1,2,3]},tracked:false}]"#,
        r#"decorated_pot[pot_decorations={back:"minecraft:angler_pottery_sherd",right:"minecraft:heart_pottery_sherd"}]"#,
        r#"tropical_fish_bucket[tropical_fish/pattern="betty",tropical_fish/base_color="red",tropical_fish/pattern_color="blue"]"#,
        r#"axolotl_bucket[axolotl/variant="blue"]"#,
        r#"ominous_bottle[ominous_bottle_amplifier=3]"#,
        r#"suspicious_stew[suspicious_stew_effects=[{id:"minecraft:blindness",duration:100}]]"#,
        r#"filled_map[map_id=1]"#,
        r#"filled_map[map_decorations={a:{type:"minecraft:red_x",x:1,z:1,rotation:0f}}]"#,
        r#"light[block_state={level:"7"}]"#,
        r#"bee_nest[block_state={honey_level:"5"}]"#,
        r#"elytra[damage=431]"#,
        r#"potion[potion_contents={potion:"minecraft:swiftness",custom_effects:[{id:"minecraft:poison",duration:200,amplifier:1}]}]"#,
        r#"potion[potion_contents={custom_color:16711680,custom_effects:[{id:"minecraft:luck",duration:-1}]}]"#,
        r#"potion[potion_contents={custom_name:"harming"}]"#,
        r#"jukebox[custom_data={a:1b}]"#,
        r#"spawner[block_entity_data={id:"minecraft:mob_spawner",SpawnData:{entity:{id:"minecraft:pig"}}}]"#,
        r#"trident[enchantments={riptide:3}]"#,
        r#"mace[enchantments={density:5,breach:4,wind_burst:3}]"#,
    ]
    .map(str::to_owned)
    .into();
    for instrument in ["ponder", "sing", "seek", "feel", "admire", "call", "yearn", "dream"] {
        items.push(format!("goat_horn[instrument=\"minecraft:{instrument}_goat_horn\"]"));
    }
    for potion in [
        "water",
        "mundane",
        "thick",
        "awkward",
        "night_vision",
        "long_night_vision",
        "invisibility",
        "long_invisibility",
        "leaping",
        "long_leaping",
        "strong_leaping",
        "fire_resistance",
        "long_fire_resistance",
        "swiftness",
        "long_swiftness",
        "strong_swiftness",
        "slowness",
        "long_slowness",
        "strong_slowness",
        "turtle_master",
        "long_turtle_master",
        "strong_turtle_master",
        "water_breathing",
        "long_water_breathing",
        "healing",
        "strong_healing",
        "harming",
        "strong_harming",
        "poison",
        "long_poison",
        "strong_poison",
        "regeneration",
        "long_regeneration",
        "strong_regeneration",
        "strength",
        "long_strength",
        "strong_strength",
        "weakness",
        "long_weakness",
        "luck",
        "slow_falling",
        "long_slow_falling",
        "wind_charged",
        "weaving",
        "oozing",
        "infested",
    ] {
        for item in ["potion", "splash_potion", "lingering_potion", "tipped_arrow"] {
            items.push(format!("{item}[potion_contents={{potion:\"minecraft:{potion}\"}}]"));
        }
    }
    let steve = stage.arrive("Steve", 0, 0).await?;
    for items in items.chunks(SLOTS) {
        for (command, item) in put(items).iter().zip(items) {
            let answer = stage.command(command).await?;
            ensure!(answer.contains("Replaced"), "{item}: {answer}");
        }
        stage.end_step(&steve, items.first().context("no item")?).await?;
    }
    stage.command("advancement grant Steve everything").await?;
    stage.leave(steve).await
}

const SHOP: i32 = 3000;

/// Opens everything that has slots, with something in it.
pub async fn containers(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", SHOP, 0).await?;
    let blocks = [
        ("chest", 3), ("trapped_chest", 3), ("ender_chest", 0), ("barrel", 3), ("white_shulker_box", 3), ("dispenser", 3),
        ("dropper", 3), ("hopper", 3), ("furnace", 3), ("blast_furnace", 3), ("smoker", 3), ("brewing_stand", 5),
        ("crafting_table", 0), ("enchanting_table", 0), ("anvil", 0), ("grindstone", 0), ("smithing_table", 0),
        ("stonecutter", 0), ("cartography_table", 0), ("loom", 0), ("beacon", 1), ("crafter", 3),
        ("lectern[has_book=true]{Book:{id:\"minecraft:written_book\",count:1,components:{\"minecraft:written_book_content\":{title:\"T\",author:\"A\",pages:[\"one\",\"two\"]}}},Page:1}", 0),
    ];
    let filling =
        ["apple 3", "diamond_sword[damage=5]", "stick[custom_name=\"S\"]", "blaze_powder 2", "blaze_powder 4"];
    stage.command("item replace entity Steve hotbar.4 with minecraft:emerald 7").await?;
    for (index, (block, slots)) in (0..).zip(blocks) {
        let (x, z) = (SHOP - 4 + index % 8, 2 - index / 8);
        stage.command(&format!("setblock {x} {GROUND} {z} minecraft:air")).await?;
        stage.command(&format!("setblock {x} {GROUND} {z} minecraft:{block}")).await?;
        for (slot, item) in filling.iter().enumerate().take(slots) {
            stage
                .command(&format!("item replace block {x} {GROUND} {z} container.{slot} with minecraft:{item}"))
                .await?;
        }
        stage.end_step(&steve, &format!("puts {block}")).await?;
        steve.click_block(x, GROUND, z).await?;
        is_open(stage, &steve, block).await?;
        stage.command(&format!("setblock {x} {GROUND} {z} minecraft:air")).await?;
        stage.end_step(&steve, &format!("closes {block}")).await?;
    }
    stage.leave(steve).await
}

async fn is_open(stage: &Stage<'_>, client: &Client, what: &str) -> Result<()> {
    client.until(&format!("{what} is open"), |state| state.open_container.is_some()).await?;
    // Chests say it again after a few ticks
    stage.settle(client).await?;
    stage.end_step(client, &format!("opens {what}")).await?;
    client.close_container().await?;
    stage.settle(client).await
}

/// Opens what animals and carts have in them.
pub async fn of_entities(stage: &Stage<'_>) -> Result<()> {
    stage.keep(SHOP + 200).await?;
    // Horses would eat grass now and then
    let ground = GROUND - 1;
    stage.paper.run(&format!("setblock {} {ground} 1 minecraft:dirt", SHOP + 200)).await?;
    let steve = stage.arrive("Steve", SHOP + 200, 0).await?;
    let offers = "VillagerData:{profession:\"minecraft:librarian\",level:3,type:\"minecraft:snow\"},Xp:80,Offers:{Recipes:[\
        {buy:{id:\"minecraft:wheat\",count:20},sell:{id:\"minecraft:emerald\",count:1},maxUses:16,uses:16},\
        {buy:{id:\"minecraft:emerald\",count:5},buyB:{id:\"minecraft:book\",count:1},sell:{id:\"minecraft:enchanted_book\",\
        count:1,components:{\"minecraft:stored_enchantments\":{\"minecraft:mending\":1}}},maxUses:12,specialPrice:-2,demand:3,priceMultiplier:0.2f,xp:5}]}";
    let entities = [
        ("villager", offers, false),
        ("wandering_trader", "Offers:{Recipes:[{buy:{id:\"minecraft:emerald\",count:1},sell:{id:\"minecraft:kelp\",count:3},maxUses:12}]}", false),
        ("horse", "Tame:1b,equipment:{saddle:{id:\"minecraft:saddle\",count:1},body:{id:\"minecraft:iron_horse_armor\",count:1}}", true),
        ("donkey", "Tame:1b,ChestedHorse:1b,Items:[{Slot:0b,id:\"minecraft:apple\",count:3}]", true),
        ("llama", "Tame:1b,ChestedHorse:1b,Strength:3,equipment:{body:{id:\"minecraft:red_carpet\",count:1}}", true),
        ("chest_minecart", "Items:[{Slot:4b,id:\"minecraft:apple\",count:3}]", false),
        ("hopper_minecart", "Items:[{Slot:1b,id:\"minecraft:apple\",count:3}]", false),
        ("oak_chest_boat", "Items:[{Slot:4b,id:\"minecraft:apple\",count:3}]", true),
    ];
    for (kind, data, sneaks) in entities {
        let summon = format!(
            "summon minecraft:{kind} {}.5 {GROUND} 1.5 {{NoAI:1b,Silent:1b,Tags:[\"shop\"],{data}}}",
            SHOP + 200
        );
        let since = steve.now();
        let answer = stage.command(&summon).await?;
        ensure!(answer.contains("Summoned"), "{kind}: {answer}");
        let added = steve.packet::<AddEntityPacket>(since, "they see it", |_| true).await?;
        stage.end_step(&steve, &format!("sees {kind}")).await?;
        if sneaks {
            steve.sneak(true);
            stage.settle(&steve).await?;
        }
        steve.click_entity(added.runtime_entity_id, EntityClick::Interact).await?;
        is_open(stage, &steve, kind).await?;
        if sneaks {
            steve.sneak(false);
        }
        // What they have would fly in a random direction
        stage.command("data merge entity @e[tag=shop,limit=1] {Items:[],ChestedHorse:0b}").await?;
        stage.command("kill @e[tag=shop]").await?;
        sleep(DYING).await;
        stage.end_step(&steve, &format!("{kind} is gone")).await?;
    }
    stage.leave(steve).await
}
