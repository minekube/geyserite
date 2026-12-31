use anyhow::Result;

use crate::stage::{Stage, GROUND};

/// Everything a client gets until it stands in the world
pub async fn join(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.join("Steve").await?;
    stage.leave(steve).await
}

/// Plants do not grow and nothing falls while two players look one after the other.
pub async fn freeze(stage: &Stage<'_>) -> Result<()> {
    stage.command("tick freeze").await?;
    Ok(())
}

/// A dimension of the game shows every state of every block, in rows with a block of air between them.
pub async fn every_block(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    // About 175 x 175 states, so all chunks from 0 to 21. The server must not create (-2, -3): that is where
    // this dimension has its ender dragon, and Paper 26.4.1 crashes when a new chunk has one.
    for x in [120, 248] {
        for z in [136, 264] {
            stage.visit(&steve, &format!("the blocks around {x} {z}"), "compare:blocks", (x, 72, z)).await?;
        }
    }
    stage.leave(steve).await
}

const SHOW: i32 = 1000;

pub async fn build_block_entities(stage: &Stage<'_>) -> Result<()> {
    freeze(stage).await?;
    stage.command(&format!("forceload add {SHOW} 0 {} 40", SHOW + 60)).await?;
    // Of an earlier run
    stage.command(&format!("fill {SHOW} {GROUND} 0 {} {} 40 minecraft:air strict", SHOW + 60, GROUND + 1)).await?;
    stage.command("kill @e[type=!minecraft:player]").await?;
    let blocks = [
        r#"oak_sign{front_text:{messages:["Hello",{"text":"red","color":"red","bold":true},{"translate":"block.minecraft.stone"},""],color:"blue",has_glowing_text:1b},is_waxed:1b}"#,
        r#"oak_wall_hanging_sign{back_text:{messages:["a","b","c","d"]}}"#,
        r#"chest[type=left]"#,
        r#"chest[type=right]"#,
        r#"trapped_chest{CustomName:"Trap"}"#,
        r#"ender_chest"#,
        r#"barrel"#,
        r#"white_banner[rotation=3]{patterns:[{pattern:"minecraft:creeper",color:"red"},{pattern:"minecraft:bricks",color:"lime"}]}"#,
        r#"red_wall_banner"#,
        r#"white_banner{patterns:[{pattern:"minecraft:rhombus",color:"cyan"},{pattern:"minecraft:stripe_bottom",color:"light_gray"},{pattern:"minecraft:stripe_center",color:"gray"},{pattern:"minecraft:border",color:"light_gray"},{pattern:"minecraft:stripe_middle",color:"black"},{pattern:"minecraft:half_horizontal",color:"light_gray"},{pattern:"minecraft:circle",color:"light_gray"},{pattern:"minecraft:border",color:"black"}]}"#,
        r#"skeleton_skull[rotation=5]"#,
        r#"wither_skeleton_wall_skull"#,
        r#"dragon_head[powered=true]"#,
        r#"player_head"#,
        r#"player_head{profile:{name:"Notch",id:[I;110787060,1156138790,-1514210135,238594805],properties:[]}}"#,
        r#"campfire{Items:[{Slot:0b,id:"minecraft:beef",count:1},{Slot:2b,id:"minecraft:cod",count:1}]}"#,
        r#"soul_campfire[lit=false]"#,
        r#"lectern[has_book=true]{Book:{id:"minecraft:written_book",count:1,components:{"minecraft:written_book_content":{title:"T",author:"A",pages:["one","two","three"]}}},Page:1}"#,
        r#"jukebox{RecordItem:{id:"minecraft:music_disc_cat",count:1}}"#,
        r#"decorated_pot{sherds:{back:"minecraft:angler_pottery_sherd",right:"minecraft:heart_pottery_sherd"}}"#,
        r#"chiseled_bookshelf[slot_0_occupied=true]{Items:[{Slot:0b,id:"minecraft:book",count:1}]}"#,
        r#"suspicious_sand[dusted=2]{item:{id:"minecraft:diamond",count:1}}"#,
        r#"suspicious_gravel"#,
        r#"brewing_stand[has_bottle_0=true]{Items:[{Slot:0b,id:"minecraft:potion",count:1}],Fuel:5b}"#,
        r#"spawner{SpawnData:{entity:{id:"minecraft:pig"}},RequiredPlayerRange:0s}"#,
        r#"spawner"#,
        r#"trial_spawner"#,
        r#"vault"#,
        r#"beacon"#,
        r#"conduit"#,
        r#"bell[attachment=ceiling]"#,
        r#"flower_pot"#,
        r#"potted_oak_sapling"#,
        r#"potted_cactus"#,
        r#"red_bed[part=head]"#,
        r#"blue_bed[part=foot]"#,
        r#"white_shulker_box[facing=east]"#,
        r#"shulker_box{CustomName:"Box"}"#,
        r#"command_block[conditional=true]{Command:"say hi",auto:1b,CustomName:"Cmd"}"#,
        r#"structure_block[mode=save]{name:"minecraft:a",mode:"SAVE",posX:1,posY:2,posZ:3,sizeX:4,sizeY:5,sizeZ:6}"#,
        r#"jigsaw"#,
        r#"comparator[mode=subtract]"#,
        r#"daylight_detector[inverted=true]"#,
        r#"furnace[lit=true]"#,
        r#"hopper{CustomName:"Hop"}"#,
        r#"dispenser[triggered=true]"#,
        r#"end_gateway"#,
        r#"end_portal"#,
        r#"nether_portal"#,
        r#"calibrated_sculk_sensor"#,
        r#"sculk_shrieker"#,
        r#"creaking_heart"#,
        r#"copper_golem_statue"#,
        r#"oak_shelf{Items:[{Slot:1b,id:"minecraft:apple",count:3}]}"#,
        r#"moving_piston"#,
        r#"piston[extended=true,facing=up]"#,
        r#"bee_nest[honey_level=5]"#,
        r#"enchanting_table"#,
        r#"crafter[crafting=true]"#,
        r#"note_block[note=5]"#,
        r#"test_block"#,
        r#"test_instance_block"#,
    ];
    for (index, block) in (0..).zip(blocks) {
        let (x, z) = (SHOW + 3 * (index % 16), 4 + 4 * (index / 16));
        // What hangs somewhere falls down when a neighbor changes
        let answer = stage.command(&format!("setblock {x} {GROUND} {z} minecraft:{block} strict")).await?;
        anyhow::ensure!(answer.contains("Changed the block"), "{block}: {answer}");
    }
    stage.command(&format!("forceload remove {SHOW} 0 {} 40", SHOW + 60)).await?;
    Ok(())
}

pub async fn block_entities(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    stage.visit(&steve, "the blocks with more than a state", "minecraft:overworld", (SHOW + 20, GROUND, 0)).await?;
    stage.leave(steve).await
}

/// The place where blocks do something
const YARD: i32 = 400;

/// What a player hears and sees of blocks that they or the server change
pub async fn actions(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", YARD, -1).await?;
    // The lava at the end reaches them
    stage.protect(&steve).await?;
    // Of an earlier run
    stage.command(&format!("fill {} {GROUND} -6 {} {} 6 minecraft:air strict", YARD - 6, YARD + 6, GROUND + 4)).await?;
    stage.end_step(&steve, "an empty yard").await?;

    for (block, item) in [
        ("lever[face=floor]", ""),
        ("stone_button[face=floor]", ""),
        ("oak_button[face=floor]", ""),
        ("oak_door", ""),
        ("cherry_door", ""),
        ("copper_door", ""),
        ("oak_trapdoor", ""),
        ("bamboo_trapdoor", ""),
        ("copper_trapdoor", ""),
        ("oak_fence_gate", ""),
        ("crimson_fence_gate", ""),
        ("repeater", ""),
        ("comparator", ""),
        ("daylight_detector", ""),
        ("note_block", ""),
        ("bell[attachment=floor]", ""),
        ("cake", ""),
        ("composter", "wheat_seeds 3"),
        ("composter[level=8]", ""),
        ("cauldron", "water_bucket"),
        ("water_cauldron[level=3]", "bucket"),
        ("water_cauldron[level=3]", "glass_bottle"),
        ("lava_cauldron", "bucket"),
        ("jukebox", "music_disc_cat"),
        ("campfire", "beef"),
        ("campfire[lit=false]", "flint_and_steel"),
        ("candle", "flint_and_steel"),
        ("oak_log", "iron_axe"),
        ("grass_block", "iron_shovel"),
        ("grass_block", "iron_hoe"),
        ("copper_block", "honeycomb"),
        ("waxed_copper_block", "iron_axe"),
        ("respawn_anchor", "glowstone"),
        ("flower_pot", "poppy"),
        ("chiseled_bookshelf", "book"),
        ("lectern", "writable_book"),
        ("beehive[honey_level=5]", "shears"),
        ("pumpkin", "shears"),
        ("end_portal_frame", "ender_eye"),
        ("sweet_berry_bush[age=3]", ""),
        ("decorated_pot", "stick"),
        ("oak_sign", "red_dye"),
        ("sweet_berry_bush[age=0]", "bone_meal"),
        ("tnt", ""),
        ("vault", ""),
    ] {
        // Far enough that they do not pick up what falls out
        let (x, z) = (YARD, 3);
        stage.command("clear Steve").await?;
        if !item.is_empty() {
            stage.command(&format!("item replace entity Steve hotbar.0 with minecraft:{item}")).await?;
        }
        stage.command(&format!("setblock {x} {GROUND} {z} minecraft:{block}")).await?;
        stage.end_step(&steve, &format!("puts {block} for {item}")).await?;
        steve.hold(0).await?;
        steve.click_block(x, GROUND, z).await?;
        stage.end_step(&steve, &format!("clicks {block} with {item}")).await?;
        let destroy = [
            format!("setblock {x} {GROUND} {z} minecraft:air destroy"),
            format!("fill {} {GROUND} -6 {} {} 6 minecraft:air strict", YARD - 6, YARD + 6, GROUND + 4),
        ];
        for command in &destroy {
            stage.command(command).await?;
        }
        // How many things fell down is random
        stage.paper.run("kill @e[type=!minecraft:player]").await?;
        stage.end_step(&steve, &format!("breaks {block} after {item}")).await?;
    }

    let at = |x: i32, y: i32, z: i32| format!("{} {} {}", YARD + x, GROUND + y, z);
    for (name, commands) in [
        ("a piston", vec![
            format!("setblock {} minecraft:piston[facing=up]", at(1, 0, 3)),
            format!("setblock {} minecraft:stone", at(1, 1, 3)),
            format!("setblock {} minecraft:redstone_block", at(2, 0, 3)),
        ]),
        ("no power", vec![format!("setblock {} minecraft:air", at(2, 0, 3))]),
        ("a sticky piston", vec![
            format!("setblock {} minecraft:sticky_piston[facing=north]", at(-1, 0, 3)),
            format!("setblock {} minecraft:slime_block", at(-1, 0, 2)),
            format!("setblock {} minecraft:redstone_block", at(-2, 0, 3)),
        ]),
        ("no power for it", vec![format!("setblock {} minecraft:air", at(-2, 0, 3))]),
        ("a dispenser", vec![
            format!("setblock {} minecraft:dispenser[facing=up]{{Items:[{{Slot:0b,id:\"minecraft:armor_stand\",count:1}}]}}", at(4, 0, 3)),
            format!("setblock {} minecraft:redstone_block", at(5, 0, 3)),
        ]),
        ("a dropper without items", vec![
            format!("setblock {} minecraft:dropper[facing=up]", at(-4, 0, 3)),
            format!("setblock {} minecraft:redstone_block", at(-5, 0, 3)),
        ]),
        ("a redstone lamp", vec![
            format!("setblock {} minecraft:redstone_lamp", at(3, 0, -3)),
            format!("setblock {} minecraft:redstone_block", at(3, 1, -3)),
        ]),
        ("water on lava", vec![
            format!("setblock {} minecraft:lava", at(-3, 0, -3)),
            format!("setblock {} minecraft:water", at(-3, 1, -3)),
        ]),
        ("no water", vec![format!("fill {} {} minecraft:air strict", at(-6, 0, -6), at(-1, 4, -1))]),
        ("a wet sponge", vec![
            format!("setblock {} minecraft:water", at(-3, 0, -3)),
            format!("setblock {} minecraft:sponge", at(-3, 0, -4)),
        ]),
        ("an anvil that falls", vec![format!("setblock {} minecraft:anvil", at(3, 3, 5))]),
        ("many blocks at once", vec![format!("fill {} {} minecraft:glass", at(-6, 3, -6), at(6, 4, -2))]),
    ] {
        stage.step(&steve, name, &commands).await?;
    }
    // So that a block event that comes later is part of it
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    stage.end_step(&steve, "nothing goes on").await?;

    stage.command("item replace entity Steve hotbar.0 with minecraft:oak_planks 3").await?;
    stage.command("item replace entity Steve hotbar.1 with minecraft:torch 3").await?;
    stage.command("item replace entity Steve hotbar.2 with minecraft:lava_bucket").await?;
    stage.end_step(&steve, "gets blocks").await?;
    for (slot, what) in [(0, "planks"), (1, "a torch")] {
        steve.hold(slot).await?;
        // So near that they always get back what they break
        steve.click_block(YARD + i32::from(slot) - 1, GROUND - 1, 0).await?;
        stage.end_step(&steve, &format!("places {what}")).await?;
    }
    steve.break_block(YARD - 1, GROUND, 0, 70);
    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    stage.end_step(&steve, "breaks the planks").await?;
    // Last, so that it does not reach them
    steve.hold(2).await?;
    steve.click_block(YARD + 1, GROUND - 1, 2).await?;
    stage.end_step(&steve, "places lava").await?;
    stage.command(&format!("fill {} {GROUND} -6 {} {} 6 minecraft:air strict", YARD - 6, YARD + 6, GROUND + 4)).await?;
    stage.command("kill @e[type=!minecraft:player]").await?;
    stage.leave(steve).await
}

/// Other worlds with their own sky, biomes and height
pub async fn dimensions(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    // Nobody falls or stands in a wall
    stage.step(&steve, "a spectator", &["gamemode spectator Steve"]).await?;
    stage.visit(&steve, "the nether", "minecraft:the_nether", (100, 70, 100)).await?;
    stage.visit(&steve, "farther in the nether", "minecraft:the_nether", (700, 70, -300)).await?;
    stage.visit(&steve, "the end", "minecraft:the_end", (100, 70, 0)).await?;
    stage.visit(&steve, "the outer end", "minecraft:the_end", (1500, 70, 0)).await?;
    stage.visit(&steve, "back in the overworld", "minecraft:overworld", (0, GROUND, 0)).await?;
    stage.leave(steve).await
}
