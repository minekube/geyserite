//! Dialog tags
//!
//! Ported from: org/geysermc/geyser/session/cache/tags/DialogTag.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/tags/DialogTag.java

/// Dialog tag definitions
///
/// Ported from: org/geysermc/geyser/session/cache/tags/DialogTag.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/tags/DialogTag.java
pub struct DialogTag;

impl DialogTag {
    /// Tag for dialogs that should appear in pause screen additions
    pub const PAUSE_SCREEN_ADDITIONS: &'static str = "minecraft:pause_screen_additions";
    
    /// Tag for dialogs that are quick actions
    pub const QUICK_ACTIONS: &'static str = "minecraft:quick_actions";
}

/// Dialog tag type
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DialogTagType {
    /// The tag identifier
    pub id: String,
}

impl DialogTagType {
    /// Create a new dialog tag
    pub fn new(name: &str) -> Self {
        Self {
            id: format!("minecraft:{}", name),
        }
    }
    
    /// Create the pause screen additions tag
    pub fn pause_screen_additions() -> Self {
        Self {
            id: DialogTag::PAUSE_SCREEN_ADDITIONS.to_string(),
        }
    }
    
    /// Create the quick actions tag
    pub fn quick_actions() -> Self {
        Self {
            id: DialogTag::QUICK_ACTIONS.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dialog_tag_constants() {
        assert_eq!(DialogTag::PAUSE_SCREEN_ADDITIONS, "minecraft:pause_screen_additions");
        assert_eq!(DialogTag::QUICK_ACTIONS, "minecraft:quick_actions");
    }

    #[test]
    fn test_dialog_tag_type() {
        let tag = DialogTagType::pause_screen_additions();
        assert_eq!(tag.id, "minecraft:pause_screen_additions");
        
        let tag = DialogTagType::quick_actions();
        assert_eq!(tag.id, "minecraft:quick_actions");
    }
}
