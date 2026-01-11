//! Leashable entity trait
//!
//! Ported from: org/geysermc/geyser/entity/type/Leashable.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/Leashable.java

/// I can haz lead (The item, not the mineral)
///
/// Ported from: org/geysermc/geyser/entity/type/Leashable.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/Leashable.java
pub trait Leashable {
    fn set_leash_holder_bedrock_id(&mut self, bedrock_id: i64);

    fn leash_holder_bedrock_id(&self) -> i64;

    fn can_be_leashed(&self) -> bool {
        true
    }

    fn is_leashed(&self) -> bool {
        self.leash_holder_bedrock_id() != -1
    }
}
