use anyhow::{ensure, Result};
use geyserite_protocol_java::data::EntityType;

use crate::stage::{Stage, GROUND};

const ZOO: i32 = 2000;
const SHOW: i32 = 4000;

/// Nothing moves or burns, and both proxies see the same animals with the same colors.
pub async fn summon_all(stage: &Stage<'_>) -> Result<()> {
    stage.command("tick freeze").await?;
    stage.command(&format!("forceload add {ZOO} 0 {} 60", ZOO + 60)).await?;
    // Of an earlier run
    stage.command("kill @e[type=!minecraft:player]").await?;
    for (index, kind) in (0..).zip((0..).map_while(EntityType::from_id)) {
        let (x, z) = (ZOO + 4 * (index % 14), 4 * (index / 14));
        // Some can not be summoned, which is the same for both
        stage
            .command(&format!(
                "summon minecraft:{} {x}.5 {GROUND} {z}.5 {{NoAI:1b,NoGravity:1b,PersistenceRequired:1b}}",
                kind.name()
            ))
            .await?;
    }
    Ok(())
}

pub async fn every_entity(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    stage.visit(&steve, "the zoo", "minecraft:overworld", (ZOO + 26, GROUND, 26)).await?;
    stage.leave(steve).await
}

/// What the entities of a kind can have that changes how they look
fn variant_data() -> Vec<(&'static str, String)> {
    let mut variants: Vec<(&str, String)> = Vec::new();
    for (kind, field, last) in [
        ("sheep", "Color", 15),
        ("axolotl", "Variant", 4),
        ("llama", "Variant", 3),
        ("trader_llama", "Variant", 3),
        ("parrot", "Variant", 4),
        ("rabbit", "RabbitType", 5),
        ("slime", "Size", 3),
        ("magma_cube", "Size", 3),
        ("phantom", "Size", 3),
        ("pufferfish", "PuffState", 2),
        ("shulker", "Color", 16),
        ("horse", "Variant", 6),
        ("bee", "HasStinger", 1),
        ("goat", "HasLeftHorn", 1),
        ("snow_golem", "Pumpkin", 1),
        ("creeper", "powered", 1),
    ] {
        variants.extend((0..=last).map(|value| (kind, format!("{field}:{value}"))));
    }
    for (kind, field, values) in [
        ("cow", "variant", &["cold", "warm", "temperate"][..]),
        ("pig", "variant", &["cold", "warm", "temperate"]),
        ("chicken", "variant", &["cold", "warm", "temperate"]),
        ("frog", "variant", &["cold", "warm", "temperate"]),
        ("wolf", "variant", &["pale", "ashen", "black", "chestnut", "rusty", "snowy", "spotted", "striped", "woods"]),
        (
            "cat",
            "variant",
            &[
                "tabby",
                "black",
                "red",
                "siamese",
                "british_shorthair",
                "calico",
                "persian",
                "ragdoll",
                "white",
                "jellie",
                "all_black",
            ],
        ),
        ("fox", "Type", &["red", "snow"]),
        ("mooshroom", "Type", &["red", "brown"]),
        ("salmon", "type", &["small", "medium", "large"]),
        (
            "panda",
            "HiddenGene:\"playful\",MainGene",
            &["normal", "lazy", "worried", "playful", "brown", "weak", "aggressive"],
        ),
        ("copper_golem", "weather_state", &["unaffected", "exposed", "weathered", "oxidized"]),
        (
            "painting",
            "facing:0b,variant",
            &["minecraft:kebab", "minecraft:pointer", "minecraft:wither", "minecraft:sunset"],
        ),
    ] {
        variants.extend(values.iter().map(|value| (kind, format!("{field}:\"{value}\""))));
    }
    for (index, profession) in [
        "none",
        "armorer",
        "butcher",
        "cartographer",
        "cleric",
        "farmer",
        "fisherman",
        "fletcher",
        "leatherworker",
        "librarian",
        "mason",
        "nitwit",
        "shepherd",
        "toolsmith",
        "weaponsmith",
    ]
    .into_iter()
    .enumerate()
    {
        let biome = ["plains", "desert", "jungle", "savanna", "snow", "swamp", "taiga"][index % 7];
        let data = format!(
            "VillagerData:{{profession:\"minecraft:{profession}\",level:{},type:\"minecraft:{biome}\"}}",
            index % 5 + 1
        );
        variants.extend(["villager", "zombie_villager"].map(|kind| (kind, data.clone())));
    }
    for baby in [
        "cow",
        "sheep",
        "pig",
        "chicken",
        "wolf",
        "cat",
        "horse",
        "donkey",
        "llama",
        "villager",
        "turtle",
        "polar_bear",
        "panda",
        "bee",
        "goat",
        "axolotl",
        "camel",
        "sniffer",
        "strider",
        "hoglin",
        "happy_ghast",
    ] {
        variants.push((baby, "Age:-24000".to_owned()));
    }
    for baby in ["zombie", "husk", "drowned", "zombified_piglin", "piglin", "zoglin", "zombie_villager"] {
        variants.push((baby, "IsBaby:1b".to_owned()));
    }
    let armor = "equipment:{head:{id:\"minecraft:leather_helmet\",components:{\"minecraft:dyed_color\":255}},\
        chest:{id:\"minecraft:diamond_chestplate\",components:{\"minecraft:trim\":{pattern:\"minecraft:sentry\",material:\"minecraft:gold\"}}},\
        legs:{id:\"minecraft:iron_leggings\",components:{\"minecraft:enchantments\":{\"minecraft:protection\":1}}},\
        feet:{id:\"minecraft:golden_boots\"},mainhand:{id:\"minecraft:iron_sword\"},offhand:{id:\"minecraft:shield\"}}";
    let head = "equipment:{head:{id:\"minecraft:creeper_head\"}}";
    for (kind, data) in [
        ("zombie", armor),
        ("zombie", head),
        ("skeleton", "equipment:{mainhand:{id:\"minecraft:bow\"},head:{id:\"minecraft:carved_pumpkin\"}}"),
        ("pillager", "equipment:{mainhand:{id:\"minecraft:crossbow\"}}"),
        ("drowned", "equipment:{mainhand:{id:\"minecraft:trident\"}}"),
        ("armor_stand", armor),
        ("armor_stand", "Small:1b,ShowArms:1b,NoBasePlate:1b"),
        ("armor_stand", "Marker:1b,Invisible:1b,CustomNameVisible:1b,CustomName:\"A line\""),
        ("armor_stand", "ShowArms:1b,Pose:{Head:[10f,20f,30f],LeftArm:[0f,90f,0f],RightLeg:[45f,0f,0f]}"),
        ("cow", "CustomName:{\"text\":\"Bessie\",\"color\":\"red\"},CustomNameVisible:1b"),
        ("cow", "CustomName:\"Dinnerbone\""),
        ("cow", "Glowing:1b,HasVisualFire:1b"),
        ("sheep", "Sheared:1b,CustomName:\"jeb_\""),
        ("wolf", "Owner:[I;1,2,3,4],CollarColor:3b,Sitting:1b"),
        ("wolf", "Owner:[I;1,2,3,4],Health:3f,equipment:{body:{id:\"minecraft:wolf_armor\"}}"),
        ("cat", "Owner:[I;1,2,3,4],CollarColor:5b,Sitting:1b"),
        ("horse", "Tame:1b,equipment:{saddle:{id:\"minecraft:saddle\"},body:{id:\"minecraft:diamond_horse_armor\"}}"),
        ("horse", "EatingHaystack:1b"),
        ("donkey", "Tame:1b,ChestedHorse:1b"),
        ("pig", "equipment:{saddle:{id:\"minecraft:saddle\"}}"),
        ("strider", "equipment:{saddle:{id:\"minecraft:saddle\"}}"),
        ("camel", "equipment:{saddle:{id:\"minecraft:saddle\"}},LastPoseTick:-100L"),
        ("happy_ghast", "equipment:{body:{id:\"minecraft:blue_harness\"}}"),
        ("fox", "Sleeping:1b,equipment:{mainhand:{id:\"minecraft:sweet_berries\"}}"),
        ("fox", "Sitting:1b"),
        ("bee", "HasNectar:1b"),
        ("goat", "IsScreamingGoat:1b,HasRightHorn:0b"),
        ("rabbit", "RabbitType:99"),
        ("rabbit", "CustomName:\"Toast\""),
        ("tropical_fish", "Variant:0"),
        ("tropical_fish", "Variant:117506305"),
        ("tropical_fish", "Variant:50660352"),
        ("horse", "Variant:260"),
        ("horse", "Variant:1027"),
        ("iron_golem", "Health:20f"),
        ("iron_golem", "Health:70f,PlayerCreated:1b"),
        ("bat", "BatFlags:1b"),
        ("shulker", "Peek:50b,AttachFace:0b"),
        ("enderman", "carriedBlockState:\"minecraft:grass_block\""),
        ("wither", "Invul:100"),
        ("vindicator", "Johnny:1b,equipment:{mainhand:{id:\"minecraft:iron_axe\"}}"),
        ("snow_golem", "Pumpkin:0b"),
        ("tnt", "fuse:80s"),
        ("tnt", "fuse:80s,block_state:\"minecraft:stone\""),
        ("falling_block", "Time:1,NoGravity:1b,BlockState:{id:\"minecraft:anvil\",properties:{facing:\"north\"}}"),
        ("item", "Item:{id:\"minecraft:diamond\",count:5},PickupDelay:32767s,Age:-32768s"),
        ("item", "Item:{id:\"minecraft:stone\",count:64},PickupDelay:32767s,Age:-32768s,CustomName:\"Pile\",CustomNameVisible:1b"),
        ("experience_orb", "Value:100s"),
        ("item_frame", "Facing:1b,Item:{id:\"minecraft:compass\"},ItemRotation:3b"),
        ("glow_item_frame", "Facing:1b,Item:{id:\"minecraft:filled_map\"},ItemRotation:1b"),
        ("block_display", "block_state:{id:\"minecraft:oak_log\",properties:{axis:\"x\"}},transformation:{left_rotation:[0f,0f,0f,1f],right_rotation:[0f,0f,0f,1f],translation:[0f,1f,0f],scale:[0.5f,0.5f,0.5f]}"),
        ("item_display", "item:{id:\"minecraft:diamond_sword\"},billboard:\"center\""),
        ("text_display", "text:{\"text\":\"Two\\nlines\",\"color\":\"gold\"},billboard:\"center\",background:1073741824,see_through:1b"),
        ("text_display", "text:\"Fixed\",billboard:\"fixed\",shadow:1b,text_opacity:100b"),
        ("interaction", "width:2f,height:3f,response:1b"),
        ("area_effect_cloud", "Radius:3f,Duration:100000,custom_particle:{type:\"minecraft:flame\"}"),
        ("splash_potion", "Item:{id:\"minecraft:splash_potion\",components:{\"minecraft:potion_contents\":\"minecraft:healing\"}}"),
        ("arrow", "inGround:1b,item:{id:\"minecraft:tipped_arrow\",components:{\"minecraft:potion_contents\":\"minecraft:poison\"}}"),
        ("arrow", "crit:1b"),
        ("firework_rocket", "LifeTime:100000,FireworksItem:{id:\"minecraft:firework_rocket\",components:{\"minecraft:fireworks\":{explosions:[{shape:\"star\",colors:[I;255]}]}}}"),
        ("furnace_minecart", "Fuel:100s"),
        ("minecart", "DisplayState:\"minecraft:pumpkin\",DisplayOffset:6"),
        ("creeper", "ignited:0b,powered:1b"),
        ("allay", "equipment:{mainhand:{id:\"minecraft:amethyst_shard\"}}"),
        ("witch", "equipment:{mainhand:{id:\"minecraft:potion\"}}"),
        ("piglin", "equipment:{mainhand:{id:\"minecraft:crossbow\"}},IsImmuneToZombification:1b"),
        ("turtle", "has_egg:1b"),
        ("sniffer", "Age:100"),
        ("cow", "attributes:[{id:\"minecraft:scale\",base:2d}]"),
        ("zombie", "attributes:[{id:\"minecraft:scale\",base:0.5d}],IsBaby:1b"),
    ] {
        variants.push((kind, data.to_owned()));
    }
    variants
}

/// Mobs in every color, with every pattern, and with what they can carry
pub async fn summon_variants(stage: &Stage<'_>) -> Result<()> {
    stage.command("tick freeze").await?;
    stage.command(&format!("forceload add {SHOW} 0 {} 60", SHOW + 60)).await?;
    stage.command("kill @e[type=!minecraft:player]").await?;
    for (index, (kind, data)) in (0..).zip(variant_data()) {
        let (x, z) = (SHOW + 3 * (index % 20), 3 * (index / 20));
        let place = format!("summon minecraft:{kind} {x}.5 {GROUND} {z}.5");
        let answer =
            stage.command(&format!("{place} {{NoAI:1b,NoGravity:1b,PersistenceRequired:1b,Silent:1b,{data}}}")).await?;
        ensure!(answer.contains("Summoned"), "{kind} {data}: {answer}");
    }
    Ok(())
}

pub async fn variants(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    stage.visit(&steve, "the variants", "minecraft:overworld", (SHOW + 28, GROUND, 28)).await?;
    stage.leave(steve).await
}
