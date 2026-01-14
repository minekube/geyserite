//! Geyser priority option implementation
//!
//! Ported from: org/geysermc/geyser/pack/option/GeyserPriorityOption.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/option/GeyserPriorityOption.java

/// Geyser implementation of PriorityOption
#[derive(Debug, Clone)]
pub struct GeyserPriorityOption {
    priority: i32,
}

impl GeyserPriorityOption {
    pub fn new(priority: i32) -> Result<Self, String> {
        if priority < -100 || priority > 100 {
            return Err("Priority must be between -100 and 100 inclusive!".to_string());
        }
        Ok(Self { priority })
    }

    pub fn priority(&self) -> i32 {
        self.priority
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.priority < -100 || self.priority > 100 {
            return Err("Priority must be between -100 and 100 inclusive!".to_string());
        }
        Ok(())
    }
}
