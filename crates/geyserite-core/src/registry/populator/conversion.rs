//! Block states that a new Bedrock version added, and that the versions before it don't have
//!
//! The mappings are written for 26.70, so everything here only takes something away. Java 26.2 has
//! none of the blocks that newer Bedrock versions added, so no block needs a replacement.
//!
//! Ported from: org/geysermc/geyser/registry/populator/conversion/Bedrock26_60.java
//! Ported from: org/geysermc/geyser/registry/populator/conversion/Bedrock26_50.java
//! Ported from: org/geysermc/geyser/registry/populator/conversion/Bedrock26_40.java

const SIDES: [&str; 4] = [
    "minecraft:connection_north",
    "minecraft:connection_east",
    "minecraft:connection_south",
    "minecraft:connection_west",
];

/// `states` is written as `name=value`, separated by a comma
fn remove_states(states: &str, removed: &[&str]) -> String {
    states
        .split(',')
        .filter(|state| !removed.iter().any(|name| state.split('=').next() == Some(name)))
        .collect::<Vec<_>>()
        .join(",")
}

pub(super) fn to_26_60(block: &str, states: String) -> String {
    match block {
        "minecraft:unpowered_repeater" | "minecraft:powered_repeater" => remove_states(&states, &["locked"]),
        "minecraft:scaffolding" => remove_states(&states, &["bottom"]),
        _ => states,
    }
}

pub(super) fn to_26_50(block: &str, states: String) -> String {
    let states = to_26_60(block, states);
    let [north, east, south, west] = SIDES;
    let (up, down) = ("minecraft:connection_up", "minecraft:connection_down");
    match block {
        "minecraft:fire" => remove_states(&states, &[north, east, south, west, up]),
        "minecraft:chorus_plant" => remove_states(&states, &[north, east, south, west, up, down]),
        "minecraft:redstone_wire" => {
            remove_states(&states, &["redstone_north", "redstone_east", "redstone_south", "redstone_west"])
        }
        _ => states,
    }
}

pub(super) fn to_26_40(block: &str, states: String) -> String {
    let states = to_26_50(block, states);
    let connects = (block.contains("_fence") && !block.contains("_fence_gate"))
        || block.contains("glass_pane")
        || block.contains("_bars")
        || block == "minecraft:trip_wire";
    if block.contains("_stairs") {
        remove_states(&states, &["minecraft:corner"])
    } else if connects {
        remove_states(&states, &SIDES)
    } else {
        states
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_versions_only_lose_what_they_do_not_know() {
        let repeater = "locked=1,minecraft:cardinal_direction=north,repeater_delay=2";
        assert_eq!(
            to_26_60("minecraft:powered_repeater", repeater.to_string()),
            "minecraft:cardinal_direction=north,repeater_delay=2"
        );
        let fence = "minecraft:connection_east=1,minecraft:connection_north=0";
        assert_eq!(to_26_50("minecraft:oak_fence", fence.to_string()), fence);
        assert_eq!(to_26_40("minecraft:oak_fence", fence.to_string()), "");
        // Gates have nothing to connect
        assert_eq!(to_26_40("minecraft:oak_fence_gate", "open_bit=1".to_string()), "open_bit=1");
        assert_eq!(to_26_40("minecraft:oak_stairs", "minecraft:corner=none,upside_down_bit=1".to_string()), "upside_down_bit=1");
        assert_eq!(to_26_40("minecraft:fire", "age=3,minecraft:connection_up=1".to_string()), "age=3");
    }
}
