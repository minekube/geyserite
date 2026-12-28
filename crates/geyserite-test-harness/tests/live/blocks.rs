//! Every state of every block, compared with the mappings

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use geyserite_test_harness::client::{Client, ClientState};
use nbtx::{NbtMap, Value};
use tokio::time::{sleep, Instant};

use crate::live::{Live, GROUND};
use crate::mappings::{self, Block};
use crate::nbt::describe;
use Seen::{Different, InChunk, Same};

type Position = (i32, i32, i32);

/// The server and the client have to work through thousands of blocks.
const PATIENCE: Duration = Duration::from_secs(20);
const VIEW_DISTANCE: i32 = 4;

/// What the client should see somewhere
struct Expected<'a> {
    at: Position,
    block: &'a Block,
    /// Some blocks do not replace the one that was there before
    instead: Option<&'a Block>,
}

/// Two chunks full of blocks, with air above each of them. So many different blocks are in a section
/// that it has no palette of its own.
fn crowd(index: usize) -> Position {
    const PER_CHUNK: usize = 16 * 16 * 80;
    let (chunk, index) = (index / PER_CHUNK, index % PER_CHUNK);
    ((chunk * 16 + index % 16) as i32, (index / 256 * 2) as i32, (index / 16 % 16) as i32)
}

/// Places every block, from a function.
fn place<'a>(blocks: impl IntoIterator<Item = (Position, &'a Block)>) -> String {
    let mut commands = String::new();
    for ((x, y, z), block) in blocks {
        writeln!(commands, "setblock ~{x} ~{y} ~{z} {block} strict").expect("a text can always grow");
    }
    commands
}

/// Fills whole chunks with air.
fn clear(chunks: &[(i32, i32)], lowest: i32) -> String {
    let mut commands = String::new();
    for (x, z) in chunks.iter().map(|(x, z)| (x * 16, z * 16)) {
        for y in (lowest..320).step_by(128) {
            let highest = (y + 127).min(319);
            writeln!(commands, "fill ~{x} {y} ~{z} ~{} {highest} ~{} minecraft:air strict", x + 15, z + 15)
                .expect("a text can always grow");
        }
    }
    commands
}

/// Two chunks have every block. The client gets them with the chunk, and then every block changes to
/// the next one.
pub async fn every_block(live: &Live) -> Result<()> {
    const X: i32 = 3008;
    let blocks = mappings::blocks()?;
    let next = |index: usize| &blocks[(index + 1) % blocks.len()];
    live.paper
        .add_functions(&[
            ("crowd".to_owned(), place(blocks.iter().enumerate().map(|(index, block)| (crowd(index), block)))),
            ("next_crowd".to_owned(), place((0..blocks.len()).map(|index| (crowd(index), next(index))))),
            ("clear_crowd".to_owned(), clear(&[(0, 0), (1, 0)], 0)),
        ])
        .await?;
    let run = |function: &str| format!("execute positioned {X} 0 0 run function live:{function}");
    live.command("tick freeze").await?;
    live.command(&format!("forceload add {X} 0 {} 15", X + 31)).await?;
    for function in ["clear_crowd", "crowd"] {
        live.command(&run(function)).await?;
    }
    // Also if something is wrong, as water, sand and items would fall down to where others play
    let seen = see_the_crowd(live, X, &blocks).await;
    live.command(&run("clear_crowd")).await?;
    live.command(&format!("forceload remove {X} 0 {} 15", X + 31)).await?;
    seen
}

async fn see_the_crowd(live: &Live, corner_x: i32, blocks: &[Block]) -> Result<()> {
    let next = |index: usize| &blocks[(index + 1) % blocks.len()];
    let at = |index: usize| {
        let (x, y, z) = crowd(index);
        (corner_x + x, y, z)
    };
    let run = |function: &str| format!("execute positioned {corner_x} 0 0 run function live:{function}");
    let steve = live.join_at("Steve", corner_x - 8, 8).await?;
    let all: Vec<_> =
        blocks.iter().enumerate().map(|(index, block)| Expected { at: at(index), block, instead: None }).collect();
    sees(&steve, "in the chunk", &all).await?;
    has_block_entities(&steve, "in the chunk", &all, From::Chunk).await?;

    live.command(&run("next_crowd")).await?;
    let all: Vec<_> = (0..blocks.len())
        .map(|index| Expected { at: at(index), block: next(index), instead: Some(&blocks[index]) })
        .collect();
    sees(&steve, "after all of them changed", &all).await?;
    has_block_entities(&steve, "after all of them changed", &all, From::Updates).await?;

    live.command(&run("clear_crowd")).await?;
    let air: Vec<_> =
        (0..blocks.len()).map(|index| Expected { at: at(index), block: &blocks[0], instead: None }).collect();
    sees(&steve, "after they are gone", &air).await?;
    steve.leave().await;
    Ok(())
}

/// A block that changes alone in its section comes in another packet. Afterwards the chunks have
/// sections with a few blocks, which come with a palette.
pub async fn every_block_alone(live: &Live) -> Result<()> {
    const X: i32 = 3208;
    const LOWEST: i32 = -48;
    let blocks = mappings::blocks()?;
    let around = -VIEW_DISTANCE..=VIEW_DISTANCE;
    let chunks: Vec<_> =
        around.clone().flat_map(|x| around.clone().map(move |z| (x, z))).filter(|it| *it != (0, 0)).collect();
    let sections: Vec<_> =
        (LOWEST..320).step_by(16).flat_map(|y| chunks.iter().map(move |(x, z)| (x * 16, y, z * 16))).collect();
    // From the lowest corner of the chunk the player is in
    let at = |index: usize| {
        let (round, (x, y, z)) = (index / sections.len(), sections[index % sections.len()]);
        let (dx, dz, dy) = (round % 4, round / 4 % 4, round / 16);
        (x + dx as i32 * 4 + 1, y + dy as i32 * 4 + 5, z + dz as i32 * 4 + 1)
    };
    let (corner_x, corner_z) = (X & !15, 0);
    let expected: Vec<_> = blocks
        .iter()
        .enumerate()
        .map(|(index, block)| {
            let (x, y, z) = at(index);
            Expected { at: (corner_x + x, y, corner_z + z), block, instead: Some(&blocks[0]) }
        })
        .collect();
    let mut functions = vec![("clear_alone".to_owned(), clear(&chunks, LOWEST))];
    for (round, blocks) in blocks.chunks(sections.len()).enumerate() {
        let placed = blocks.iter().enumerate().map(|(index, block)| (at(round * sections.len() + index), block));
        functions.push((format!("alone_{round}"), place(placed)));
    }
    live.paper.add_functions(&functions).await?;
    let run = |function: &str| format!("execute positioned {corner_x} 0 {corner_z} run function live:{function}");
    let area =
        format!("{} {} {} {}", X - 16 * VIEW_DISTANCE, -16 * VIEW_DISTANCE, X + 16 * VIEW_DISTANCE, 16 * VIEW_DISTANCE);
    live.command(&format!("forceload add {area}")).await?;
    let seen = see_each_alone(live, X, &chunks, &expected, sections.len()).await;
    live.command(&run("clear_alone")).await?;
    live.command(&format!("forceload remove {area}")).await?;
    seen
}

async fn see_each_alone(
    live: &Live,
    x: i32,
    chunks: &[(i32, i32)],
    expected: &[Expected<'_>],
    per_round: usize,
) -> Result<()> {
    let run = |function: &str| format!("execute positioned {} 0 0 run function live:{function}", x & !15);
    let steve = live.join_at("Steve", x, 8).await?;
    let corner = x >> 4;
    let everything = |state: &ClientState| chunks.iter().all(|(dx, dz)| state.chunks.contains_key(&(corner + dx, *dz)));
    steve.until("all chunks around them are there", everything).await?;
    live.command("tick freeze").await?;
    live.command(&run("clear_alone")).await?;
    let air: Vec<_> =
        expected.iter().filter_map(|it| Some(Expected { block: it.instead?, instead: None, ..*it })).collect();
    sees(&steve, "of an earlier run", &air).await?;
    for (round, expected) in expected.chunks(per_round).enumerate() {
        live.command(&run(&format!("alone_{round}"))).await?;
        sees(&steve, "that changed alone", expected).await?;
        has_block_entities(&steve, "that changed alone", expected, From::Updates).await?;
    }
    steve.leave().await;

    let alex = live.join_at("Alex", x, 8).await?;
    alex.until("all chunks around them are there", everything).await?;
    let expected: Vec<_> = expected.iter().map(|it| Expected { instead: None, ..*it }).collect();
    sees(&alex, "in chunks with a few of them", &expected).await?;
    has_block_entities(&alex, "in chunks with a few of them", &expected, From::Chunk).await?;
    alex.leave().await;
    Ok(())
}

/// Waits until all blocks are what the mappings say, with water where Java has it.
async fn sees(client: &Client, when: &str, all: &[Expected<'_>]) -> Result<()> {
    let ids = client.state().palette.as_ref().context("no blocks")?.ids();
    let id = |block: &str| ids.get(block).copied().with_context(|| format!("the client does not know {block}"));
    let (air, water) = (id("minecraft:air[]")?, id("minecraft:water[liquid_depth=0]")?);
    let wanted = all
        .iter()
        .map(|it| {
            // Bedrock does not need a moving piston, and it makes others flicker. A structure block
            // has the mode of its block entity, which the server keeps when only the state changes.
            let is_kept = |instead: &&Block| match &*it.block.id {
                "moving_piston" => true,
                "structure_block" => instead.id == "structure_block",
                _ => false,
            };
            let block = it.instead.filter(is_kept).unwrap_or(it.block);
            Ok([id(&block.bedrock)?, if block.has_water { water } else { air }])
        })
        .collect::<Result<Vec<_>>>()?;
    // The server leaves out the highest sections of a chunk when they are empty
    let layers = |state: &ClientState, (x, y, z): Position| {
        state.chunks.get(&(x >> 4, z >> 4)).map(|chunk| chunk.block(x, y, z).unwrap_or([air, air]))
    };
    let deadline = Instant::now() + PATIENCE;
    loop {
        let wrong: Vec<_> = {
            let state = client.state();
            let seen = all.iter().map(|it| layers(&state, it.at));
            seen.zip(&wanted)
                .enumerate()
                .filter(|(_, (seen, wanted))| *seen != Some(**wanted))
                .map(|(index, _)| index)
                .collect()
        };
        if wrong.is_empty() {
            return Ok(());
        }
        if Instant::now() > deadline {
            let state = client.state();
            let palette = state.palette.as_ref().context("no blocks")?;
            let describe =
                |[block, water]: [u32; 2]| format!("{} with {}", palette.describe(block), palette.name(water));
            // One of each block is enough
            let examples: BTreeMap<_, _> = wrong.iter().rev().map(|index| (&all[*index].block.id, *index)).collect();
            let mut text = format!("{} of {} blocks {when} are wrong, such as", wrong.len(), all.len());
            for index in examples.values().take(20) {
                let Expected { at: (x, y, z), block, .. } = all[*index];
                let seen = layers(&state, (x, y, z)).map_or("no chunk".to_owned(), describe);
                write!(text, "\n{block} at {x} {y} {z}: {seen} instead of {}", describe(wanted[*index]))?;
            }
            bail!(text);
        }
        sleep(Duration::from_millis(100)).await;
    }
}

#[derive(Clone, Copy, PartialEq)]
enum From {
    Chunk,
    Updates,
}

/// Waits until blocks have everything besides their state, as far as the state decides it.
async fn has_block_entities(client: &Client, when: &str, all: &[Expected<'_>], from: From) -> Result<()> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let mut wrong = wrong_block_entities(&client.state(), all, from);
        if wrong.is_empty() {
            return Ok(());
        }
        if Instant::now() > deadline {
            let count = wrong.len();
            wrong.truncate(20);
            let examples = wrong.join("\n");
            bail!("{count} of {} blocks {when} have the wrong block entity, such as\n{examples}", all.len());
        }
        sleep(Duration::from_millis(100)).await;
    }
}

fn wrong_block_entities(state: &ClientState, all: &[Expected<'_>], from: From) -> Vec<String> {
    let mut in_chunks = HashMap::<Position, Vec<&NbtMap>>::new();
    if from == From::Chunk {
        for tag in state.chunks.values().flat_map(|chunk| &chunk.block_entities) {
            if let (Some(x), Some(y), Some(z)) = (tag.get_int("x"), tag.get_int("y"), tag.get_int("z")) {
                in_chunks.entry((x, y, z)).or_default().push(tag);
            }
        }
    }
    let mut wrong = Vec::new();
    for Expected { at, block, .. } in all {
        if block.entity.as_deref() == Some("Vault") && from == From::Chunk {
            continue; // In a chunk, vaults say neither what nor where they are
        }
        let updated = state.block_entities.get(at).into_iter();
        let seen: Vec<_> = match from {
            // Paper leaves some out when a chunk has more than 750, and sends them after it
            From::Chunk => in_chunks.get(at).into_iter().flatten().copied().chain(updated).collect(),
            From::Updates => updated.collect(),
        };
        let wanted = tags_of(block, from);
        let is_right = seen.len() == wanted.len()
            && seen
                .iter()
                .zip(&wanted)
                .all(|(seen, wanted)| wanted.iter().all(|(key, value)| seen.get(key) == Some(value)));
        if !is_right {
            wrong.push(format!("{block}: {seen:?} instead of {wanted:?}"));
        }
    }
    wrong
}

type Tag = Vec<(&'static str, Value)>;

/// What the state of a block says about its block entities. Some only exist in Bedrock.
fn tags_of(block: &Block, from: From) -> Vec<Tag> {
    let string = |text: &str| Value::String(text.to_owned());
    let is = |name: &str| block.property(name) == Some("true");
    let mut tags = Vec::new();
    match block.class.as_deref() {
        Some("BedBlock") => {
            let color = color_of(&block.id).expect("a bed has a color");
            tags.push(vec![("id", string("Bed")), ("color", Value::Byte(color as i8))]);
        }
        Some("CauldronBlock") => tags.push(vec![("id", string("Cauldron")), ("PotionId", Value::Short(-1))]),
        Some("FlowerPotBlock") => tags.push(vec![("id", string("FlowerPot")), ("isMovable", Value::Byte(1))]),
        Some("LecternBlock") if is("has_book") => {
            tags.push(vec![("id", string("Lectern")), ("hasBook", Value::Byte(1))]);
        }
        Some("LecternBlock") => tags.push(vec![("id", string("Lectern"))]),
        Some("PistonBlock") => {
            let (state, progress) = if is("extended") { (2, 1.0) } else { (0, 0.0) };
            tags.push(vec![
                ("id", string("PistonArm")),
                ("State", Value::Byte(state)),
                ("NewState", Value::Byte(state)),
                ("Progress", Value::Float(progress)),
                ("LastProgress", Value::Float(progress)),
                ("Sticky", Value::Byte((block.id == "sticky_piston").into())),
            ]);
        }
        _ => {}
    }
    let Some(entity) = block.entity.as_deref() else {
        return tags;
    };
    // The server only tells about these when they change, or the block itself is enough to know them
    let is_updated = match entity {
        "Chest" | "TrappedChest" => block.property("type") != Some("single"),
        "ShulkerBox" | "Banner" | "Beacon" | "BrushableBlock" | "Campfire" | "Conduit" | "CopperGolemStatue"
        | "CreakingHeart" | "DecoratedPot" | "EndGateway" | "HangingSign" | "Jigsaw" | "MobSpawner" | "Shelf"
        | "Sign" | "Skull" | "StructureBlock" | "TestBlock" | "TestInstanceBlock" | "TrialSpawner" => true,
        _ => false,
    };
    if entity == "Vault" && from == From::Updates {
        tags.push(vec![("connected_particle_range", Value::Float(4.5))]);
    }
    if entity == "Vault" || entity == "Piston" || from == From::Updates && !is_updated {
        return tags;
    }
    let id = match entity {
        "EnchantingTable" => "EnchantTable",
        "Jigsaw" => "JigsawBlock",
        "PotentSulfur" => "PotentSulfurBlock",
        "TrappedChest" => "Chest",
        other => other,
    };
    let mut tag = vec![("id", string(id))];
    match entity {
        "Banner" => tag.push(("Base", Value::Int(15 - color_of(&block.id).expect("a banner has a color") as i32))),
        "Skull" => {
            if let Some(rotation) = block.property("rotation") {
                tag.push(("Rotation", Value::Float(rotation.parse::<f32>().expect("a number") * 22.5)));
            }
            if is("powered") {
                tag.push(("MouthMoving", Value::Byte(1)));
            }
        }
        "ShulkerBox" => {
            let sides = ["down", "up", "north", "south", "west", "east"];
            let side = sides.iter().position(|side| block.property("facing") == Some(side)).expect("a side");
            tag.push(("facing", Value::Byte(side as i8)));
        }
        "Chest" | "TrappedChest" if block.property("type") == Some("right") => tag.push(("pairlead", Value::Int(1))),
        "CopperGolemStatue" => {
            let poses = ["standing", "sitting", "running", "star"];
            let pose = poses.iter().position(|pose| block.property("copper_golem_pose") == Some(pose)).expect("a pose");
            tag.push(("Pose", Value::Int(pose as i32)));
        }
        _ => {}
    }
    tags.push(tag);
    tags
}

fn color_of(id: &str) -> Option<usize> {
    let colors = [
        "white",
        "orange",
        "magenta",
        "light_blue",
        "yellow",
        "lime",
        "pink",
        "gray",
        "light_gray",
        "cyan",
        "purple",
        "blue",
        "brown",
        "green",
        "red",
        "black",
    ];
    colors.iter().position(|color| {
        id.strip_prefix(color).is_some_and(|rest| ["_bed", "_banner", "_wall_banner"].contains(&rest))
    })
}

/// What the client gets of a block entity
enum Seen {
    Same(&'static str),
    /// The server only tells about it with the chunk.
    InChunk(&'static str),
    Different {
        placed: &'static str,
        in_chunk: &'static str,
    },
}

/// Blocks as commands name them, with what the client knows besides their state
const BLOCK_ENTITIES: &[(&str, Seen)] = &[
    (
        r#"oak_sign{front_text:{messages:["Hello",{"text":"red","color":"red","bold":true},{"translate":"block.minecraft.stone"},""],color:"blue",has_glowing_text:1b},is_waxed:1b}"#,
        Same(
            r#"{BackText:{IgnoreLighting:0b,SignTextColor:-16777216,Text:""},FrontText:{IgnoreLighting:1b,SignTextColor:-12827478,Text:"Hello\n§c§lred\nStone"},IsWaxed:1b,id:"Sign"}"#,
        ),
    ),
    (
        r#"oak_sign{front_text:{messages:["This line is much too long for a sign","","",""]},back_text:{messages:["","2","",""],color:"red"}}"#,
        Same(
            r#"{BackText:{IgnoreLighting:0b,SignTextColor:-5231066,Text:"\n2"},FrontText:{IgnoreLighting:0b,SignTextColor:-16777216,Text:"This line is much t"},IsWaxed:0b,id:"Sign"}"#,
        ),
    ),
    (
        r#"oak_wall_hanging_sign{back_text:{messages:["a","This is too long","c","d"]}}"#,
        Same(
            r#"{BackText:{IgnoreLighting:0b,SignTextColor:-16777216,Text:"a\nThis is too l\nc\nd"},FrontText:{IgnoreLighting:0b,SignTextColor:-16777216,Text:""},IsWaxed:0b,id:"HangingSign"}"#,
        ),
    ),
    (r#"chest[type=left,facing=north]"#, Same(r#"{id:"Chest",pairx:3407,pairz:4}"#)),
    (r#"chest[type=right,facing=east]"#, Same(r#"{id:"Chest",pairlead:1,pairx:3408,pairz:3}"#)),
    (r#"trapped_chest{CustomName:"Trap"}"#, InChunk(r#"{id:"Chest"}"#)),
    (r#"copper_chest[type=left,facing=west]"#, Same(r#"{id:"Chest",pairx:3412,pairz:3}"#)),
    (r#"ender_chest"#, InChunk(r#"{id:"EnderChest"}"#)),
    (r#"barrel"#, InChunk(r#"{id:"Barrel"}"#)),
    (
        r#"white_banner[rotation=3]{CustomName:"Flag",patterns:[{pattern:"minecraft:creeper",color:"red"},{pattern:"minecraft:bricks",color:"lime"}]}"#,
        Same(r#"{Base:15,CustomName:"Flag",Patterns:[{Color:1,Pattern:"cre"},{Color:10,Pattern:"bri"}],id:"Banner"}"#),
    ),
    (r#"red_wall_banner"#, Same(r#"{Base:1,id:"Banner"}"#)),
    (
        r#"white_banner{patterns:[{pattern:"minecraft:rhombus",color:"cyan"},{pattern:"minecraft:stripe_bottom",color:"light_gray"},{pattern:"minecraft:stripe_center",color:"gray"},{pattern:"minecraft:border",color:"light_gray"},{pattern:"minecraft:stripe_middle",color:"black"},{pattern:"minecraft:half_horizontal",color:"light_gray"},{pattern:"minecraft:circle",color:"light_gray"},{pattern:"minecraft:border",color:"black"}]}"#,
        Same(r#"{Base:15,Type:1,id:"Banner"}"#),
    ),
    (r#"skeleton_skull[rotation=5]"#, Same(r#"{Rotation:112.5f,id:"Skull"}"#)),
    (r#"wither_skeleton_wall_skull"#, Same(r#"{id:"Skull"}"#)),
    (r#"dragon_head[powered=true]"#, Same(r#"{MouthMoving:1b,Rotation:0f,id:"Skull"}"#)),
    (
        r#"player_head{profile:{name:"Notch",id:[I;110787060,1156138790,-1514210135,238594805],properties:[]}}"#,
        Same(r#"{Rotation:0f,id:"Skull"}"#),
    ),
    (
        r#"campfire{Items:[{Slot:0b,id:"minecraft:beef",count:1},{Slot:2b,id:"minecraft:cod",count:1}]}"#,
        Same(
            r#"{Item1:{Count:1b,Damage:0s,Name:"minecraft:beef"},Item3:{Count:1b,Damage:0s,Name:"minecraft:cod"},id:"Campfire"}"#,
        ),
    ),
    (r#"soul_campfire[lit=false]"#, Same(r#"{id:"Campfire"}"#)),
    (
        r#"lectern[has_book=true]{Book:{id:"minecraft:written_book",count:1,components:{"minecraft:written_book_content":{title:"T",author:"A",pages:["one","two","three"]}}},Page:1}"#,
        Different {
            placed: r#"{book:{Count:1b,Damage:0s,Name:"minecraft:writable_book"},hasBook:1b,id:"Lectern",page:0,totalPages:0}"#,
            in_chunk: r#"{book:{Count:1b,Damage:0s,Name:"minecraft:writable_book"},hasBook:1b,id:"Lectern",page:0,totalPages:0} and {id:"Lectern"}"#,
        },
    ),
    (r#"jukebox{RecordItem:{id:"minecraft:music_disc_cat",count:1}}"#, InChunk(r#"{id:"Jukebox"}"#)),
    (
        r#"decorated_pot{sherds:{back:{id:"minecraft:angler_pottery_sherd"},front:{id:"minecraft:heart_pottery_sherd"}}}"#,
        Same(
            r#"{id:"DecoratedPot",sherds:["minecraft:angler_pottery_sherd","minecraft:brick","minecraft:brick","minecraft:heart_pottery_sherd"]}"#,
        ),
    ),
    (
        r#"chiseled_bookshelf[slot_0_occupied=true]{Items:[{Slot:0b,id:"minecraft:book",count:1}]}"#,
        InChunk(r#"{id:"ChiseledBookshelf"}"#),
    ),
    (r#"suspicious_sand[dusted=2]{item:{id:"minecraft:diamond",count:1}}"#, Same(r#"{id:"BrushableBlock"}"#)),
    (r#"suspicious_gravel"#, Same(r#"{id:"BrushableBlock"}"#)),
    (
        r#"brewing_stand[has_bottle_0=true]{Items:[{Slot:0b,id:"minecraft:potion",count:1}],Fuel:5b}"#,
        InChunk(r#"{id:"BrewingStand"}"#),
    ),
    (
        r#"spawner{SpawnData:{entity:{id:"minecraft:zombified_piglin"}},Delay:33s,SpawnRange:7s}"#,
        Same(
            r#"{Delay:33s,DisplayEntityHeight:1.95f,DisplayEntityScale:1f,DisplayEntityWidth:0.6f,EntityIdentifier:"minecraft:zombified_piglin",MaxNearbyEntities:6s,MaxSpawnDelay:800s,MinSpawnDelay:200s,RequiredPlayerRange:16s,SpawnCount:4s,SpawnRange:7s,id:"MobSpawner",isMovable:1b}"#,
        ),
    ),
    (
        r#"spawner"#,
        Same(
            r#"{Delay:20s,MaxNearbyEntities:6s,MaxSpawnDelay:800s,MinSpawnDelay:200s,RequiredPlayerRange:16s,SpawnCount:4s,SpawnRange:4s,id:"MobSpawner",isMovable:1b}"#,
        ),
    ),
    (
        r#"trial_spawner{spawn_data:{entity:{id:"minecraft:slime",Size:3}}}"#,
        Same(r#"{id:"TrialSpawner",spawn_data:{TypeId:"minecraft:slime",Weight:3}}"#),
    ),
    (r#"trial_spawner"#, Same(r#"{id:"TrialSpawner"}"#)),
    (
        r#"vault{shared_data:{display_item:{id:"minecraft:diamond_sword",count:1,components:{"minecraft:damage":5}},connected_particles_range:6.0d}}"#,
        Different {
            placed: r#"{connected_particle_range:6f,connected_players:[],display_item:{Count:1b,Damage:0s,Name:"minecraft:diamond_sword",tag:{Damage:0}}}"#,
            in_chunk: r#""#,
        },
    ),
    (
        r#"vault"#,
        Different {
            placed: r#"{connected_particle_range:4.5f,connected_players:[],display_item:{Count:0b,Damage:0s,Name:"minecraft:air"}}"#,
            in_chunk: r#""#,
        },
    ),
    (
        r#"beacon{primary_effect:"minecraft:speed",secondary_effect:"minecraft:regeneration"}"#,
        Same(r#"{id:"Beacon",primary:0,secondary:0}"#),
    ),
    (r#"conduit"#, Same(r#"{id:"Conduit"}"#)),
    (r#"bell[attachment=ceiling]"#, InChunk(r#"{id:"Bell"}"#)),
    (r#"flower_pot"#, Same(r#"{id:"FlowerPot",isMovable:1b}"#)),
    (
        r#"potted_oak_sapling"#,
        Same(r#"{PlantBlock:{name:"minecraft:oak_sapling",states:{age_bit:1b}},id:"FlowerPot",isMovable:1b}"#),
    ),
    (r#"red_bed[part=head]"#, Same(r#"{color:14b,id:"Bed"}"#)),
    (r#"white_shulker_box[facing=east]"#, Same(r#"{facing:5b,id:"ShulkerBox"}"#)),
    (
        r#"shulker_box{CustomName:"Box",Items:[{Slot:0b,id:"minecraft:apple",count:1}]}"#,
        Same(r#"{facing:1b,id:"ShulkerBox"}"#),
    ),
    (
        r#"command_block[conditional=true]{Command:"say hi",auto:1b,CustomName:"Cmd",powered:0b,SuccessCount:2,TrackOutput:1b}"#,
        InChunk(r#"{id:"CommandBlock"}"#),
    ),
    (
        r#"structure_block[mode=save]{name:"minecraft:a",mode:"SAVE",posX:1,posY:2,posZ:3,sizeX:4,sizeY:5,sizeZ:6,rotation:"CLOCKWISE_90",mirror:"FRONT_BACK",integrity:0.5f,seed:9L}"#,
        Same(
            r#"{data:1,dataField:"",id:"StructureBlock",ignoreEntities:1b,integrity:0.5f,isPowered:0b,mirror:1b,rotation:1b,seed:9L,showBoundingBox:1b,structureName:"minecraft:a",xStructureOffset:-4,xStructureSize:4,yStructureOffset:2,yStructureSize:5,zStructureOffset:0,zStructureSize:6}"#,
        ),
    ),
    (
        r#"jigsaw{name:"minecraft:a",target:"minecraft:b",pool:"minecraft:c",final_state:"minecraft:stone",joint:"aligned"}"#,
        Same(
            r#"{final_state:"minecraft:stone",id:"JigsawBlock",joint:"aligned",name:"minecraft:a",target:"minecraft:b",target_pool:"minecraft:c"}"#,
        ),
    ),
    (r#"comparator[mode=subtract]"#, InChunk(r#"{id:"Comparator"}"#)),
    (r#"daylight_detector[inverted=true]"#, InChunk(r#"{id:"DaylightDetector"}"#)),
    (r#"furnace[lit=true]"#, InChunk(r#"{id:"Furnace"}"#)),
    (r#"hopper{CustomName:"Hop"}"#, InChunk(r#"{id:"Hopper"}"#)),
    (r#"end_gateway{Age:300L,exit_portal:[I;1,2,3]}"#, Same(r#"{Age:300,ExitPortal:[0,0,0],id:"EndGateway"}"#)),
    (r#"end_portal"#, InChunk(r#"{id:"EndPortal"}"#)),
    (r#"calibrated_sculk_sensor"#, InChunk(r#"{id:"CalibratedSculkSensor"}"#)),
    (r#"sculk_shrieker"#, InChunk(r#"{id:"SculkShrieker"}"#)),
    (r#"creaking_heart"#, Same(r#"{id:"CreakingHeart"}"#)),
    (r#"copper_golem_statue[copper_golem_pose=running]"#, Same(r#"{Pose:2,id:"CopperGolemStatue",isMovable:0b}"#)),
    (
        r#"oak_shelf{Items:[{Slot:1b,id:"minecraft:apple",count:3}]}"#,
        Same(
            r#"{Items:[{Count:0b,Damage:0s,Name:""},{Count:3b,Damage:0s,Name:"minecraft:apple"},{Count:0b,Damage:0s,Name:""}],id:"Shelf"}"#,
        ),
    ),
    (
        r#"piston[extended=true,facing=up]"#,
        Same(r#"{LastProgress:1f,NewState:2b,Progress:1f,State:2b,Sticky:0b,id:"PistonArm",isMovable:0b}"#),
    ),
    (
        r#"sticky_piston"#,
        Same(r#"{LastProgress:0f,NewState:0b,Progress:0f,State:0b,Sticky:1b,id:"PistonArm",isMovable:0b}"#),
    ),
    (r#"bee_nest[honey_level=5]{flower_pos:[I;1,2,3]}"#, InChunk(r#"{id:"Beehive"}"#)),
    (r#"enchanting_table{CustomName:"Magic"}"#, InChunk(r#"{id:"EnchantTable"}"#)),
    (r#"crafter[crafting=true]"#, InChunk(r#"{id:"Crafter"}"#)),
    (r#"cauldron"#, Same(r#"{Items:[],PotionId:-1s,PotionType:-1s,id:"Cauldron",isMovable:0b}"#)),
    (r#"water_cauldron[level=2]"#, Same(r#"{Items:[],PotionId:-1s,PotionType:-1s,id:"Cauldron",isMovable:0b}"#)),
    (r#"potent_sulfur"#, InChunk(r#"{id:"PotentSulfurBlock"}"#)),
    (r#"test_block[mode=fail]{mode:"fail",message:"no"}"#, Same(r#"{id:"TestBlock"}"#)),
    (r#"test_instance_block"#, Same(r#"{id:"TestInstanceBlock"}"#)),
];

/// Everything blocks have besides their state. Steve sees how they are placed, and Alex gets them
/// with the chunk.
pub async fn block_entities(live: &Live) -> Result<()> {
    const X: i32 = 3400;
    let at = |index: usize| (X + index as i32 % 16 * 2, GROUND, 4 + index as i32 / 16 * 2);
    let chunk_of = |(x, _, z): Position| (x >> 4, z >> 4);
    let has_chunks =
        |state: &ClientState| (0..=BLOCK_ENTITIES.len()).all(|index| state.chunks.contains_key(&chunk_of(at(index))));
    let steve = live.join_at("Steve", X, 0).await?;
    steve.until("the chunks are there", has_chunks).await?;
    live.command("tick freeze").await?;
    live.command(&format!("forceload add {X} 0 {} 40", X + 40)).await?;
    let clear = format!("fill {X} {GROUND} 0 {} {GROUND} 40 minecraft:air strict", X + 40);
    live.command(&clear).await?;
    // What changes back within a tick is no change
    let is_clear = |state: &ClientState| {
        (0..=BLOCK_ENTITIES.len()).map(at).all(|(x, y, z)| state.block(x, y, z) == Some("minecraft:air"))
    };
    steve.until("nothing is left of an earlier run", is_clear).await?;
    for (index, (block, _)) in BLOCK_ENTITIES.iter().enumerate() {
        let (x, y, z) = at(index);
        // What hangs somewhere falls down when a neighbor changes
        let answer = live.command(&format!("setblock {x} {y} {z} minecraft:{block} strict")).await?;
        ensure!(answer.contains("Changed the block"), "{block}: {answer}");
    }
    let done = BLOCK_ENTITIES.len();
    let (x, y, z) = at(done);
    live.command(&format!("setblock {x} {y} {z} minecraft:stone strict")).await?;
    steve.until("everything is placed", |state| state.block(x, y, z) == Some("minecraft:stone")).await?;
    let alex = live.join_at("Alex", X, 0).await?;
    alex.until("the chunks are there", has_chunks).await?;
    let mut wrong = Vec::new();
    for (index, (block, wanted)) in BLOCK_ENTITIES.iter().enumerate() {
        let position = at(index);
        let placed =
            steve.state().block_entities.get(&position).map_or("nothing".to_owned(), |tag| describe(tag.as_map()));
        let in_chunk: Vec<_> = {
            let state = alex.state();
            let chunk = state.chunks.get(&chunk_of(position)).context("no chunk")?;
            let is_here = |tag: &&NbtMap| {
                (tag.get_int("x"), tag.get_int("y"), tag.get_int("z"))
                    == (Some(position.0), Some(position.1), Some(position.2))
            };
            chunk.block_entities.iter().filter(is_here).map(|tag| describe(tag.as_map())).collect()
        };
        let in_chunk = in_chunk.join(" and ");
        let wanted = match *wanted {
            Same(tag) => (tag, tag),
            InChunk(tag) => ("nothing", tag),
            Different { placed, in_chunk } => (placed, in_chunk),
        };
        if (&*placed, &*in_chunk) != wanted {
            wrong.push(format!(
                "{block} should be placed with {} and have {} in the chunk, but not {placed} and {in_chunk}",
                wanted.0, wanted.1
            ));
        }
    }
    // Spawners and portals would get in the way of others who play here
    live.command(&clear).await?;
    live.command(&format!("forceload remove {X} 0 {} 40", X + 40)).await?;
    ensure!(wrong.is_empty(), "{}", wrong.join("\n"));
    steve.leave().await;
    alex.leave().await;
    Ok(())
}
