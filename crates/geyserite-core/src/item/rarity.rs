//! How rare an item is, which is the color of its name
//!
//! Ported from: org/geysermc/geyser/item/components/Rarity.java

/// In the order of their ids
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rarity {
    #[default]
    Common,
    Uncommon,
    Rare,
    Epic,
}

impl Rarity {
    /// The color in a text component
    pub fn color(self) -> &'static str {
        match self {
            Self::Common => "white",
            Self::Uncommon => "yellow",
            Self::Rare => "aqua",
            Self::Epic => "light_purple",
        }
    }

    /// The rarity of an item once it is enchanted
    pub fn raised(self) -> Self {
        match self {
            Self::Common | Self::Uncommon => Self::Rare,
            Self::Rare | Self::Epic => Self::Epic,
        }
    }

    /// An id that doesn't exist is common
    pub fn from_id(id: i32) -> Self {
        match id {
            1 => Self::Uncommon,
            2 => Self::Rare,
            3 => Self::Epic,
            _ => Self::Common,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_that_do_not_exist_are_common() {
        for rarity in [Rarity::Common, Rarity::Uncommon, Rarity::Rare, Rarity::Epic] {
            assert_eq!(Rarity::from_id(rarity as i32), rarity);
        }
        assert_eq!((Rarity::from_id(-1), Rarity::from_id(4)), (Rarity::Common, Rarity::Common));
    }
}
