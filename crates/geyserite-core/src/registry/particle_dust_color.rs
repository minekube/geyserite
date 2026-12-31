//! The color of the dust that falls from each block
//!
//! Ported from: org/geysermc/geyser/registry/loader/ParticleDustColorLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/ParticleDustColorLoader.java

use crate::tables::Parts;

/// Made from `particle_dust_colors.json`
static TABLE: Parts = Parts::new(include_bytes!("../../tables/dust_colors.bin"));

/// The parts of the table
mod part {
    /// The different colors as RGB. Java doesn't use the alpha of the mappings either.
    pub const COLORS: usize = 0;
    /// The number of its color for each state of a Java block
    pub const OF_STATES: usize = 1;
}

/// As RGB, or `None` for states that the mappings don't have, such as those of mods
pub fn particle_dust_color(java_state: i32) -> Option<i32> {
    let color = TABLE.numbers::<1>(part::OF_STATES).get(usize::try_from(java_state).ok()?)?;
    Some(TABLE.numbers::<3>(part::COLORS).at(color) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::block::JavaBlock;
    use crate::tables::making::{self, Distinct};

    fn colors_of_the_mappings() -> Vec<i32> {
        serde_json::from_str(&crate::resources::text("mappings/particle_dust_colors.json")).unwrap()
    }

    #[test]
    fn dust_colors_table_fits() {
        let mut colors = Distinct::default();
        let states: Vec<usize> = colors_of_the_mappings()
            .into_iter()
            .map(|color| colors.number_of(making::numbers::<3>([(color & 0xFF_FF_FF) as usize])))
            .collect();
        // In the order of `part`
        let table = making::parts([colors.parts.concat(), making::numbers::<1>(states)]);
        making::check("dust_colors.bin", include_bytes!("../../tables/dust_colors.bin"), &table);
    }

    #[test]
    fn every_state_has_the_color_of_the_mappings() {
        let colors = colors_of_the_mappings();
        // The mappings are for the blocks of the same Java version
        assert_eq!(colors.len(), JavaBlock::vanilla_states());
        for (state, color) in (0..).zip(&colors) {
            assert_eq!(particle_dust_color(state), Some(color & 0xFF_FF_FF), "{state}");
        }
        for unknown in [-1, colors.len() as i32, i32::MIN, i32::MAX] {
            assert_eq!(particle_dust_color(unknown), None, "{unknown}");
        }
    }
}
