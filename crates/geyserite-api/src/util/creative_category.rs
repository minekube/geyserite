//! Creative menu categories
//!
//! Ported from: org/geysermc/geyser/api/util/CreativeCategory.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/util/CreativeCategory.java

/// Represents the creative menu categories or tabs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreativeCategory {
    Construction,
    Nature,
    Equipment,
    Items,
    None,
}

impl CreativeCategory {
    /// Gets the internal name of the category
    pub fn internal_name(&self) -> &'static str {
        match self {
            Self::Construction => "construction",
            Self::Nature => "nature",
            Self::Equipment => "equipment",
            Self::Items => "items",
            Self::None => "none",
        }
    }

    /// Gets the internal ID of the category
    pub fn id(&self) -> i32 {
        match self {
            Self::Construction => 1,
            Self::Nature => 2,
            Self::Equipment => 3,
            Self::Items => 4,
            Self::None => 6,
        }
    }

    /// Parses a CreativeCategory from its internal name
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_lowercase().as_str() {
            "construction" => Some(Self::Construction),
            "nature" => Some(Self::Nature),
            "equipment" => Some(Self::Equipment),
            "items" => Some(Self::Items),
            "none" => Some(Self::None),
            _ => None,
        }
    }
}
