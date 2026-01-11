//! Geyser define custom skulls event
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomSkullsEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomSkullsEvent.java

use std::collections::HashMap;

/// Geyser define custom skulls event
///
/// Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomSkullsEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomSkullsEvent.java
pub trait GeyserDefineCustomSkullsEvent {
    fn register(&mut self, texture_hash: String, skin_hash: String);
    
    fn skulls(&self) -> &HashMap<String, String>;
}
