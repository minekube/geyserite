//! GraphicsParameterOverridePacket - sent when server script changes rendering settings
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/GraphicsParameterOverridePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/GraphicsParameterOverridePacket.java
//!
//! Serializer: v859
//!
//!
//! ## Version History

use crate::wire::prelude::*;

wire_enum! {
    pub enum GraphicsOverrideParameterType {
        SkyZenithColor = 0,
        SkyHorizonColor = 1,
        HorizonBlendMin = 2,
        HorizonBlendMax = 3,
        HorizonBlendStart = 4,
        HorizonBlendMieStart = 5,
        RayleighStrength = 6,
        SunMieStrength = 7,
        MoonMieStrength = 8,
        SunGlareShape = 9,
        Chlorophyll = 10,
        Cdom = 11,
        SuspendedSediment = 12,
        WavesDepth = 13,
        WavesFrequency = 14,
        WavesFrequencyScaling = 15,
        WavesSpeed = 16,
        WavesSpeedScaling = 17,
        WavesShape = 18,
        WavesOctaves = 19,
        WavesMix = 20,
        WavesPull = 21,
        WavesDirectionIncrement = 22,
        MidtonesContrast = 23,
        HighlightsContrast = 24,
        ShadowsContrast = 25,
        HighlightsGain = 26,
        HighlightsGamma = 27,
        HighlightsOffset = 28,
        HighlightsSaturation = 29,
        MidtonesGain = 30,
        MidtonesGamma = 31,
        MidtonesOffset = 32,
        MidtonesSaturation = 33,
        ShadowsGain = 34,
        ShadowsGamma = 35,
        ShadowsOffset = 36,
        ShadowsSaturation = 37,
        HighlightsMin = 38,
        ShadowsMax = 39,
        Temperature = 40,
        SunColor = 41,
        SunIlluminance = 42,
        MoonColor = 43,
        MoonIlluminance = 44,
        FlashColor = 45,
        FlashIlluminance = 46,
        AmbientColor = 47,
        AmbientIlluminance = 48,
        EmissiveDesaturation = 49,
        SkyIntensity = 50,
        OrbitalOffsetDegrees = 51,
    }
}

/// A script on the server changes how the world is rendered
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 331, internal = true)]
pub struct GraphicsParameterOverridePacket {
    pub values: Vec<GraphicsParameterValue>,
    #[since(924)]
    pub float_value: Option<f32>,
    #[since(924)]
    pub vec3_value: Option<Vector3f>,
    pub biome_identifier: String,
    #[since(1001)]
    pub player_identifier: Option<String>,
    #[wire(U8)]
    pub parameter_type: GraphicsOverrideParameterType,
    pub reset: bool,
}

/// The value at one time of the day
#[derive(Wire, Debug, Clone, Copy, Default, PartialEq)]
pub struct GraphicsParameterValue {
    pub key: f32,
    pub value: Vector3f,
}
