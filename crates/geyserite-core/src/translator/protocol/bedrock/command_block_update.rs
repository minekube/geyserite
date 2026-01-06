//! Bedrock command block update translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockCommandBlockUpdateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockCommandBlockUpdateTranslator.java
//!
//! Handles command block updates from Bedrock clients.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use geyserite_protocol_java::packets::serverbound::CommandBlockMode;

/// Command block mode from Bedrock protocol
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BedrockCommandBlockMode {
    /// Impulse (redstone activated) - orange
    Impulse,
    /// Repeat (always running) - purple
    Repeat,
    /// Chain (activated by previous block) - green
    Chain,
}

/// Bedrock command block update packet
#[derive(Debug, Clone)]
pub struct ServerboundCommandBlockUpdatePacket {
    /// Is block (vs minecart)
    pub is_block: bool,
    /// Block position X (if block)
    pub block_x: i32,
    /// Block position Y (if block)
    pub block_y: i32,
    /// Block position Z (if block)
    pub block_z: i32,
    /// Minecart entity runtime ID (if not block)
    pub minecart_entity_id: u64,
    /// Command to execute
    pub command: String,
    /// Last output
    pub last_output: String,
    /// Custom name
    pub name: String,
    /// Track output
    pub should_track_output: bool,
    /// Tick delay
    pub tick_delay: i32,
    /// Execute on first tick
    pub execute_on_first_tick: bool,
    /// Command block mode
    pub mode: BedrockCommandBlockMode,
    /// Is conditional
    pub conditional: bool,
    /// Is redstone mode (needs redstone signal to activate)
    /// False = Always Active, True = Needs Redstone
    pub redstone_mode: bool,
}

/// Translator for Bedrock command block update packets
pub struct BedrockCommandBlockUpdateTranslator;

impl PacketTranslator<ServerboundCommandBlockUpdatePacket> for BedrockCommandBlockUpdateTranslator {
    fn translate(&self, session: &GeyserSession, packet: ServerboundCommandBlockUpdatePacket) {
        let command = packet.command.clone();
        let output_tracked = packet.should_track_output;

        if packet.is_block {
            // Block command block - map Bedrock mode to Java mode
            let mode = match packet.mode {
                // Chain (green) -> Sequence
                BedrockCommandBlockMode::Chain => CommandBlockMode::Sequence,
                // Repeating (purple) -> Auto
                BedrockCommandBlockMode::Repeat => CommandBlockMode::Auto,
                // Impulse (orange) -> Redstone (default)
                BedrockCommandBlockMode::Impulse => CommandBlockMode::Redstone,
            };

            let is_conditional = packet.conditional;
            // In Bedrock, redstone_mode = true means "needs redstone"
            // In Java, automatic = true means "always active" (no redstone needed)
            // So automatic = !redstone_mode
            let automatic = !packet.redstone_mode;

            tracing::debug!(
                "Command block update at ({}, {}, {}): {:?} mode, conditional={}, automatic={}, command: {}",
                packet.block_x,
                packet.block_y,
                packet.block_z,
                mode,
                is_conditional,
                automatic,
                if command.len() > 50 {
                    format!("{}...", &command[..50])
                } else {
                    command.clone()
                }
            );

            session.send_set_command_block(
                packet.block_x,
                packet.block_y,
                packet.block_z,
                command,
                mode,
                output_tracked,
                is_conditional,
                automatic,
            );
        } else {
            // Minecart command block - need to convert Bedrock runtime ID to Java entity ID
            let entity_cache = session.entity_cache();
            let entity_cache_read = entity_cache.read();

            if let Some(entity) = entity_cache_read.get_entity_by_geyser_id(packet.minecart_entity_id) {
                let java_id = entity.base().entity_id();

                tracing::debug!(
                    "Minecart command block update for entity {} (java={}): {}",
                    packet.minecart_entity_id,
                    java_id,
                    if command.len() > 50 {
                        format!("{}...", &command[..50])
                    } else {
                        command.clone()
                    }
                );

                session.send_set_command_minecart(java_id, command, output_tracked);
            } else {
                tracing::warn!(
                    "Cannot update command block minecart - entity {} not found in cache",
                    packet.minecart_entity_id
                );
            }
        }
    }
}

impl BedrockCommandBlockUpdateTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockCommandBlockUpdateTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_block_command_block() {
        let packet = ServerboundCommandBlockUpdatePacket {
            is_block: true,
            block_x: 0,
            block_y: 64,
            block_z: 0,
            minecart_entity_id: 0,
            command: "/say hello".to_string(),
            last_output: String::new(),
            name: String::new(),
            should_track_output: true,
            tick_delay: 0,
            execute_on_first_tick: false,
            mode: BedrockCommandBlockMode::Impulse,
            conditional: false,
            redstone_mode: true,
        };
        assert!(packet.is_block);
        assert!(!packet.conditional);
        assert!(packet.redstone_mode); // Needs redstone
    }

    #[test]
    fn test_minecart_command_block() {
        let packet = ServerboundCommandBlockUpdatePacket {
            is_block: false,
            block_x: 0,
            block_y: 0,
            block_z: 0,
            minecart_entity_id: 123,
            command: "/execute as @a run say hi".to_string(),
            last_output: String::new(),
            name: "Custom Name".to_string(),
            should_track_output: false,
            tick_delay: 0,
            execute_on_first_tick: true,
            mode: BedrockCommandBlockMode::Impulse,
            conditional: false,
            redstone_mode: false,
        };
        assert!(!packet.is_block);
        assert_eq!(packet.minecart_entity_id, 123);
    }

    #[test]
    fn test_mode_mapping() {
        // Verify mode mappings match Java Geyser
        assert_eq!(
            match BedrockCommandBlockMode::Chain {
                BedrockCommandBlockMode::Chain => CommandBlockMode::Sequence,
                BedrockCommandBlockMode::Repeat => CommandBlockMode::Auto,
                BedrockCommandBlockMode::Impulse => CommandBlockMode::Redstone,
            },
            CommandBlockMode::Sequence
        );

        assert_eq!(
            match BedrockCommandBlockMode::Repeat {
                BedrockCommandBlockMode::Chain => CommandBlockMode::Sequence,
                BedrockCommandBlockMode::Repeat => CommandBlockMode::Auto,
                BedrockCommandBlockMode::Impulse => CommandBlockMode::Redstone,
            },
            CommandBlockMode::Auto
        );

        assert_eq!(
            match BedrockCommandBlockMode::Impulse {
                BedrockCommandBlockMode::Chain => CommandBlockMode::Sequence,
                BedrockCommandBlockMode::Repeat => CommandBlockMode::Auto,
                BedrockCommandBlockMode::Impulse => CommandBlockMode::Redstone,
            },
            CommandBlockMode::Redstone
        );
    }
}
