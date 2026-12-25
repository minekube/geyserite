//! Creative menu categories
//!
//! Ported from: org/geysermc/geyser/api/util/CreativeCategory.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/util/CreativeCategory.java

/// Represents the creative menu categories or tabs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreativeCategory {
    All,
    Construction,
    Nature,
    Equipment,
    Items,
    ItemCommandOnly,
    None,
}

impl CreativeCategory {
    /// Every category, by its id
    pub const VALUES: [Self; 7] = [
        Self::All,
        Self::Construction,
        Self::Nature,
        Self::Equipment,
        Self::Items,
        Self::ItemCommandOnly,
        Self::None,
    ];

    /// Gets the internal name of the category
    pub fn internal_name(&self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Construction => "construction",
            Self::Nature => "nature",
            Self::Equipment => "equipment",
            Self::Items => "items",
            Self::ItemCommandOnly => "item_command_only",
            Self::None => "none",
        }
    }

    /// Gets the internal ID of the category
    pub fn id(&self) -> i32 {
        *self as i32
    }

    /// The category with this internal name
    pub fn from_name(name: &str) -> Option<Self> {
        Self::VALUES.into_iter().find(|category| category.internal_name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_ids_are_those_of_bedrock() {
        for (id, category) in CreativeCategory::VALUES.into_iter().enumerate() {
            assert_eq!(category.id(), id as i32);
            assert_eq!(CreativeCategory::from_name(category.internal_name()), Some(category));
        }
        assert_eq!(CreativeCategory::None.id(), 6);
        assert_eq!(CreativeCategory::from_name("NATURE"), None);
    }
}
