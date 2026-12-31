use std::time::Duration;

use anyhow::Result;
use tokio::time::sleep;

use crate::stage::{Stage, GROUND};

/// With more than 20 scores in a second, both proxies collect them and send the result later, until
/// a second with fewer is over.
const BUSY_SCOREBOARD: Duration = Duration::from_millis(2500);

/// Rain and thunder need five seconds to go away
const WEATHER: Duration = Duration::from_millis(5500);

/// What the server shows on top of the world
pub async fn screens(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    let title = r##"{"text":"Big","color":"#ff8800","bold":true,"extra":[{"translate":"block.minecraft.stone","color":"blue"}]}"##;
    for (name, commands) in [
        ("titles", vec![
            "title Steve times 5 40 10".to_owned(),
            format!("title Steve subtitle {title}"),
            format!("title Steve title {title}"),
            format!("title Steve actionbar {title}"),
            "title Steve clear".to_owned(),
            "title Steve reset".to_owned(),
        ]),
        ("chat", vec![
            format!("tellraw Steve {title}"),
            r#"tellraw Steve {"translate":"chat.type.text","with":["A",{"text":"b","italic":true}]}"#.to_owned(),
            r#"tellraw Steve {"translate":"no.such.key","fallback":"Fallback %s","with":["x"]}"#.to_owned(),
            r#"tellraw Steve {"keybind":"key.jump"}"#.to_owned(),
            r#"tellraw Steve {"score":{"name":"Steve","objective":"none"}}"#.to_owned(),
            r#"tellraw Steve [{"text":"§cold\\nstyle"},{"text":"u","underlined":true},{"text":"s","strikethrough":true},{"text":"o","obfuscated":true}]"#.to_owned(),
            r#"tellraw Steve {"text":"click","click_event":{"action":"open_url","url":"https://example.com"},"hover_event":{"action":"show_text","value":"hover"}}"#.to_owned(),
            "say hello".to_owned(),
            "msg Steve psst".to_owned(),
            "execute as Steve run me waves".to_owned(),
        ]),
        ("boss bars", vec![
            "bossbar add compare:a \"First\"".to_owned(),
            "bossbar set compare:a players Steve".to_owned(),
            "bossbar set compare:a value 40".to_owned(),
            "bossbar set compare:a color red".to_owned(),
            "bossbar set compare:a style notched_10".to_owned(),
            "bossbar add compare:b {\"text\":\"Second\",\"color\":\"green\"}".to_owned(),
            "bossbar set compare:b players Steve".to_owned(),
        ]),
        ("each color of a boss bar", ["pink", "blue", "red", "green", "yellow", "purple", "white"]
            .map(|color| format!("bossbar set compare:b color {color}")).into()),
        ("no boss bars", vec!["bossbar remove compare:a".to_owned(), "bossbar remove compare:b".to_owned()]),
        ("a scoreboard", vec![
            "scoreboard objectives add side dummy {\"text\":\"Points\",\"color\":\"yellow\"}".to_owned(),
            "scoreboard objectives setdisplay sidebar side".to_owned(),
            "scoreboard players set Steve side 5".to_owned(),
            "scoreboard players set Nobody side 7".to_owned(),
            "scoreboard players set #hidden side 9".to_owned(),
            "scoreboard players display name Nobody side {\"text\":\"Somebody\",\"color\":\"red\"}".to_owned(),
            "scoreboard players display numberformat Nobody side fixed \"many\"".to_owned(),
        ]),
        ("the scores change", vec![
            "scoreboard players add Steve side 3".to_owned(),
            "scoreboard players reset Nobody side".to_owned(),
            "scoreboard objectives modify side displayname \"New\"".to_owned(),
            "scoreboard objectives modify side numberformat blank".to_owned(),
        ]),
        ("many scores", (0..20).map(|index| format!("scoreboard players set line{index} side {index}")).collect()),
        ("teams", vec![
            "team add reds \"Reds\"".to_owned(),
            "team modify reds color red".to_owned(),
            "team modify reds prefix \"[R] \"".to_owned(),
            "team modify reds suffix {\"text\":\" !\",\"color\":\"gold\"}".to_owned(),
            "team join reds Steve line19".to_owned(),
            "scoreboard objectives setdisplay sidebar.team.red side".to_owned(),
        ]),
        ("the list and below the name", vec![
            "scoreboard objectives setdisplay list side".to_owned(),
            "scoreboard objectives setdisplay below_name side".to_owned(),
        ]),
        ("no teams and scores", vec!["team remove reds".to_owned(), "scoreboard objectives remove side".to_owned()]),
        ("experience", vec!["experience set Steve 7 levels".to_owned(), "experience set Steve 9 points".to_owned()]),
        ("a dialog", vec![
            r#"dialog show Steve {"type":"minecraft:confirmation","title":"Sure?","body":{"type":"minecraft:plain_message","contents":"Think"},"yes":{"label":"Yes"},"no":{"label":"No"}}"#.to_owned(),
        ]),
        ("a dialog with inputs", vec![
            "dialog clear Steve".to_owned(),
            r#"dialog show Steve {"type":"minecraft:multi_action","title":"Many","inputs":[{"type":"minecraft:text","key":"t","label":"Text","initial":"a"},{"type":"minecraft:boolean","key":"b","label":"Bool","initial":true},{"type":"minecraft:number_range","key":"n","label":"Number","start":1,"end":9,"step":2,"initial":3},{"type":"minecraft:single_option","key":"o","label":"Option","options":["x",{"id":"y","display":"Why","initial":true}]}],"actions":[{"label":"One"},{"label":"Two"}]}"#.to_owned(),
        ]),
        ("no dialog", vec!["dialog clear Steve".to_owned()]),
    ] {
        for command in &commands {
            if command.starts_with("msg ") {
                // Paper sometimes answers it too late for the console
                stage.paper.run(command).await?;
            } else {
                stage.command(command).await?;
            }
        }
        if name == "many scores" {
            sleep(BUSY_SCOREBOARD).await;
        }
        stage.end_step(&steve, name).await?;
    }
    stage.leave(steve).await
}

/// What happens to the player
pub async fn conditions(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    // As it is at the end
    stage.paper.run("worldborder center 0 0").await?;
    let effects = [
        "speed",
        "slowness",
        "haste",
        "mining_fatigue",
        "strength",
        "jump_boost",
        "nausea",
        "regeneration",
        "resistance",
        "fire_resistance",
        "water_breathing",
        "invisibility",
        "blindness",
        "night_vision",
        "hunger",
        "weakness",
        "health_boost",
        "absorption",
        "saturation",
        "glowing",
        "levitation",
        "luck",
        "unluck",
        "slow_falling",
        "conduit_power",
        "dolphins_grace",
        "bad_omen",
        "hero_of_the_village",
        "darkness",
        "trial_omen",
        "raid_omen",
        "wind_charged",
        "weaving",
        "oozing",
        "infested",
        "breath_of_the_nautilus",
    ];
    for effect in effects {
        stage.step(&steve, effect, &[format!("effect give Steve minecraft:{effect} 30 1")]).await?;
        stage.step(&steve, &format!("no {effect}"), &["effect clear Steve"]).await?;
    }
    for (name, commands) in [
        ("creative", vec!["gamemode creative Steve"]),
        ("adventure", vec!["gamemode adventure Steve"]),
        ("spectator", vec!["gamemode spectator Steve"]),
        ("survival", vec!["gamemode survival Steve"]),
        ("operator", vec!["op Steve"]),
        ("creative operator", vec!["gamemode creative Steve"]),
        ("nobody", vec!["deop Steve", "gamemode survival Steve"]),
        ("rain", vec!["weather rain"]),
        ("thunder", vec!["weather thunder"]),
        ("clear", vec!["weather clear"]),
        ("noon", vec!["time set noon"]),
        ("midnight", vec!["time set midnight"]),
        ("peaceful", vec!["difficulty peaceful"]),
        ("hard", vec!["difficulty hard"]),
        ("easy", vec!["difficulty easy"]),
        (
            "the game rules",
            vec![
                "gamerule minecraft:immediate_respawn true",
                "gamerule minecraft:immediate_respawn false",
                "gamerule minecraft:reduced_debug_info true",
                "gamerule minecraft:reduced_debug_info false",
            ],
        ),
        (
            "attributes",
            vec![
                "attribute Steve minecraft:max_health base set 30",
                "attribute Steve minecraft:movement_speed base set 0.2",
                "attribute Steve minecraft:scale base set 1.5",
                "attribute Steve minecraft:block_interaction_range base set 8",
                "attribute Steve minecraft:gravity base set 0.04",
            ],
        ),
        (
            "no attributes",
            vec![
                "attribute Steve minecraft:max_health base reset",
                "attribute Steve minecraft:movement_speed base reset",
                "attribute Steve minecraft:scale base reset",
                "attribute Steve minecraft:block_interaction_range base reset",
                "attribute Steve minecraft:gravity base reset",
            ],
        ),
        ("damage", vec!["damage Steve 3 minecraft:generic"]),
        (
            "armor",
            vec![
            "item replace entity Steve armor.head with minecraft:diamond_helmet[trim={pattern:sentry,material:gold}]",
            "item replace entity Steve armor.chest with minecraft:elytra",
            "item replace entity Steve armor.legs with minecraft:iron_leggings[enchantments={swift_sneak:3}]",
            "item replace entity Steve armor.feet with minecraft:leather_boots[dyed_color=255]",
            "item replace entity Steve weapon.offhand with minecraft:shield",
        ],
        ),
        ("a spawn point", vec!["spawnpoint Steve 5 -60 5"]),
        ("the border", vec!["worldborder center 0 0", "worldborder set 100"]),
        ("the border grows", vec!["worldborder set 200 1000"]),
        ("no border", vec!["worldborder set 59999968"]),
        (
            "a big jump",
            vec![
                "execute in minecraft:overworld run tp Steve 0.5 -50 0.5 90 30",
                "effect give Steve minecraft:slow_falling 5",
            ],
        ),
        // Where everybody died before, because the client gets to know the last place
        ("back", vec!["execute in minecraft:overworld run tp Steve 0.5 -60 0.5 0 0"]),
        ("death", vec!["clear Steve", "gamerule minecraft:show_death_messages true", "kill Steve"]),
    ] {
        for command in &commands {
            stage.command(command).await?;
        }
        if name == "clear" {
            sleep(WEATHER).await;
        }
        stage.end_step(&steve, name).await?;
    }
    steve.respawn().await?;
    stage.all_chunks(&steve).await;
    stage.end_step(&steve, "alive again").await?;
    stage.leave(steve).await
}

/// Somebody who plays over the same proxy, and somebody who does not
pub async fn others(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    for (name, proxy) in [("Alex", stage.proxy), ("Herobrine", stage.elsewhere)] {
        let other = stage.join_over(proxy, name).await?;
        stage.command(&format!("tp {name} 3.5 {GROUND} 3.5 0 0")).await?;
        stage.settle(&other).await?;
        stage.end_step(&steve, &format!("{name} comes")).await?;
        for (step, commands) in [
            ("puts on a hat", vec![format!("item replace entity {name} armor.head with minecraft:creeper_head")]),
            (
                "puts on armor",
                vec![format!("item replace entity {name} armor.chest with minecraft:diamond_chestplate")],
            ),
            ("takes torches", vec![format!("item replace entity {name} weapon.mainhand with minecraft:torch 4")]),
            // Which is air for older clients
            (
                "takes brittle ice",
                vec![format!("item replace entity {name} weapon.mainhand with minecraft:brittle_ice 3")],
            ),
            ("takes a shield", vec![format!("item replace entity {name} weapon.offhand with minecraft:shield")]),
            (
                "glows",
                vec![
                    format!("effect give {name} minecraft:glowing 100"),
                    format!("effect give {name} minecraft:speed 100"),
                ],
            ),
            ("cannot be seen", vec![format!("effect give {name} minecraft:invisibility 100")]),
            ("can be seen", vec![format!("effect clear {name}")]),
            (
                "is in a team",
                vec![
                    "team add blues".to_owned(),
                    "team modify blues color blue".to_owned(),
                    "team modify blues prefix \"B \"".to_owned(),
                    format!("team join blues {name}"),
                ],
            ),
            ("has no name", vec!["team modify blues nametagVisibility never".to_owned()]),
            ("is in no team", vec!["team remove blues".to_owned()]),
            (
                "has a score below the name",
                vec![
                    "scoreboard objectives add below dummy \"Points\"".to_owned(),
                    format!("scoreboard players set {name} below 12"),
                    "scoreboard objectives setdisplay below_name below".to_owned(),
                    "scoreboard objectives setdisplay list below".to_owned(),
                ],
            ),
            ("has no score", vec!["scoreboard objectives remove below".to_owned()]),
            (
                "rides",
                vec![
                    format!("summon minecraft:pig 3.5 {GROUND} 5.5 {{NoAI:1b,Silent:1b,Tags:[\"mount\"]}}"),
                    format!("ride {name} mount @e[tag=mount,limit=1]"),
                ],
            ),
            ("stands", vec![format!("ride {name} dismount"), "kill @e[tag=mount]".to_owned()]),
            ("is small", vec![format!("attribute {name} minecraft:scale base set 0.5")]),
            ("is big", vec![format!("attribute {name} minecraft:scale base reset")]),
            ("is a creative player", vec![format!("gamemode creative {name}")]),
            ("is a spectator", vec![format!("gamemode spectator {name}")]),
            // The server shows spectators to nobody, so the client only sees the damage if they are back before it
            ("is back", vec![format!("gamemode survival {name}")]),
            ("is hurt", vec![format!("damage {name} 2 minecraft:generic")]),
            ("dies", vec![format!("clear {name}"), format!("kill {name}")]),
        ] {
            stage.step(&steve, &format!("{name} {step}"), &commands).await?;
        }
        other.respawn().await?;
        stage.reset(name).await?;
        stage.end_step(&steve, &format!("{name} is alive again")).await?;
        other.leave().await;
        sleep(Duration::from_millis(500)).await;
        stage.end_step(&steve, &format!("{name} leaves")).await?;
    }
    stage.leave(steve).await
}
