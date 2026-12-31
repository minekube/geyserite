use std::time::Duration;

use anyhow::Result;
use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::Vector3i;
use geyserite_test_harness::client::{own, Client};
use tokio::time::sleep;

use crate::stage::{Stage, GROUND};

/// The places where blocks do something, each in the middle of its own field
const YARD: i32 = 5000;
/// In front of whoever stands in the middle, who should not pick up what falls out
const Z: i32 = 3;

/// The sides of a block
const DOWN: i32 = 0;
const NORTH: i32 = 2;

fn at(x: i32, y: i32, z: i32) -> String {
    format!("{} {} {z}", YARD + x, GROUND + y)
}

fn put(x: i32, y: i32, z: i32, block: &str) -> String {
    format!("setblock {} minecraft:{block}", at(x, y, z))
}

fn hold(item: &str) -> String {
    format!("item replace entity Steve hotbar.0 with minecraft:{item}")
}

/// Takes everything away without a sound, and repairs the ground after explosions.
fn empty() -> Vec<String> {
    vec![
        // As far as water flows
        format!("fill {} {} minecraft:air strict", at(-8, 0, -8), at(8, 5, 11)),
        format!("fill {} {} minecraft:dirt strict", at(-8, -3, -8), at(8, -2, 8)),
        format!("fill {} {} minecraft:grass_block strict", at(-8, -1, -8), at(8, -1, 8)),
        "kill @e[type=!minecraft:player]".to_owned(),
        "clear Steve".to_owned(),
    ]
}

async fn enter(stage: &Stage<'_>) -> Result<Client> {
    // Something of a scenario that failed may still be there
    stage.keep(YARD).await?;
    for command in empty() {
        stage.paper.run(&command).await?;
    }
    let steve = stage.arrive("Steve", YARD, 0).await?;
    stage.protect(&steve).await?;
    stage.step(&steve, "an empty yard", &empty()).await?;
    Ok(steve)
}

async fn go_home(stage: &Stage<'_>, steve: Client) -> Result<()> {
    stage.step(&steve, "everything is gone", &empty()).await?;
    stage.leave(steve).await
}

/// Somebody else in the yard, whom nobody records
async fn come(stage: &Stage<'_>, name: &str, x: i32) -> Result<Client> {
    let other = stage.join_over(stage.elsewhere, name).await?;
    stage.command(&format!("tp {name} {}.5 {GROUND} 0.5 0 0", YARD + x)).await?;
    stage.settle(&other).await?;
    other.until("they are in the yard", |state| state.block(YARD, GROUND - 1, Z).is_some()).await?;
    Ok(other)
}

async fn click(stage: &Stage<'_>, steve: &Client, what: &str) -> Result<()> {
    steve.hold(0).await?;
    steve.click_block(YARD, GROUND, Z).await?;
    stage.end_step(steve, what).await
}

/// Everything with a lid is opened by one or two players, by Steve and by somebody else.
pub async fn lids(stage: &Stage<'_>) -> Result<()> {
    let steve = enter(stage).await?;
    let alex = come(stage, "Alex", 1).await?;
    stage.end_step(&steve, "Alex is there").await?;
    for (name, blocks) in [
        ("a chest", vec![put(0, 0, Z, "chest[facing=north]")]),
        (
            "a double chest",
            vec![put(0, 0, Z, "chest[facing=north,type=left]"), put(-1, 0, Z, "chest[facing=north,type=right]")],
        ),
        ("a trapped chest", vec![put(0, 0, Z, "trapped_chest[facing=north]"), put(1, 0, Z, "redstone_wire")]),
        (
            "a double trapped chest",
            vec![
                put(0, 0, Z, "trapped_chest[facing=north,type=left]"),
                put(-1, 0, Z, "trapped_chest[facing=north,type=right]"),
            ],
        ),
        ("a copper chest", vec![put(0, 0, Z, "copper_chest[facing=north]")]),
        ("a barrel", vec![put(0, 0, Z, "barrel[facing=up]")]),
        ("an ender chest", vec![put(0, 0, Z, "ender_chest[facing=north]")]),
        ("a shulker box", vec![put(0, 0, Z, "shulker_box[facing=up]")]),
        ("a chest under a block", vec![put(0, 0, Z, "chest[facing=north]"), put(0, 1, Z, "stone")]),
    ] {
        stage.step(&steve, &format!("puts {name}"), &blocks).await?;
        for (other, client) in [("Steve", &steve), ("Alex", &alex)] {
            client.click_block(YARD, GROUND, Z).await?;
            // Lids move for half a second
            sleep(Duration::from_millis(600)).await;
            stage.end_step(&steve, &format!("{other} opens {name}")).await?;
        }
        for (other, client) in [("Steve", &steve), ("Alex", &alex)] {
            if client.state().open_container.is_some() {
                client.close_container().await?;
            }
            sleep(Duration::from_millis(600)).await;
            stage.end_step(&steve, &format!("{other} closes {name}")).await?;
        }
        stage.step(&steve, &format!("takes {name} away"), &empty()).await?;
    }
    alex.leave().await;
    go_home(stage, steve).await
}

/// Redstone moves doors, pistons and whatever else has two states.
pub async fn by_redstone(stage: &Stage<'_>) -> Result<()> {
    let steve = enter(stage).await?;
    let door =
        |kind: &str| vec![put(0, 0, Z, &format!("{kind}[half=lower]")), put(0, 1, Z, &format!("{kind}[half=upper]"))];
    let one = |block: &str| vec![put(0, 0, Z, block)];
    for (name, blocks) in [
        ("an iron door", door("iron_door")),
        ("an oak door", door("oak_door")),
        ("a copper door", door("copper_door")),
        ("a nether wood door", door("warped_door")),
        ("an iron trapdoor", one("iron_trapdoor[half=bottom]")),
        ("a spruce trapdoor", one("spruce_trapdoor[half=top]")),
        ("a fence gate", one("oak_fence_gate")),
        ("a lamp", one("redstone_lamp")),
        ("a copper bulb", one("copper_bulb")),
        ("a powered rail", one("powered_rail")),
        ("an activator rail", one("activator_rail")),
        ("a hopper", one("hopper")),
        ("tnt", one("tnt")),
        ("a dropper with an item", one("dropper[facing=up]{Items:[{Slot:0b,id:\"minecraft:stone\",count:1}]}")),
        ("a crafter", one("crafter[orientation=up_north]{Items:[{Slot:0b,id:\"minecraft:oak_log\",count:1}]}")),
        ("a crafter without items", one("crafter[orientation=up_north]")),
        ("a piston", one("piston[facing=up]")),
        ("a piston with a chest above", vec![put(0, 0, Z, "piston[facing=up]"), put(0, 1, Z, "chest")]),
        (
            "a piston with many blocks",
            vec![
                put(0, 0, Z, "piston[facing=east]"),
                format!("fill {} {} minecraft:oak_planks", at(1, 0, Z), at(4, 0, Z)),
            ],
        ),
        ("a sticky piston", vec![put(0, 0, Z, "sticky_piston[facing=up]"), put(0, 1, Z, "gold_block")]),
        (
            "a sticky piston with slime",
            vec![
                put(0, 0, Z, "sticky_piston[facing=up]"),
                put(0, 1, Z, "slime_block"),
                put(1, 1, Z, "oak_planks"),
                put(0, 2, Z, "honey_block"),
            ],
        ),
        ("a wall of command blocks", one("command_block{Command:\"say hello\"}")),
        ("a structure block", one("structure_block[mode=load]")),
        ("a copper golem statue", one("copper_golem_statue")),
        ("a dragon head", one("dragon_head")),
        ("a big dripleaf", one("big_dripleaf")),
    ] {
        stage.step(&steve, &format!("puts {name}"), &blocks).await?;
        for (step, block) in [("power for", "redstone_block"), ("no power for", "air")] {
            stage.command(&put(0, 0, Z + 1, block)).await?;
            sleep(Duration::from_millis(400)).await;
            stage.end_step(&steve, &format!("{step} {name}")).await?;
        }
        stage.step(&steve, &format!("takes {name} away"), &empty()).await?;
    }
    go_home(stage, steve).await
}

/// Every instrument, every note and every record
pub async fn music(stage: &Stage<'_>) -> Result<()> {
    let steve = enter(stage).await?;
    for (instrument, block) in [
        ("harp", "dirt"),
        ("basedrum", "stone"),
        ("snare", "sand"),
        ("hat", "glass"),
        ("bass", "oak_planks"),
        ("flute", "clay"),
        ("bell", "gold_block"),
        ("guitar", "white_wool"),
        ("chime", "packed_ice"),
        ("xylophone", "bone_block"),
        ("iron_xylophone", "iron_block"),
        ("cow_bell", "soul_sand"),
        ("didgeridoo", "pumpkin"),
        ("bit", "emerald_block"),
        ("banjo", "hay_block"),
        ("pling", "glowstone"),
        ("trumpet", "copper_block"),
    ] {
        let blocks = [put(0, 0, Z, block), put(0, 1, Z, "note_block[note=7]"), put(0, 1, Z + 1, "redstone_block")];
        stage.step(&steve, instrument, &blocks).await?;
        stage.step(&steve, &format!("no power for {instrument}"), &[put(0, 1, Z + 1, "air")]).await?;
    }
    for head in [
        "skeleton_skull",
        "wither_skeleton_skull",
        "zombie_head",
        "creeper_head",
        "dragon_head",
        "piglin_head",
        "player_head",
    ] {
        let blocks = [put(0, 0, Z, "note_block[note=3]"), put(0, 1, Z, head), put(0, 0, Z + 1, "redstone_block")];
        stage.step(&steve, &format!("a note block below {head}"), &blocks).await?;
        stage.step(&steve, &format!("no power below {head}"), &[put(0, 0, Z + 1, "air")]).await?;
    }
    stage.step(&steve, "no note blocks", &empty()).await?;
    stage.step(&steve, "a note block", &[put(0, 0, Z, "note_block")]).await?;
    for note in 1..=25 {
        click(stage, &steve, &format!("clicks {note} times")).await?;
    }
    stage.step(&steve, "a jukebox", &[put(0, 0, Z, "jukebox")]).await?;
    for disc in [
        "13",
        "cat",
        "blocks",
        "chirp",
        "far",
        "mall",
        "mellohi",
        "stal",
        "strad",
        "ward",
        "11",
        "wait",
        "otherside",
        "5",
        "pigstep",
        "relic",
        "creator",
        "creator_music_box",
        "precipice",
        "tears",
        "lava_chicken",
    ] {
        stage.step(&steve, &format!("takes {disc}"), &[hold(&format!("music_disc_{disc}"))]).await?;
        click(stage, &steve, &format!("plays {disc}")).await?;
        click(stage, &steve, &format!("stops {disc}")).await?;
        stage.step(&steve, &format!("{disc} is gone"), &["kill @e[type=item]", "clear Steve"]).await?;
    }
    stage.step(&steve, "takes a record", &[hold("music_disc_cat")]).await?;
    click(stage, &steve, "plays a record").await?;
    stage.step(&steve, "destroys the jukebox", &[format!("setblock {} minecraft:air destroy", at(0, 0, Z))]).await?;
    go_home(stage, steve).await
}

/// Bells ring for whoever stands there, from all sides.
pub async fn bells(stage: &Stage<'_>) -> Result<()> {
    let steve = enter(stage).await?;
    for (name, bell) in [
        ("that stands", "bell[attachment=floor,facing=north]"),
        ("that stands sideways", "bell[attachment=floor,facing=east]"),
        ("at the ceiling", "bell[attachment=ceiling,facing=south]"),
        ("at a wall", "bell[attachment=single_wall,facing=west]"),
    ] {
        // Bells fall down without a block to hang on
        let wall = format!("fill {} {} minecraft:stone", at(-1, 0, Z), at(1, 2, Z));
        stage.step(&steve, &format!("a wall for a bell {name}"), &[wall]).await?;
        stage.step(&steve, &format!("puts a bell {name}"), &[put(0, 1, Z, bell)]).await?;
        steve.click_block_at((YARD, GROUND + 1, Z), NORTH, (0.5, 0.5, 0.0)).await?;
        stage.end_step(&steve, &format!("rings a bell {name}")).await?;
        stage.step(&steve, &format!("power for a bell {name}"), &[put(0, 1, Z + 1, "redstone_block")]).await?;
        stage.step(&steve, &format!("takes a bell {name} away"), &empty()).await?;
    }
    go_home(stage, steve).await
}

/// A pyramid with a beacon, whose effect a player chooses
pub async fn beacon(stage: &Stage<'_>) -> Result<()> {
    let steve = enter(stage).await?;
    let pyramid =
        [format!("fill {} {} minecraft:iron_block", at(-1, 0, Z), at(1, 0, Z + 2)), put(0, 1, Z + 1, "beacon")];
    // It looks at its pyramid and makes a sound every 80 ticks, which can be part of any step
    stage.command("tick freeze").await?;
    stage.ticks(80 - stage.time().await? % 80).await?;
    stage.step(&steve, "puts a beacon", &pyramid).await?;
    for _ in 0..2 {
        stage.ticks(80).await?;
    }
    stage.end_step(&steve, "the beacon shines").await?;
    stage.step(&steve, "takes an emerald", &[hold("emerald 3")]).await?;
    steve.click_block(YARD, GROUND + 1, Z + 1).await?;
    steve.until("the beacon is open", |state| state.open_container.is_some()).await?;
    stage.end_step(&steve, "opens the beacon").await?;
    steve.move_some(1, own(0), (ContainerSlotType::BeaconPayment, 27)).await?;
    stage.end_step(&steve, "pays").await?;
    // Haste
    steve
        .order(|it| it.action(ItemStackRequestAction::BeaconPayment { primary_effect: 3, secondary_effect: 0 }))
        .await?;
    stage.end_step(&steve, "chooses an effect").await?;
    stage.ticks(80).await?;
    stage.end_step(&steve, "the beacon works").await?;
    stage.step(&steve, "breaks the beacon", &[format!("setblock {} minecraft:air destroy", at(0, 1, Z + 1))]).await?;
    stage.command("tick unfreeze").await?;
    stage.step(&steve, "no effect", &["effect clear Steve"]).await?;
    go_home(stage, steve).await
}

/// Writes on both sides of signs, as a player and as the server.
pub async fn signs(stage: &Stage<'_>) -> Result<()> {
    let steve = enter(stage).await?;
    for (name, item) in [("a sign", "oak_sign"), ("a hanging sign", "cherry_hanging_sign")] {
        let is_hanging = item.contains("hanging");
        let id = if is_hanging { "HangingSign" } else { "Sign" };
        stage.command(&hold(item)).await?;
        let wall = put(0, 1, Z, "stone");
        stage.step(&steve, &format!("takes {name}"), &if is_hanging { vec![wall] } else { Vec::new() }).await?;
        steve.hold(0).await?;
        if is_hanging {
            steve.click_block_at((YARD, GROUND + 1, Z), DOWN, (0.5, 0.0, 0.5)).await?;
        } else {
            steve.click_block(YARD, GROUND - 1, Z).await?;
        }
        stage.end_step(&steve, &format!("places {name}")).await?;
        for (step, text) in [
            ("writes on", "First\nSecond\n\nFourth"),
            ("writes much on", "a line that is longer than the sign and goes on, and on, and on until nothing fits"),
            ("clears", ""),
        ] {
            write(&steve, id, text).await?;
            stage.end_step(&steve, &format!("{step} {name}")).await?;
            stage.command("clear Steve").await?;
            steve.click_block(YARD, GROUND, Z).await?;
            stage.end_step(&steve, &format!("opens {name} after they {step} it")).await?;
        }
        write(&steve, id, "Text").await?;
        for item in ["glow_ink_sac", "red_dye", "ink_sac", "honeycomb", "stick"] {
            stage.step(&steve, &format!("takes {item} for {name}"), &[hold(item)]).await?;
            click(stage, &steve, &format!("uses {item} on {name}")).await?;
        }
        stage.step(&steve, &format!("takes {name} away"), &empty()).await?;
    }
    for (name, data) in [
        ("other text", "{front_text:{messages:[\"a\",{text:\"b\",color:\"gold\",italic:true},\"\",{translate:\"item.minecraft.stick\"}]}}"),
        ("text on the back", "{back_text:{messages:[\"1\",\"2\",\"3\",\"4\"],color:\"lime\",has_glowing_text:1b}}"),
        ("no text", "{front_text:{messages:[\"\",\"\",\"\",\"\"]},back_text:{messages:[\"\",\"\",\"\",\"\"]}}"),
    ] {
        let place = at(0, 0, Z);
        stage.command(&format!("execute unless block {place} minecraft:oak_sign run setblock {place} minecraft:oak_sign")).await?;
        stage.step(&steve, name, &[format!("data merge block {place} {data}")]).await?;
    }
    go_home(stage, steve).await
}

async fn write(steve: &Client, id: &str, text: &str) -> Result<()> {
    use nbtx::Value;
    let side = |text: &str| {
        Value::Compound(
            [("Text".to_owned(), Value::String(text.to_owned())), ("IgnoreLighting".to_owned(), Value::Byte(0))].into(),
        )
    };
    let sign = Value::Compound(
        [
            ("id".to_owned(), Value::String(id.to_owned())),
            ("x".to_owned(), Value::Int(YARD)),
            ("y".to_owned(), Value::Int(GROUND)),
            ("z".to_owned(), Value::Int(Z)),
            ("FrontText".to_owned(), side(text)),
            ("BackText".to_owned(), side("")),
        ]
        .into(),
    );
    let place = Vector3i::new(YARD, GROUND, Z);
    steve.send(&BlockEntityDataPacket::with_data(place, nbtx::to_net_bytes(&sign)?)).await
}

/// Goes to bed at night, at noon and in a bed that is taken.
pub async fn beds(stage: &Stage<'_>) -> Result<()> {
    let steve = enter(stage).await?;
    // Nobody can skip the night
    let begin = [
        "gamerule minecraft:players_sleeping_percentage 200".to_owned(),
        "time set noon".to_owned(),
        // Otherwise the bed is news only for the first player
        format!("spawnpoint Steve 0 {GROUND} 0"),
    ];
    stage.step(&steve, "noon", &begin).await?;
    let bed = [put(0, 0, Z, "red_bed[part=foot,facing=south]"), put(0, 0, Z + 1, "red_bed[part=head,facing=south]")];
    stage.step(&steve, "puts a bed", &bed).await?;
    click(stage, &steve, "goes to bed at noon").await?;
    stage.step(&steve, "night", &["time set midnight"]).await?;
    click(stage, &steve, "goes to bed at night").await?;
    sleep(Duration::from_millis(500)).await;
    let runtime_id = steve.state().runtime_id;
    steve.send(&PlayerActionPacket::new(runtime_id, PlayerActionType::StopSleep)).await?;
    stage.end_step(&steve, "gets up").await?;

    let alex = come(stage, "Alex", 1).await?;
    // Everybody reads about the first time in a bed
    stage.paper.run("advancement revoke Alex everything").await?;
    stage.end_step(&steve, "Alex is there").await?;
    alex.click_block(YARD, GROUND, Z).await?;
    stage.end_step(&steve, "Alex goes to bed").await?;
    click(stage, &steve, "clicks the bed of Alex").await?;
    stage.step(&steve, "destroys the bed", &[format!("setblock {} minecraft:air destroy", at(0, 0, Z))]).await?;
    stage.step(&steve, "Alex goes away", &["kill @e[type=minecraft:item]", "tp Alex 0 -60 0"]).await?;
    alex.leave().await;
    sleep(Duration::from_millis(500)).await;
    stage.end_step(&steve, "Alex is gone").await?;
    stage.step(&steve, "puts a bed again", &bed).await?;
    stage.step(&steve, "a wall over the bed", &[put(0, 1, Z, "stone"), put(0, 1, Z + 1, "stone")]).await?;
    click(stage, &steve, "goes to bed below a wall").await?;
    let end = ["gamerule minecraft:players_sleeping_percentage 100".to_owned(), "time set midnight".to_owned()];
    stage.step(&steve, "the rules are back", &end).await?;
    go_home(stage, steve).await
}

/// Cauldrons, composters and others that somebody fills and empties
pub async fn fills(stage: &Stage<'_>) -> Result<()> {
    let steve = enter(stage).await?;
    for (block, items) in [
        (
            "composter",
            vec![
                "pumpkin_pie",
                "pumpkin_pie",
                "pumpkin_pie",
                "pumpkin_pie",
                "pumpkin_pie",
                "pumpkin_pie",
                "pumpkin_pie",
                "stone",
            ],
        ),
        (
            "cauldron",
            vec![
                "potion[potion_contents=water]",
                "potion[potion_contents=water]",
                "glass_bottle",
                "water_bucket",
                "bucket",
            ],
        ),
        (
            "cauldron",
            vec!["lava_bucket", "bucket", "powder_snow_bucket", "bucket", "potion[potion_contents=swiftness]"],
        ),
        (
            "water_cauldron[level=3]",
            vec![
                "leather_boots[dyed_color=255]",
                "red_shulker_box",
                "white_banner[banner_patterns=[{pattern:\"creeper\",color:\"red\"}]]",
            ],
        ),
        ("respawn_anchor", vec!["glowstone", "glowstone", "glowstone", "glowstone"]),
        ("campfire[lit=false]", vec!["flint_and_steel", "beef", "potato", "cod", "chicken", "beef", "wooden_shovel"]),
        ("candle", vec!["candle", "candle", "candle", "flint_and_steel"]),
        ("cake", vec!["red_candle", "flint_and_steel"]),
        ("sea_pickle[waterlogged=true]", vec!["sea_pickle", "sea_pickle"]),
        ("turtle_egg", vec!["turtle_egg", "turtle_egg"]),
        ("decorated_pot", vec!["stick 3", "stone", "stick"]),
        ("chiseled_bookshelf[facing=north]", vec!["book", "stick"]),
        ("flower_pot", vec!["cactus", "poppy", "stick"]),
        (
            "lectern[facing=north]",
            vec!["written_book[written_book_content={title:\"T\",author:\"A\",pages:[\"one\",\"two\"]}]"],
        ),
        ("dirt", vec!["iron_shovel", "iron_hoe"]),
        // What grows out of grass is random
        ("sweet_berry_bush[age=0]", vec!["bone_meal"]),
        ("stripped_oak_log", vec!["iron_axe"]),
        ("exposed_copper", vec!["honeycomb", "iron_axe", "iron_axe"]),
        ("tnt", vec!["flint_and_steel"]),
    ] {
        stage.command(&put(0, 0, Z, block)).await?;
        if block.contains("waterlogged") {
            // The water flows for seven blocks
            sleep(Duration::from_millis(2500)).await;
        }
        stage.end_step(&steve, &format!("puts {block} for {}", items[0])).await?;
        for (count, item) in (1..).zip(items) {
            stage.step(&steve, &format!("takes {item} for {block}"), &[hold(item)]).await?;
            steve.hold(0).await?;
            steve.click_block(YARD, GROUND, Z).await?;
            if (block, count) == ("composter", 7) {
                // It is full, and ready a second later
                sleep(Duration::from_millis(1500)).await;
            }
            stage.end_step(&steve, &format!("uses {item} on {block}, the click {count}")).await?;
        }
        stage.step(&steve, &format!("empty hands for {block}"), &["clear Steve"]).await?;
        // It would explode
        if block != "respawn_anchor" {
            click(stage, &steve, &format!("clicks {block} without an item")).await?;
        }
        stage.step(&steve, &format!("takes {block} away"), &empty()).await?;
    }
    go_home(stage, steve).await
}

/// A brewing stand and a furnace with something in them, while a player looks into them and while nobody does
pub async fn brewing(stage: &Stage<'_>) -> Result<()> {
    let steve = enter(stage).await?;
    let item = |slot: &str, item: &str| format!("item replace block {} {slot} with minecraft:{item}", at(0, 0, Z));
    for (name, block, filling, time) in [
        (
            "a brewing stand",
            "brewing_stand",
            vec![
                item("container.0", "potion[potion_contents=water]"),
                item("container.2", "potion[potion_contents=awkward]"),
                item("container.4", "blaze_powder 2"),
                item("container.3", "nether_wart"),
            ],
            "{BrewTime:20s}",
        ),
        (
            "a furnace",
            "furnace[facing=north]",
            vec![item("container.1", "coal 2"), item("container.0", "raw_iron 1")],
            "{cooking_time_spent:190s}",
        ),
        (
            "a smoker",
            "smoker[facing=north]",
            vec![item("container.1", "stick 2"), item("container.0", "beef 2")],
            "{cooking_time_spent:90s}",
        ),
    ] {
        for is_open in [false, true] {
            let step = |what: &str| format!("{what} {name} that is {}", if is_open { "open" } else { "closed" });
            stage.step(&steve, &step("puts"), &[put(0, 0, Z, block)]).await?;
            if is_open {
                click(stage, &steve, &step("opens")).await?;
            }
            // Nothing burns yet, so both proxies see the same moment
            stage.command("tick freeze").await?;
            stage.step(&steve, &step("fills"), &filling).await?;
            stage.ticks(6).await?;
            stage.command(&format!("data merge block {} {time}", at(0, 0, Z))).await?;
            stage.ticks(30).await?;
            stage.end_step(&steve, &step("it is done in")).await?;
            if is_open {
                steve.close_container().await?;
            }
            stage.step(&steve, &step("takes away"), &empty()).await?;
            stage.command("tick unfreeze").await?;
        }
    }
    go_home(stage, steve).await
}

/// Things that react to whoever stands on them, walks through them or shoots at them
pub async fn touched(stage: &Stage<'_>) -> Result<()> {
    let steve = enter(stage).await?;
    for (name, blocks) in [
        ("a wooden plate", vec![put(0, 0, Z, "oak_pressure_plate")]),
        ("a stone plate", vec![put(0, 0, Z, "stone_pressure_plate")]),
        ("a golden plate", vec![put(0, 0, Z, "light_weighted_pressure_plate")]),
        ("a big dripleaf", vec![put(0, 0, Z, "big_dripleaf")]),
        (
            "a tripwire",
            vec![
                put(-1, 0, Z, "stone"),
                put(2, 0, Z, "stone"),
                put(0, 0, Z, "tripwire[attached=true,east=true,west=true]"),
            ],
        ),
        ("farmland", vec![put(0, -1, Z, "farmland")]),
        ("a target", vec![put(0, 0, Z, "target")]),
        ("a sculk sensor", vec![put(0, 0, Z, "sculk_sensor")]),
        ("powder snow", vec![put(0, 0, Z, "powder_snow")]),
        ("a cobweb", vec![put(0, 0, Z, "cobweb")]),
        ("honey", vec![put(0, 0, Z, "honey_block")]),
        ("berries", vec![put(0, 0, Z, "sweet_berry_bush[age=2]")]),
    ] {
        stage.step(&steve, &format!("puts {name}"), &blocks).await?;
        let anvil = format!("summon minecraft:armor_stand {}.5 {} {Z}.5", YARD, GROUND + 2);
        stage.command(&anvil).await?;
        // A dripleaf holds it for a second
        sleep(Duration::from_millis(1700)).await;
        stage.end_step(&steve, &format!("something falls on {name}")).await?;
        stage.command("kill @e[type=minecraft:armor_stand]").await?;
        sleep(Duration::from_millis(1700)).await;
        stage.end_step(&steve, &format!("nothing is on {name}")).await?;
        stage.step(&steve, &format!("takes {name} away"), &empty()).await?;
        stage.step(&steve, &format!("grass instead of {name}"), &[put(0, -1, Z, "grass_block")]).await?;
    }
    go_home(stage, steve).await
}
