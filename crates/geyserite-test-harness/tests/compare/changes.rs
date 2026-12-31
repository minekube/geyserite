//! What entities look like is in `entities`. This is about what happens to them while somebody sees it.

use std::time::Duration;

use anyhow::{ensure, Context, Result};
use geyserite_test_harness::client::Client;
use tokio::time::sleep;

use crate::stage::{Stage, DYING, GROUND};

const YARD: i32 = 5000;
/// The one that changes
const IT: &str = "@e[tag=it,limit=1]";

/// The kind of an entity, what it has at first, and what changes then, one after the other: either data
/// or commands, a line for each, with `$` for the entity. All random things have to be chosen here,
/// because every proxy gets an entity of its own.
type Life = (&'static str, &'static str, &'static [&'static str]);

/// Goes to a yard that looks the same for both proxies, whatever happened there before.
async fn arrive(stage: &Stage<'_>) -> Result<Client> {
    stage.keep(YARD).await?;
    clear(stage).await?;
    let steve = stage.arrive("Steve", YARD, 0).await?;
    stage.paper.run("gamerule minecraft:mob_griefing false").await?;
    clear(stage).await?;
    stage.end_step(&steve, "nothing").await?;
    Ok(steve)
}

async fn clear(stage: &Stage<'_>) -> Result<()> {
    // Twice, because some leave an item. How many it hits is random, so it doesn't belong to the answers.
    for _ in 0..2 {
        stage.paper.run("kill @e[type=!minecraft:player]").await?;
        sleep(DYING).await;
    }
    let (low, high) = (YARD - 20, YARD + 20);
    stage.paper.run(&format!("fill {low} {} -20 {high} {} 20 minecraft:air", GROUND, GROUND + 9)).await?;
    // Horses would eat grass now and then
    stage.paper.run(&format!("fill {low} {} -20 {high} {} 20 minecraft:dirt", GROUND - 3, GROUND - 1)).await?;
    Ok(())
}

async fn live(stage: &Stage<'_>, lives: &[Life]) -> Result<()> {
    let steve = arrive(stage).await?;
    for (index, (kind, data, changes)) in lives.iter().enumerate() {
        let x = YARD - 3 + index as i32 % 6;
        let mut y = GROUND;
        if *kind == "painting" {
            // It falls off without a wall behind all of it
            y += 2;
            let wall = format!("fill {} {GROUND} 3 {} {} 3 minecraft:stone", x - 4, x + 4, GROUND + 6);
            stage.paper.run(&wall).await?;
        }
        let answer = stage
            .command(&format!("summon minecraft:{kind} {x}.5 {y} 4.5 {{NoAI:1b,Silent:1b,PersistenceRequired:1b,Tags:[\"it\"],{data}}}"))
            .await?;
        ensure!(answer.contains("Summoned"), "{kind}: {answer}");
        stage.end_step(&steve, &format!("{kind} {data}")).await?;
        for change in *changes {
            let commands: Vec<String> = if change.starts_with('{') {
                vec![format!("data merge entity {IT} {change}")]
            } else {
                change.lines().map(|line| line.trim().replace('$', IT)).collect()
            };
            stage.step(&steve, &format!("{kind} {change}"), &commands).await?;
        }
        clear(stage).await?;
        stage.end_step(&steve, &format!("{kind} is gone")).await?;
    }
    stage.leave(steve).await
}

/// Bedrock has no entity for them, but a block
pub async fn frames(stage: &Stage<'_>) -> Result<()> {
    const CHANGES: &[&str] = &[
        "{Item:{id:\"minecraft:diamond_sword\",count:1}}",
        "{ItemRotation:3b}",
        "{Item:{id:\"minecraft:player_head\",count:1}}",
        "{Invisible:1b}",
        "{Invisible:0b}",
        "item replace entity $ contents with minecraft:air",
        "{Item:{id:\"minecraft:filled_map\",count:1,components:{\"minecraft:map_id\":1}},ItemRotation:1b}",
        "execute as $ at @s run tp @s ~ ~1 ~",
        "{Item:{id:\"minecraft:apple\",count:1}}",
    ];
    let facings = [
        "Facing:0b,Fixed:1b",
        "Facing:1b,Fixed:1b",
        "Facing:2b,Fixed:1b",
        "Facing:3b,Fixed:1b",
        "Facing:4b,Fixed:1b",
        "Facing:5b,Fixed:1b",
    ];
    let lives: Vec<Life> = ["item_frame", "glow_item_frame"]
        .iter()
        .flat_map(|kind| facings.iter().map(|facing| (*kind, *facing, CHANGES)))
        .collect();
    live(stage, &lives).await
}

/// Texts and the stands that servers use for them
pub async fn texts(stage: &Stage<'_>) -> Result<()> {
    live(stage, &[
        ("text_display", "text:\"one\"", &[
            "{text:\"one\\ntwo\\nthree\"}", "{text:\"one\"}", "{text:\"\"}", "{text:{\"text\":\"red\",\"color\":\"red\"}}",
            "{billboard:\"center\"}", "{billboard:\"vertical\"}", "{billboard:\"horizontal\"}", "{billboard:\"fixed\"}",
            "{transformation:{translation:[0f,1f,0f],scale:[2f,2f,2f],left_rotation:[0f,0f,0f,1f],right_rotation:[0f,0f,0f,1f]}}",
            "{transformation:{translation:[0f,0f,0f],scale:[1f,1f,1f],left_rotation:[0f,0f,0f,0f],right_rotation:[0f,0f,0f,1f]}}",
            "{transformation:{translation:[0f,0f,0f],scale:[0f,0f,0f],left_rotation:[0f,0f,0f,1f],right_rotation:[0f,0f,0f,1f]}}",
            "{transformation:{translation:[0f,0f,0f],scale:[1f,1f,1f],left_rotation:[0f,0.7071f,0f,0.7071f],right_rotation:[0f,0f,0f,1f]}}",
            "{background:1090453504}", "{default_background:1b}", "{text_opacity:20b}", "{see_through:1b}", "{shadow:1b}", "{line_width:20,text:\"a text that is too long\"}",
            "{CustomName:\"a name\",CustomNameVisible:1b}",
            "execute as $ at @s run tp @s ~1 ~1 ~ 90 0",
        ]),
        ("text_display", "text:\"rides\"", &[
            "summon minecraft:armor_stand 5002.5 -60 6.5 {Tags:[\"mount\"]}\nride $ mount @e[tag=mount,limit=1]",
            "{text:\"two\\nlines\"}",
            "ride $ dismount\nkill @e[tag=mount]",
            "summon minecraft:pig 5000.5 -60 6.5 {NoAI:1b,Silent:1b,Tags:[\"pig\"]}\nride $ mount @e[tag=pig,limit=1]",
            "execute as @e[tag=pig] at @s run tp @s ~1 ~ ~",
            "kill @e[tag=pig]",
        ]),
        ("armor_stand", "CustomName:\"A line\"", &[
            "{CustomNameVisible:1b}", "{Invisible:1b}", "{Marker:1b}", "{Small:1b}", "{CustomName:\"Another\"}", "{Small:0b}",
            "{Marker:0b}", "{Invisible:0b}", "{CustomNameVisible:0b}", "data remove entity $ CustomName",
        ]),
        ("armor_stand", "Small:1b", &[
            "{Marker:1b}", "{CustomNameVisible:1b}", "{CustomName:\"Late\"}", "{Invisible:1b}", "{CustomName:\"\"}", "{CustomName:\"Late\"}",
            "item replace entity $ armor.head with minecraft:diamond_block", "{Invisible:0b}", "item replace entity $ armor.head with minecraft:air",
            "{ShowArms:1b}", "{NoBasePlate:1b}", "{Pose:{Head:[10f,20f,30f],LeftArm:[0f,90f,0f]}}", "execute as $ at @s run tp @s ~1 ~1 ~ 90 0",
        ]),
        ("interaction", "width:1f,height:2f", &["{width:3f}", "{height:1f}", "{response:1b}", "{CustomName:\"Click\",CustomNameVisible:1b}"]),
        ("cow", "CustomName:\"Bessie\"", &["{CustomNameVisible:1b}", "{CustomName:{\"text\":\"Red\",\"color\":\"red\"}}", "data remove entity $ CustomName"]),
    ])
    .await
}

/// Changes of the data, that entities show at once
pub async fn mobs(stage: &Stage<'_>) -> Result<()> {
    live(stage, &[
        ("wolf", "variant:\"minecraft:pale\"", &[
            "{Owner:[I;1,2,3,4]}", "{Sitting:1b}", "{CollarColor:5b}", "{Sitting:0b}", "{Health:4f}", "data remove entity $ Owner",
            "{equipment:{body:{id:\"minecraft:wolf_armor\",count:1}}}", "{variant:\"minecraft:woods\"}", "{Age:-24000}", "{Age:0}",
        ]),
        ("cat", "variant:\"minecraft:red\"", &["{Owner:[I;1,2,3,4]}", "{Sitting:1b}", "{CollarColor:2b}", "{variant:\"minecraft:black\"}", "{Sitting:0b}", "{Age:-24000}"]),
        ("sheep", "Color:0b", &["{Sheared:1b}", "{Color:4b}", "{Sheared:0b}", "{CustomName:\"jeb_\"}", "{Age:-24000}", "{Age:0}"]),
        ("cow", "variant:\"minecraft:temperate\"", &[
            "{variant:\"minecraft:cold\"}", "{Age:-24000}", "attribute $ minecraft:scale base set 2", "{Age:0}", "attribute $ minecraft:scale base set 0.5",
            "attribute $ minecraft:scale base reset", "effect give $ minecraft:invisibility 100", "effect clear $", "effect give $ minecraft:glowing 100",
            "effect clear $", "effect give $ minecraft:speed 100", "effect clear $", "damage $ 2 minecraft:generic", "damage $ 1 minecraft:on_fire",
            "{HasVisualFire:1b}", "{HasVisualFire:0b}", "{TicksFrozen:200}", "execute as $ at @s run tp @s ~1 ~ ~ 90 20", "rotate $ 180 0",
            "damage $ 100 minecraft:generic",
        ]),
        ("armadillo", "state:\"idle\"", &["{state:\"rolling\"}", "{state:\"scared\"}", "{state:\"unrolling\"}", "{state:\"idle\"}"]),
        ("camel", "Tame:1b", &["{LastPoseTick:-1L}", "{LastPoseTick:1L}", "{equipment:{saddle:{id:\"minecraft:saddle\",count:1}}}", "{Age:-24000}", "{Age:0}"]),
        ("shulker", "Color:16b,Peek:0b,AttachFace:0b", &["{Peek:30b}", "{Peek:100b}", "{Peek:0b}", "{Color:3b}", "{Color:16b}", "{AttachFace:1b}"]),
        ("pufferfish", "PuffState:0", &["{PuffState:1}", "{PuffState:2}", "{PuffState:0}"]),
        ("creeper", "Fuse:400s", &["{powered:1b}", "{ignited:1b}"]),
        ("bee", "HasNectar:0b", &["{HasNectar:1b}", "{HasNectar:0b}", "{HasStung:1b}", "{Age:-24000}"]),
        ("villager", "VillagerData:{profession:\"minecraft:none\",level:1,type:\"minecraft:plains\"}", &[
            "{VillagerData:{profession:\"minecraft:farmer\",level:1,type:\"minecraft:plains\"}}",
            "{VillagerData:{profession:\"minecraft:farmer\",level:5,type:\"minecraft:plains\"}}",
            "{VillagerData:{profession:\"minecraft:cleric\",level:2,type:\"minecraft:snow\"}}",
            "{Age:-24000}", "{Age:0}",
        ]),
        ("zombie_villager", "VillagerData:{profession:\"minecraft:none\",level:1,type:\"minecraft:plains\"},equipment:{head:{id:\"minecraft:stone\",count:1}}", &[
            "{VillagerData:{profession:\"minecraft:mason\",level:3,type:\"minecraft:swamp\"}}", "{IsBaby:1b}", "{ConversionTime:4000}", "{IsBaby:0b}",
        ]),
        ("husk", "IsBaby:0b", &[
            "{IsBaby:1b}", "{IsBaby:0b}", "item replace entity $ weapon.mainhand with minecraft:iron_sword", "item replace entity $ weapon.offhand with minecraft:shield",
            "item replace entity $ armor.head with minecraft:creeper_head", "item replace entity $ armor.head with minecraft:leather_helmet[dyed_color=255]",
            "item replace entity $ weapon.mainhand with minecraft:air",
        ]),
        ("slime", "Size:1", &["{Size:3}", "{Size:0}"]),
        ("phantom", "size:0", &["{size:5}", "{size:1}"]),
        ("goat", "HasLeftHorn:1b,HasRightHorn:1b", &["{HasLeftHorn:0b}", "{HasRightHorn:0b}", "{HasLeftHorn:1b}", "{Age:-24000}"]),
        ("fox", "Type:\"red\"", &["{Sitting:1b}", "{Sitting:0b}", "{Sleeping:1b}", "{Sleeping:0b}", "{Crouching:1b}", "{Type:\"snow\"}", "item replace entity $ weapon.mainhand with minecraft:apple"]),
        ("snow_golem", "Pumpkin:1b", &["{Pumpkin:0b}", "{Pumpkin:1b}"]),
        ("horse", "Variant:0,Tame:0b", &[
            "{Tame:1b}", "{Variant:260}", "{equipment:{saddle:{id:\"minecraft:saddle\",count:1}}}", "{equipment:{body:{id:\"minecraft:golden_horse_armor\",count:1}}}",
            "{EatingHaystack:1b}", "{EatingHaystack:0b}", "{Age:-24000}", "{Age:0}",
        ]),
        ("donkey", "Tame:1b", &["{ChestedHorse:1b}", "{ChestedHorse:0b}"]),
        ("llama", "Tame:1b,Variant:0,Strength:3", &["{Variant:2}", "{equipment:{body:{id:\"minecraft:blue_carpet\",count:1}}}", "{ChestedHorse:1b}", "{Strength:5}"]),
        ("iron_golem", "Health:100f", &["{Health:60f}", "{Health:30f}", "{Health:10f}", "{Health:100f}"]),
        ("axolotl", "Variant:0", &["{Variant:4}", "{Age:-24000}"]),
        ("rabbit", "RabbitType:0", &["{RabbitType:5}", "{RabbitType:99}", "{CustomName:\"Toast\"}"]),
        ("parrot", "Variant:0", &["{Variant:4}", "{Owner:[I;1,2,3,4]}", "{Sitting:1b}"]),
        ("turtle", "has_egg:0b", &["{has_egg:1b}", "{Age:-24000}"]),
        ("mooshroom", "Type:\"red\"", &["{Type:\"brown\"}"]),
        ("frog", "variant:\"minecraft:temperate\"", &["{variant:\"minecraft:cold\"}"]),
        ("panda", "MainGene:\"normal\",HiddenGene:\"normal\"", &["{MainGene:\"lazy\"}", "{MainGene:\"brown\",HiddenGene:\"brown\"}"]),
        ("enderman", "", &["{carriedBlockState:\"minecraft:grass_block\"}", "{carriedBlockState:\"minecraft:air\"}"]),
        ("bat", "BatFlags:0b", &["{BatFlags:1b}", "{BatFlags:0b}"]),
        // It would become a statue at some time
        ("copper_golem", "weather_state:\"unaffected\",next_weather_age:-2L", &["{weather_state:\"weathered\"}", "{weather_state:\"oxidized\"}"]),
        ("tropical_fish", "Variant:0", &["{Variant:117506305}"]),
        ("salmon", "type:\"small\"", &["{type:\"large\"}"]),
        ("piglin", "IsBaby:0b,IsImmuneToZombification:1b", &["{IsBaby:1b}", "item replace entity $ weapon.mainhand with minecraft:crossbow"]),
        ("strider", "Age:0", &["{equipment:{saddle:{id:\"minecraft:saddle\",count:1}}}", "{Age:-24000}"]),
        ("happy_ghast", "Age:0", &["{equipment:{body:{id:\"minecraft:red_harness\",count:1}}}", "{Age:-24000}"]),
        ("allay", "", &["item replace entity $ weapon.mainhand with minecraft:apple", "item replace entity $ weapon.mainhand with minecraft:air"]),
        ("wither", "Invul:0", &["{Invul:200}", "{Invul:0}", "{Health:100f}", "damage $ 5 minecraft:generic"]),
        ("ender_dragon", "DragonPhase:10", &["damage $ 5 minecraft:generic", "execute as $ at @s run tp @s ~ ~3 ~ 90 0"]),
        ("vex", "", &["item replace entity $ weapon.mainhand with minecraft:iron_sword"]),
    ])
    .await
}

/// Things that are no mobs
pub async fn things(stage: &Stage<'_>) -> Result<()> {
    live(stage, &[
        ("item", "Item:{id:\"minecraft:apple\",count:1},NoGravity:1b,PickupDelay:32767", &[
            "{Item:{id:\"minecraft:apple\",count:40}}", "{Item:{id:\"minecraft:diamond_sword\",count:1}}", "{CustomName:\"Mine\",CustomNameVisible:1b}",
        ]),
        // Which is air for older clients
        ("item", "Item:{id:\"minecraft:brittle_ice\",count:3},NoGravity:1b,PickupDelay:32767", &[]),
        ("minecart", "", &["{DisplayState:\"minecraft:stone\"}", "{DisplayOffset:10}", "{DisplayState:\"minecraft:air\"}"]),
        ("furnace_minecart", "", &["{Fuel:1000s}", "{Fuel:0s}"]),
        ("tnt_minecart", "", &["{fuse:400}"]),
        ("tnt", "fuse:400s,NoGravity:1b", &["{fuse:300s}", "{block_state:\"minecraft:stone\"}"]),
        ("falling_block", "BlockState:\"minecraft:sand\",NoGravity:1b,Time:-2000", &["execute as $ at @s run tp @s ~ ~2 ~"]),
        ("area_effect_cloud", "Radius:3f,Duration:100000", &["{Radius:5f}", "{Radius:1f}", "{custom_particle:{type:\"minecraft:flame\"}}", "{potion_contents:{custom_color:255}}"]),
        ("end_crystal", "ShowBottom:1b", &["{ShowBottom:0b}", "{beam_target:[I;5000,-50,10]}", "data remove entity $ beam_target"]),
        ("painting", "facing:0b,variant:\"minecraft:kebab\"", &["{variant:\"minecraft:aztec\"}", "{variant:\"minecraft:wither\"}"]),
        ("oak_boat", "", &["damage $ 1 minecraft:player_attack", "rotate $ 90 0"]),
        ("arrow", "NoGravity:1b,pickup:0b", &["{crit:1b}", "{item:{id:\"minecraft:tipped_arrow\",count:1,components:{\"minecraft:potion_contents\":{potion:\"minecraft:poison\"}}}}", "{CustomName:\"A\"}"]),
        ("trident", "NoGravity:1b,pickup:0b", &["{item:{id:\"minecraft:trident\",count:1,components:{\"minecraft:enchantments\":{\"minecraft:loyalty\":3}}}}"]),
        ("wither_skull", "NoGravity:1b,acceleration_power:0d", &["{dangerous:1b}", "{dangerous:0b}"]),
        ("ominous_item_spawner", "spawn_item_after_ticks:100000L", &["{item:{id:\"minecraft:apple\",count:1}}"]),
    ])
    .await
}

/// What flies and hits something. Time only goes on in steps, so everything is where it was for the other proxy.
pub async fn projectiles(stage: &Stage<'_>) -> Result<()> {
    let steve = arrive(stage).await?;
    stage.command("tick freeze").await?;
    for (kind, data) in [
        ("snowball", ""),
        ("egg", ""),
        ("ender_pearl", ""),
        ("splash_potion", "Item:{id:\"minecraft:splash_potion\",count:1,components:{\"minecraft:potion_contents\":{potion:\"minecraft:poison\"}}}"),
        ("lingering_potion", "Item:{id:\"minecraft:lingering_potion\",count:1,components:{\"minecraft:potion_contents\":{potion:\"minecraft:swiftness\"}}}"),
        ("arrow", "item:{id:\"minecraft:arrow\",count:1}"),
        ("arrow", "item:{id:\"minecraft:tipped_arrow\",count:1,components:{\"minecraft:potion_contents\":{potion:\"minecraft:poison\"}}}"),
        ("spectral_arrow", ""),
        ("trident", ""),
        ("firework_rocket", "LifeTime:6,ShotAtAngle:1b,FireworksItem:{id:\"minecraft:firework_rocket\",count:1,components:{\"minecraft:fireworks\":{explosions:[{shape:\"star\",colors:[I;255]}]}}}"),
        ("small_fireball", ""),
        ("fireball", "ExplosionPower:0b"),
        ("dragon_fireball", ""),
        ("wither_skull", ""),
        ("wind_charge", ""),
        ("breeze_wind_charge", ""),
        ("llama_spit", ""),
        ("shulker_bullet", ""),
    ] {
        for target in ["the ground", "a cow"] {
            let what = format!("{kind} and {target}");
            let motion = if target == "a cow" {
                stage.command(&format!("summon minecraft:cow {YARD}.5 {GROUND} 8.5 {{NoAI:1b,Silent:1b,NoGravity:1b}}")).await?;
                "0d,0d,0.6d"
            } else {
                "0d,-0.4d,0.3d"
            };
            let answer = stage
                .command(&format!("summon minecraft:{kind} {YARD}.5 {}.0 4.5 {{Motion:[{motion}],Silent:1b,{data}}}", GROUND + 1))
                .await?;
            ensure!(answer.contains("Summoned"), "{kind}: {answer}");
            stage.end_step(&steve, &format!("{what}: starts")).await?;
            for step in ["flies", "flies on", "ends"] {
                stage.ticks(5).await?;
                stage.end_step(&steve, &format!("{what}: {step}")).await?;
            }
            stage.command("tick unfreeze").await?;
            clear(stage).await?;
            stage.command("tick freeze").await?;
            stage.end_step(&steve, &format!("{what}: is gone")).await?;
        }
    }
    stage.command("tick unfreeze").await?;
    stage.leave(steve).await
}

/// Leashes and beams
pub async fn together(stage: &Stage<'_>) -> Result<()> {
    let steve = arrive(stage).await?;
    let pig = |x: i32, id: i32| {
        format!("summon minecraft:pig {x}.5 {GROUND} 4.5 {{NoAI:1b,Silent:1b,variant:\"minecraft:temperate\",Tags:[\"pig{id}\"],UUID:[I;5,5,5,{id}]}}")
    };
    let fence = format!("{YARD} {GROUND} 6");
    for (name, commands) in [
        ("two pigs", vec![pig(YARD - 1, 1), pig(YARD + 1, 2)]),
        ("a leash", vec!["data merge entity @e[tag=pig1,limit=1] {leash:{UUID:[I;5,5,5,2]}}".to_owned()]),
        ("no leash", vec!["data remove entity @e[tag=pig1,limit=1] leash".to_owned()]),
        (
            "a leash to a fence",
            vec![
                format!("setblock {fence} minecraft:oak_fence"),
                format!("data merge entity @e[tag=pig1,limit=1] {{leash:[I;{YARD},{GROUND},6]}}"),
            ],
        ),
        ("no fence", vec![format!("setblock {fence} minecraft:air")]),
        ("a leash again", vec!["data merge entity @e[tag=pig1,limit=1] {leash:{UUID:[I;5,5,5,2]}}".to_owned()]),
        ("the holder dies", vec!["kill @e[tag=pig2]".to_owned()]),
        ("nobody", vec!["kill @e[type=!minecraft:player]".to_owned()]),
        (
            "a crystal",
            vec![format!(
                "summon minecraft:end_crystal {YARD}.5 {GROUND} 6.5 {{beam_target:[I;{YARD},{},9]}}",
                GROUND + 5
            )],
        ),
        ("no crystal", vec!["kill @e[type=!minecraft:player]".to_owned()]),
    ] {
        stage.step(&steve, name, &commands).await?;
    }
    stage.leave(steve).await
}

/// The own player, whose health and size can be more than usual
pub async fn own_player(stage: &Stage<'_>) -> Result<()> {
    let steve = arrive(stage).await?;
    for (name, commands) in [
        (
            "more hearts",
            vec![
                "attribute Steve minecraft:max_health base set 30",
                "effect give Steve minecraft:instant_health 1 10 true",
            ],
        ),
        ("a wound", vec!["damage Steve 5 minecraft:generic"]),
        ("the usual hearts", vec!["attribute Steve minecraft:max_health base reset"]),
        ("few hearts", vec!["attribute Steve minecraft:max_health base set 5"]),
        (
            "the usual hearts again",
            vec![
                "attribute Steve minecraft:max_health base reset",
                "effect give Steve minecraft:instant_health 1 10 true",
            ],
        ),
        ("absorption", vec!["effect give Steve minecraft:absorption 100 4"]),
        ("a wound of the absorption", vec!["damage Steve 5 minecraft:generic"]),
        ("no absorption", vec!["effect clear Steve"]),
    ] {
        stage.step(&steve, name, &commands).await?;
    }

    let answer = stage.command("data get entity Steve UUID").await?;
    let owner =
        answer.find('[').and_then(|start| answer.get(start..)).with_context(|| format!("no UUID in {answer}"))?;
    let parrot = format!("summon minecraft:parrot {YARD}.5 {GROUND} 0.5 {{Silent:1b,Variant:2,Owner:{owner}}}");
    stage.command(&parrot).await?;
    // It only sits down after five seconds, and how it moves until then is random
    for _ in 0..300 {
        if stage.paper.run("execute if entity @e[type=minecraft:parrot]").await?.contains("failed") {
            break;
        }
        sleep(Duration::from_millis(200)).await;
    }
    stage.settle(&steve).await?;
    for (name, commands) in [
        ("a parrot sits on the shoulder", Vec::<&str>::new()),
        ("small with a parrot", vec!["attribute Steve minecraft:scale base set 0.5"]),
        ("big with a parrot", vec!["attribute Steve minecraft:scale base set 2"]),
        // The parrot flies away, which is random
        ("dead", vec!["kill Steve", "kill @e[type=minecraft:parrot]"]),
    ] {
        stage.step(&steve, name, &commands).await?;
    }
    steve.respawn().await?;
    stage.all_chunks(&steve).await;
    stage.end_step(&steve, "alive again").await?;
    stage
        .step(
            &steve,
            "the usual size",
            &["attribute Steve minecraft:scale base reset", "kill @e[type=!minecraft:player]"],
        )
        .await?;

    stage.step(&steve, "a spectator", &["gamemode spectator Steve"]).await?;
    stage.log_out(steve).await?;
    let steve = stage.join("Steve").await?;
    stage.step(&steve, "no spectator any more", &["gamemode survival Steve"]).await?;
    stage.die_at_home(&steve).await?;
    stage.leave(steve).await
}
