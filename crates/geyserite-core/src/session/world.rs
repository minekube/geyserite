//! The dimension the player is in, and what the client shows of it: its height, fog and weather.
//!
//! Ported from: org/geysermc/geyser/session/GeyserSession.java
//! Ported from: org/geysermc/geyser/impl/camera/GeyserCameraData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSession.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    level_events, DimensionDataPacket, DimensionDefinition, HudElement, LevelEventPacket,
    PlayerFogPacket, SetHudPacket, SetPlayerGameTypePacket,
};
use bedrock_protocol_rs::types::Vector3f;
use geyserite_protocol_java::packets::common::GameMode;

use super::session::GeyserSession;
use crate::level::bedrock_dimension::{BedrockDimension, DEFAULT_NETHER_ID, END_ID, OVERWORLD_ID};
use crate::level::JavaDimension;
use crate::util::entity_utils::EntityUtils;

/// Bedrock doesn't support more in either direction
const MAX_WORLD_HEIGHT: i32 = 512;

const BORDER_FOG: &str = "minecraft:fog_crimson_forest";

pub(super) struct WorldState {
    /// None before the player has joined a Java server
    dimension_type: Option<Arc<JavaDimension>>,
    /// Identifies the world, unlike its dimension type
    world_name: String,
    /// Where the client is right now
    bedrock_dimension: BedrockDimension,
    /// The overworld, which can be higher than usual
    bedrock_overworld_dimension: BedrockDimension,
    rain_strength: f32,
    thunder_strength: f32,
    fog: Vec<String>,
    /// Whether the fog that warns of the world border is shown
    border_fog: bool,
}

impl Default for WorldState {
    fn default() -> Self {
        Self {
            dimension_type: None,
            world_name: String::new(),
            bedrock_dimension: BedrockDimension::OVERWORLD,
            bedrock_overworld_dimension: BedrockDimension::OVERWORLD,
            rain_strength: 0.0,
            thunder_strength: 0.0,
            fog: Vec::new(),
            border_fog: false,
        }
    }
}

impl GeyserSession {
    pub fn dimension_type(&self) -> Option<Arc<JavaDimension>> {
        self.world.read().dimension_type.clone()
    }

    pub fn set_dimension_type(&self, dimension: Arc<JavaDimension>) {
        self.world.write().dimension_type = Some(dimension);
    }

    /// The identifier of the dimension type
    pub fn dimension(&self) -> Option<String> {
        let dimension = self.dimension_type()?;
        let registries = self.registry_cache().read();
        registries.dimension_key(&dimension).map(String::from)
    }

    /// The clock that is shown in this dimension
    pub fn dimension_default_clock(&self) -> Option<String> {
        self.dimension_type()?.default_clock.clone()
    }

    /// The lowest block of the current dimension
    pub fn dimension_min_y(&self) -> i32 {
        self.dimension_type().map_or(BedrockDimension::OVERWORLD.min_y, |dimension| dimension.min_y)
    }

    pub fn world_name(&self) -> String {
        self.world.read().world_name.clone()
    }

    pub fn set_world_name(&self, name: String) {
        self.world.write().world_name = name;
    }

    /// The ID of the dimension the client is in: 0 = overworld, 1 = nether, 2 = end
    pub fn bedrock_dimension(&self) -> i32 {
        self.bedrock_dimension_type().bedrock_id()
    }

    /// The dimension the client is in, with its height
    pub fn bedrock_dimension_type(&self) -> BedrockDimension {
        self.world.read().bedrock_dimension
    }

    /// Ported from: `DimensionUtils.setBedrockDimension`
    pub fn set_bedrock_dimension(&self, bedrock_id: i32) {
        let mut world = self.world.write();
        world.bedrock_dimension = match bedrock_id {
            END_ID => BedrockDimension::THE_END,
            // Not the case if the workaround for building above the bedrock is enabled
            DEFAULT_NETHER_ID => BedrockDimension::THE_NETHER,
            _ => world.bedrock_overworld_dimension,
        };
    }

    /// Tells the client if a dimension of the server is higher or deeper than the usual overworld.
    /// Only possible before it's in the world.
    pub(super) fn extend_overworld(&self) {
        let usual = BedrockDimension::OVERWORLD;
        let (mut min_y, mut max_y) = (usual.min_y, usual.max_y());
        for dimension in self.registry_cache().read().dimensions() {
            if dimension.bedrock_id == OVERWORLD_ID {
                min_y = min_y.min(dimension.min_y);
                max_y = max_y.max(dimension.min_y + dimension.height);
            }
        }
        min_y = min_y.max(-MAX_WORLD_HEIGHT);
        max_y = max_y.min(MAX_WORLD_HEIGHT);
        if (min_y, max_y) == (usual.min_y, usual.max_y()) {
            return;
        }

        tracing::debug!("Extending the overworld to {min_y} - {max_y}");
        let overworld = BedrockDimension::new(min_y, max_y - min_y, true, OVERWORLD_ID);
        let is_in_overworld = self.bedrock_dimension() == OVERWORLD_ID;
        let mut world = self.world.write();
        world.bedrock_overworld_dimension = overworld;
        if is_in_overworld {
            world.bedrock_dimension = overworld;
        }
        drop(world);

        self.send_packet(&DimensionDataPacket {
            definitions: vec![DimensionDefinition {
                // Clients crash without the type of the overworld
                dimension_type: 3,
                // 5 is the generator of empty worlds
                ..DimensionDefinition::new("minecraft:overworld", max_y, min_y, 5)
            }],
        });
    }

    /// Changes the game mode for this session and the client
    pub fn change_game_mode(&self, game_mode: GameMode) {
        let game_type = EntityUtils::to_bedrock_gamemode(game_mode).id();
        self.send_packet(&SetPlayerGameTypePacket { game_type });
        self.set_game_mode(game_mode.id() as u32);
    }

    /// Java shows nothing about the player itself to spectators
    ///
    /// Ported from: `GeyserCameraData.handleGameModeChange`
    pub(super) fn hide_hud_of_spectators(&self, previous_mode: u32, mode: u32) {
        const HIDDEN: [HudElement; 8] = [
            HudElement::AirBubblesBar,
            HudElement::Armor,
            HudElement::Health,
            HudElement::FoodBar,
            HudElement::ProgressBar,
            HudElement::ToolTips,
            HudElement::PaperDoll,
            HudElement::VehicleHealth,
        ];
        let spectator = GameMode::Spectator.id() as u32;
        match (previous_mode == spectator, mode == spectator) {
            // The player may join as a spectator, before the client knows about the world
            (false, true) => self.queue_post_start_game_packet(&SetHudPacket::hide(HIDDEN)),
            (true, false) => {
                self.send_packet(&SetHudPacket::reset(HIDDEN));
            }
            _ => {}
        }
    }

    // ==================== Weather ====================

    pub fn is_raining(&self) -> bool {
        self.world.read().rain_strength > 0.0
    }

    pub fn is_thunder(&self) -> bool {
        self.world.read().thunder_strength > 0.0
    }

    /// Updates the rain strength between 0 and 1. It stops raining at 0.
    pub fn update_rain(&self, strength: f32) {
        let was_raining = self.is_raining();
        self.world.write().rain_strength = strength;
        let is_raining = self.is_raining();
        self.send_weather(level_events::START_RAIN, level_events::STOP_RAIN, strength);

        // Keep thunder in sync with rain when starting/stopping a storm
        if was_raining != is_raining && self.is_thunder() {
            let strength = if is_raining { self.world.read().thunder_strength } else { 0.0 };
            self.send_weather(level_events::START_THUNDER, level_events::STOP_THUNDER, strength);
        }
    }

    /// Updates the strength of a thunderstorm between 0 and 1. It stops at 0.
    pub fn update_thunder(&self, strength: f32) {
        self.world.write().thunder_strength = strength;
        // The client would start raining: https://github.com/GeyserMC/Geyser/issues/3679
        if self.is_raining() {
            self.send_weather(level_events::START_THUNDER, level_events::STOP_THUNDER, strength);
        }
    }

    fn send_weather(&self, start: i32, stop: i32, strength: f32) {
        self.send_packet(&LevelEventPacket {
            event_type: if strength > 0.0 { start } else { stop },
            position: Vector3f::default(),
            data: (strength * 65535.0) as i32,
        });
    }

    // ==================== Fog ====================

    pub fn send_fog(&self, fog: &str) {
        let mut world = self.world.write();
        if !world.fog.iter().any(|it| it == fog) {
            world.fog.push(fog.to_string());
        }
        let fog_stack = world.fog.clone();
        drop(world);
        self.send_packet(&PlayerFogPacket { fog_stack });
    }

    pub fn remove_fog(&self, fog: &str) {
        let mut world = self.world.write();
        world.fog.retain(|it| it != fog);
        let fog_stack = world.fog.clone();
        drop(world);
        self.send_packet(&PlayerFogPacket { fog_stack });
    }

    // ==================== World border ====================

    /// Bedrock has no world border. A wall of particles and red fog show where it is.
    pub(super) fn show_world_border(&self) {
        let border = self.world_border();
        let position = self.player_entity().position();
        let is_warned = !border.is_within_warning(position.x, position.z);
        if is_warned || border.is_close_to_boundaries(position) {
            border.draw_wall(self);
        }

        let had_fog = std::mem::replace(&mut self.world.write().border_fog, is_warned);
        if is_warned && !had_fog {
            self.send_fog(BORDER_FOG);
        } else if !is_warned && had_fog {
            self.remove_fog(BORDER_FOG);
        }
    }
}

#[cfg(test)]
#[path = "world_tests.rs"]
mod tests;
