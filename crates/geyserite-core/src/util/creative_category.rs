//! Creative menu categories
//!
//! Ported from: org/geysermc/geyser/api/util/CreativeCategory.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/util/CreativeCategory.java
//!
//! Represents the creative menu categories or tabs in Bedrock Edition.

/// Represents the creative menu categories or tabs.
///
/// These correspond to the tabs in Bedrock Edition's creative inventory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum CreativeCategory {
    /// Construction blocks (building materials)
    Construction = 1,
    /// Nature items (plants, animals, etc.)
    Nature = 2,
    /// Equipment (armor, tools, weapons)
    Equipment = 3,
    /// Items (miscellaneous items)
    Items = 4,
    /// No category / hidden
    None = 6,
}

impl CreativeCategory {
    /// Gets the internal name of the category.
    pub fn internal_name(self) -> &'static str {
        match self {
            CreativeCategory::Construction => "construction",
            CreativeCategory::Nature => "nature",
            CreativeCategory::Equipment => "equipment",
            CreativeCategory::Items => "items",
            CreativeCategory::None => "none",
        }
    }

    /// Gets the internal ID of the category.
    pub fn id(self) -> u8 {
        self as u8
    }

    /// Create a CreativeCategory from its ID.
    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            1 => Some(CreativeCategory::Construction),
            2 => Some(CreativeCategory::Nature),
            3 => Some(CreativeCategory::Equipment),
            4 => Some(CreativeCategory::Items),
            6 => Some(CreativeCategory::None),
            _ => None,
        }
    }

    /// Create a CreativeCategory from its internal name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_lowercase().as_str() {
            "construction" => Some(CreativeCategory::Construction),
            "nature" => Some(CreativeCategory::Nature),
            "equipment" => Some(CreativeCategory::Equipment),
            "items" => Some(CreativeCategory::Items),
            "none" => Some(CreativeCategory::None),
            _ => None,
        }
    }
}

impl Default for CreativeCategory {
    fn default() -> Self {
        CreativeCategory::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_internal_name() {
        assert_eq!(CreativeCategory::Construction.internal_name(), "construction");
        assert_eq!(CreativeCategory::Nature.internal_name(), "nature");
        assert_eq!(CreativeCategory::Equipment.internal_name(), "equipment");
        assert_eq!(CreativeCategory::Items.internal_name(), "items");
        assert_eq!(CreativeCategory::None.internal_name(), "none");
    }

    #[test]
    fn test_id() {
        assert_eq!(CreativeCategory::Construction.id(), 1);
        assert_eq!(CreativeCategory::Nature.id(), 2);
        assert_eq!(CreativeCategory::Equipment.id(), 3);
        assert_eq!(CreativeCategory::Items.id(), 4);
        assert_eq!(CreativeCategory::None.id(), 6);
    }

    #[test]
    fn test_from_id() {
        assert_eq!(CreativeCategory::from_id(1), Some(CreativeCategory::Construction));
        assert_eq!(CreativeCategory::from_id(2), Some(CreativeCategory::Nature));
        assert_eq!(CreativeCategory::from_id(5), None);
    }

    #[test]
    fn test_from_name() {
        assert_eq!(CreativeCategory::from_name("construction"), Some(CreativeCategory::Construction));
        assert_eq!(CreativeCategory::from_name("NATURE"), Some(CreativeCategory::Nature));
        assert_eq!(CreativeCategory::from_name("invalid"), None);
    }
}
