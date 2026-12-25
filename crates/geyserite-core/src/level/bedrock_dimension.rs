//! Bedrock Edition dimension definitions
//!
//! Ported from: org/geysermc/geyser/level/BedrockDimension.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/BedrockDimension.java
//!
//! A data structure to represent what Bedrock believes are the height requirements
//! for a specific dimension. As of 1.18.30, biome count is representative of the
//! height of the world, and out-of-bounds chunks can crash the client.

use std::sync::atomic::{AtomicI32, Ordering};

/// Overworld dimension ID
pub const OVERWORLD_ID: i32 = 0;

/// Default Nether dimension ID
pub const DEFAULT_NETHER_ID: i32 = 1;

/// End dimension ID
pub const END_ID: i32 = 2;

/// Nether identifier string
pub const NETHER_IDENTIFIER: &str = "minecraft:the_nether";

/// The Bedrock Nether ID - changes if the above-bedrock Nether building workaround is applied
static BEDROCK_NETHER_ID: AtomicI32 = AtomicI32::new(DEFAULT_NETHER_ID);

/// Get the current Bedrock Nether ID
pub fn bedrock_nether_id() -> i32 {
    BEDROCK_NETHER_ID.load(Ordering::Acquire)
}

/// Check if custom Nether ID is being used (End workaround)
pub fn is_custom_bedrock_nether_id() -> bool {
    bedrock_nether_id() == END_ID
}

/// Set whether to use the Nether→End workaround
///
/// The Nether dimension in Bedrock does not permit building above Y128 -
/// the Bedrock above the dimension. This workaround sets the Nether as
/// the End dimension to ignore this limit.
pub fn change_bedrock_nether_id(is_above_nether_bedrock_building: bool) {
    let id = if is_above_nether_bedrock_building {
        END_ID
    } else {
        DEFAULT_NETHER_ID
    };
    BEDROCK_NETHER_ID.store(id, Ordering::Release);
}

/// Represents a Bedrock dimension with its properties
#[derive(Debug, Clone, Copy)]
pub struct BedrockDimension {
    /// Minimum Y coordinate
    pub min_y: i32,
    /// Height (max - min)
    pub height: i32,
    /// Whether to warn if Java dimension height exceeds Bedrock's
    pub do_upper_height_warn: bool,
    /// Bedrock dimension ID (-1 for dynamic like Nether)
    bedrock_id: i32,
}

impl BedrockDimension {
    /// Create a new BedrockDimension
    pub const fn new(min_y: i32, height: i32, do_upper_height_warn: bool, bedrock_id: i32) -> Self {
        Self {
            min_y,
            height,
            do_upper_height_warn,
            bedrock_id,
        }
    }

    /// Ported from: `DimensionUtils.setBedrockDimension`
    pub fn by_id(bedrock_id: i32) -> Self {
        match bedrock_id {
            END_ID => Self::THE_END,
            DEFAULT_NETHER_ID => Self::THE_NETHER,
            _ => Self::OVERWORLD,
        }
    }

    /// Get the maximum Y coordinate
    pub fn max_y(&self) -> i32 {
        self.min_y + self.height
    }

    /// Get the Bedrock dimension ID
    pub fn bedrock_id(&self) -> i32 {
        // Special case for Nether which can change dynamically
        if self.bedrock_id == -1 {
            bedrock_nether_id()
        } else {
            self.bedrock_id
        }
    }

    /// Overworld dimension
    pub const OVERWORLD: BedrockDimension = BedrockDimension::new(-64, 384, true, OVERWORLD_ID);

    /// The Nether dimension (uses -1 as ID to indicate dynamic lookup)
    pub const THE_NETHER: BedrockDimension = BedrockDimension::new(0, 128, false, -1);

    /// The End dimension
    pub const THE_END: BedrockDimension = BedrockDimension::new(0, 256, true, END_ID);
}
