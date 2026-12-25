//! The player gets an achievement
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AwardAchievementPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AwardAchievementPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 309, internal = true)]
pub struct AwardAchievementPacket {
    #[wire(I32Le)]
    pub achievement_id: i32,
}
