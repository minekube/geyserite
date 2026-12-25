use anyhow::Result;

use crate::stage::{Stage, GROUND};

/// Everything a client gets until it stands in the world
pub async fn join(stage: &Stage<'_>) -> Result<()> {
    // Nobody is new to the server when they are recorded
    let steve = stage.join_over(stage.elsewhere, "Steve").await?;
    stage.leave(steve).await?;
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
    // About 175 x 175 states
    for x in (0..=360).step_by(120) {
        for z in (0..=360).step_by(120) {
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
        r#"decorated_pot{sherds:["minecraft:angler_pottery_sherd","minecraft:brick","minecraft:heart_pottery_sherd","minecraft:brick"]}"#,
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
