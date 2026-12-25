//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateAbilitiesPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UpdateAbilitiesPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum AbilityCommandPermission {
        Any = 0,
        GameDirectors = 1,
        Admin = 2,
        Host = 3,
        Owner = 4,
        Internal = 5,
    }
}

wire_enum! {
    pub enum AbilityPlayerPermission {
        Visitor = 0,
        Member = 1,
        Operator = 2,
        Custom = 3,
    }
}

wire_enum! {
    /// What a player can do. The number is the bit in the sets of an [`AbilityLayer`].
    pub enum Ability {
        Build = 0,
        Mine = 1,
        DoorsAndSwitches = 2,
        OpenContainers = 3,
        AttackPlayers = 4,
        AttackMobs = 5,
        OperatorCommands = 6,
        Teleport = 7,
        Invulnerable = 8,
        Flying = 9,
        MayFly = 10,
        Instabuild = 11,
        Lightning = 12,
        FlySpeed = 13,
        WalkSpeed = 14,
        Muted = 15,
        WorldBuilder = 16,
        NoClip = 17,
        PrivilegedBuilder = 18,
        VerticalFlySpeed = 19,
    }
}

impl Ability {
    pub fn bit(self) -> u32 {
        1 << self as u32
    }
}

wire_enum! {
    pub enum AbilityLayerType {
        Cache = 0,
        Base = 1,
        Spectator = 2,
        Commands = 3,
        Editor = 4,
        LoadingScreen = 5,
    }
}

/// The abilities that one source gives
#[derive(Wire, Debug, Clone, Default, PartialEq)]
pub struct AbilityLayer {
    #[wire(U16Le)]
    pub layer_type: AbilityLayerType,
    /// The abilities that this layer decides
    pub abilities_set: u32,
    pub ability_values: u32,
    pub fly_speed: f32,
    pub vertical_fly_speed: f32,
    pub walk_speed: f32,
}

impl AbilityLayer {
    /// A layer with the speeds of a normal player
    pub fn new(layer_type: AbilityLayerType) -> Self {
        Self { layer_type, fly_speed: 0.05, vertical_fly_speed: 0.05, walk_speed: 0.1, ..Self::default() }
    }

    pub fn has_ability(&self, ability: Ability) -> bool {
        self.abilities_set & ability.bit() != 0
    }

    pub fn ability_value(&self, ability: Ability) -> bool {
        self.ability_values & ability.bit() != 0
    }

    pub fn set_ability(&mut self, ability: Ability, in_set: bool, value: bool) {
        self.abilities_set = self.abilities_set & !ability.bit() | if in_set { ability.bit() } else { 0 };
        self.ability_values = self.ability_values & !ability.bit() | if value { ability.bit() } else { 0 };
    }
}

/// The permissions and abilities of a player. `AddPlayerPacket` has the same in the middle.
#[derive(BedrockPacket, Wire, Debug, Clone, Default)]
#[packet(id = 187, internal = true)]
pub struct UpdateAbilitiesPacket {
    pub unique_entity_id: i64,
    #[wire(U8)]
    pub player_permission: AbilityPlayerPermission,
    #[wire(U8)]
    pub command_permission: AbilityCommandPermission,
    pub ability_layers: Vec<AbilityLayer>,
}

impl UpdateAbilitiesPacket {
    pub fn new(unique_entity_id: i64) -> Self {
        Self { unique_entity_id, player_permission: AbilityPlayerPermission::Member, ..Self::default() }
    }

    pub fn with_player_permission(mut self, permission: AbilityPlayerPermission) -> Self {
        self.player_permission = permission;
        self
    }

    pub fn with_command_permission(mut self, permission: AbilityCommandPermission) -> Self {
        self.command_permission = permission;
        self
    }

    pub fn add_layer(mut self, layer: AbilityLayer) -> Self {
        self.ability_layers.push(layer);
        self
    }
}
