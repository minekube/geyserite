use std::collections::BTreeMap;

use anyhow::{ensure, Result};
use geyserite_protocol_java::data::{builtin_sound_count, builtin_sound_name};

use crate::stage::{Stage, GROUND};

/// Every sound the game has
pub async fn every_sound(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    let sounds: Vec<&str> = (0..builtin_sound_count() as i32).filter_map(builtin_sound_name).collect();
    for sounds in sounds.chunks(200) {
        let play = |sound: &&str| format!("playsound {sound} master Steve 1 {GROUND} 2 0.75 1.25");
        stage.step(&steve, sounds[0], &sounds.iter().map(play).collect::<Vec<_>>()).await?;
    }
    stage
        .step(&steve, "stops them", &["stopsound Steve", "stopsound Steve master minecraft:block.stone.break"])
        .await?;
    stage.leave(steve).await
}

/// Every particle the game has
pub async fn every_particle(stage: &Stage<'_>) -> Result<()> {
    let steve = stage.arrive("Steve", 0, 0).await?;
    let mappings = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/mappings/particles.json");
    let particles: BTreeMap<String, serde_json::Value> = serde_json::from_slice(&std::fs::read(mappings)?)?;
    let mut commands = Vec::new();
    for particle in particles.keys().map(|name| name.trim_start_matches("minecraft:")) {
        let options = match particle {
            "block" | "block_crumble" | "block_marker" | "dust_pillar" | "falling_dust" => {
                "{block_state:\"minecraft:stone\"}"
            }
            "dust" => "{color:[1.0,0.5,0.0],scale:1.5}",
            "dust_color_transition" => "{from_color:[1.0,0.0,0.0],to_color:[0.0,0.0,1.0],scale:1.0}",
            "effect" | "instant_effect" => "{color:[0.2,0.4,0.6],power:1.0}",
            "entity_effect" | "flash" | "tinted_leaves" => "{color:[0.2,0.4,0.6,1.0]}",
            "current_down" => "{radius:1.0}",
            "dragon_breath" => "{power:1.0}",
            "geyser" | "geyser_plume" => "{water_blocks:3}",
            "geyser_base" | "geyser_poof" => "{water_blocks:3,burst_impulse_base:0.5}",
            "item" => "{item:\"minecraft:diamond\"}",
            "sculk_charge" => "{roll:0.5}",
            "shriek" => "{delay:5}",
            "trail" => "{color:[0.2,0.4,0.6],target:[1.0,-59.0,3.0],duration:20}",
            "vibration" => "{destination:{type:\"minecraft:block\",pos:[1,-59,3]},arrival_in_ticks:20}",
            _ => "",
        };
        commands.push(format!("particle minecraft:{particle}{options} 1.5 {GROUND} 2.5"));
        commands.push(format!("particle minecraft:{particle}{options} 1.5 {GROUND} 2.5 0.0 0.0 0.0 0.1 3 force"));
    }
    let mut refused = Vec::new();
    for commands in commands.chunks(20) {
        for command in commands {
            // Otherwise nothing is compared, and nothing differs
            let answer = stage.command(command).await?;
            if !answer.starts_with("Displaying particle") {
                refused.push(answer);
            }
        }
        stage.end_step(&steve, &commands[0]).await?;
    }
    ensure!(refused.is_empty(), "the server refused: {refused:#?}");
    stage.leave(steve).await
}
