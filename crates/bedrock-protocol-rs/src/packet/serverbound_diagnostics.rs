//! Client performance and memory diagnostics.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerboundDiagnosticsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerboundDiagnosticsPacket.java

use std::any::Any;

use bytes::{Buf, BufMut, Bytes, BytesMut};

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

macro_rules! memory_categories {
    ($($name:ident = $value:expr),+ $(,)?) => {
        /// Java `MemoryCategoryCounter.Category` ordinal.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[repr(u8)]
        pub enum MemoryCategory {
            $($name = $value),+
        }

        impl TryFrom<u8> for MemoryCategory {
            type Error = ProtocolError;

            fn try_from(value: u8) -> Result<Self, Self::Error> {
                if value <= MemoryCategory::Vr as u8 {
                    // SAFETY: the macro declares every ordinal from UNKNOWN
                    // through VR contiguously, exactly as the Java enum.
                    Ok(unsafe { std::mem::transmute::<u8, Self>(value) })
                } else {
                    Err(ProtocolError::InvalidEnumValue(value as i32))
                }
            }
        }
    };
}

memory_categories! {
    Unknown = 0,
    InvalidSizeUnknown = 1,
    Actor = 2,
    ActorAnimation = 3,
    ActorRendering = 4,
    Balancer = 5,
    BlockTickingQueues = 6,
    BiomeStorage = 7,
    Blobs = 8,
    Cereal = 9,
    CircuitSystem = 10,
    Client = 11,
    Commands = 12,
    DbStorage = 13,
    Debug = 14,
    Documentation = 15,
    EcsSystems = 16,
    Fmod = 17,
    Fonts = 18,
    ImGui = 19,
    Input = 20,
    JsonUi = 21,
    JsonUiControlFactoryJson = 22,
    JsonUiControlTree = 23,
    JsonUiControlTreeControlElement = 24,
    JsonUiControlTreePopulateDataBinding = 25,
    JsonUiControlTreePopulateFocus = 26,
    JsonUiControlTreePopulateLayout = 27,
    JsonUiControlTreePopulateOther = 28,
    JsonUiControlTreePopulateSprite = 29,
    JsonUiControlTreePopulateText = 30,
    JsonUiControlTreePopulateTts = 31,
    JsonUiControlTreeVisibility = 32,
    JsonUiCreateUi = 33,
    JsonUiDefs = 34,
    JsonUiLayoutManager = 35,
    JsonUiLayoutManagerRemoveDependencies = 36,
    JsonUiLayoutManagerInitVariable = 37,
    Languages = 38,
    Level = 39,
    LevelStructures = 40,
    LevelChunk = 41,
    LevelChunkGen = 42,
    LevelChunkGenThreadLocal = 43,
    Network = 44,
    Marketplace = 45,
    MaterialDragonCompiledDefinition = 46,
    MaterialDragonMaterial = 47,
    MaterialDragonResource = 48,
    MaterialDragonUniformMap = 49,
    MaterialRenderMaterial = 50,
    MaterialRenderMaterialGroup = 51,
    MaterialVariationManager = 52,
    Molang = 53,
    OreUi = 54,
    OreUiClient = 55,
    PersonaPieces = 56,
    PersonaAnimations = 57,
    PersonaTextures = 58,
    PersonaCharacters = 59,
    PersonaSkinPacks = 60,
    PersonaRepo = 61,
    Player = 62,
    RenderChunk = 63,
    RenderChunkIndexBuffer = 64,
    RenderChunkVertexBuffer = 65,
    Rendering = 66,
    RenderingBgfxInit = 67,
    RenderingBgfxStartFrame = 68,
    RenderingBlockTessellator = 69,
    RenderingEndFrame = 70,
    RenderingGraphicsTasksInit = 71,
    RenderingLibrary = 72,
    RenderingPolygonOperatorPool = 73,
    RenderingPbrTextureData = 74,
    RenderingRenderRegistry = 75,
    RenderingSetup = 76,
    RenderingVertices = 77,
    RequestLog = 78,
    ResourcePacks = 79,
    Sound = 80,
    SubChunkBiomeData = 81,
    SubChunkBlockData = 82,
    SubChunkLightData = 83,
    Textures = 84,
    WeatherRenderer = 85,
    WorldGenerator = 86,
    Tasks = 87,
    Test = 88,
    TestLoadTestTags = 89,
    Scripting = 90,
    ScriptingRuntime = 91,
    ScriptingContext = 92,
    ScriptingContextBindingsMc = 93,
    ScriptingContextBindingsGt = 94,
    ScriptingContextRun = 95,
    DataDrivenUi = 96,
    DataDrivenUiDefs = 97,
    Gameface = 98,
    GamefaceSystem = 99,
    GamefaceDom = 100,
    GamefaceCss = 101,
    GamefaceDisplay = 102,
    GamefaceTempAllocator = 103,
    GamefacePoolAllocator = 104,
    GamefaceDump = 105,
    GamefaceMedia = 106,
    GamefaceJson = 107,
    GamefaceScriptEngine = 108,
    GamefaceScript = 109,
    GamefaceLayout = 110,
    Vr = 111,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryCategoryCounter {
    pub category: MemoryCategory,
    pub current_bytes: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityDiagnosticTimingInfo {
    pub display_name: String,
    pub entity: String,
    pub time_in_ns: i64,
    pub percent_of_total: i8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemDiagnosticTimingInfo {
    pub display_name: String,
    pub system_index: i64,
    pub time_in_ns: i64,
    pub percent_of_total: i8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhiskerScopeDataSummary {
    pub label: String,
    pub indentation: String,
    pub total_high_cost_ns: i64,
    pub total_mid_cost_ns: i64,
    pub total_low_cost_ns: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemCategory {
    pub category_name: String,
    pub system_index: i64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ServerboundDiagnosticsPacket {
    pub avg_fps: f32,
    pub avg_server_sim_tick_time_ms: f32,
    pub avg_client_sim_tick_time_ms: f32,
    pub avg_begin_frame_time_ms: f32,
    pub avg_input_time_ms: f32,
    pub avg_render_time_ms: f32,
    pub avg_end_frame_time_ms: f32,
    pub avg_remainder_time_percent: f32,
    pub avg_unaccounted_time_percent: f32,
    /// Added in v924.
    pub memory_category_values: Vec<MemoryCategoryCounter>,
    /// Added in v975.
    pub entity_diagnostics: Vec<EntityDiagnosticTimingInfo>,
    /// Added in v975.
    pub system_diagnostics: Vec<SystemDiagnosticTimingInfo>,
    /// Added in v1001; written after system categories in v2168.
    pub whisker_scopes: Vec<WhiskerScopeDataSummary>,
    /// Added in v2168.
    pub system_categories: Vec<SystemCategory>,
}

impl BedrockPacket for ServerboundDiagnosticsPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ServerboundDiagnostics
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for ServerboundDiagnosticsPacket {
    fn packet_id() -> u32 {
        315
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        for value in [
            self.avg_fps,
            self.avg_server_sim_tick_time_ms,
            self.avg_client_sim_tick_time_ms,
            self.avg_begin_frame_time_ms,
            self.avg_input_time_ms,
            self.avg_render_time_ms,
            self.avg_end_frame_time_ms,
            self.avg_remainder_time_percent,
            self.avg_unaccounted_time_percent,
        ] {
            buf.put_f32_le(value);
        }

        if version >= 924 {
            write_array(buf, &self.memory_category_values, |buf, counter| {
                buf.put_u8(counter.category as u8);
                buf.put_i64_le(counter.current_bytes);
            });
        }
        if version >= 975 {
            write_array(buf, &self.entity_diagnostics, |buf, info| {
                buf.write_string(&info.display_name);
                buf.write_string(&info.entity);
                buf.put_i64_le(info.time_in_ns);
                buf.put_i8(info.percent_of_total);
            });
            write_array(buf, &self.system_diagnostics, |buf, info| {
                buf.write_string(&info.display_name);
                buf.put_i64_le(info.system_index);
                buf.put_i64_le(info.time_in_ns);
                buf.put_i8(info.percent_of_total);
            });
        }
        if version >= 2168 {
            write_array(buf, &self.system_categories, |buf, category| {
                buf.write_string(&category.category_name);
                buf.put_i64_le(category.system_index);
            });
            write_whisker_scopes(buf, &self.whisker_scopes);
        } else if version >= 1001 {
            write_whisker_scopes(buf, &self.whisker_scopes);
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let mut packet = Self {
            avg_fps: read_f32(buf)?,
            avg_server_sim_tick_time_ms: read_f32(buf)?,
            avg_client_sim_tick_time_ms: read_f32(buf)?,
            avg_begin_frame_time_ms: read_f32(buf)?,
            avg_input_time_ms: read_f32(buf)?,
            avg_render_time_ms: read_f32(buf)?,
            avg_end_frame_time_ms: read_f32(buf)?,
            avg_remainder_time_percent: read_f32(buf)?,
            avg_unaccounted_time_percent: read_f32(buf)?,
            ..Self::default()
        };

        if version >= 924 {
            packet.memory_category_values = read_array(buf, |buf| {
                if !buf.has_remaining() {
                    return Err(ProtocolError::BufferUnderflow);
                }
                Ok(MemoryCategoryCounter {
                    category: MemoryCategory::try_from(buf.get_u8())?,
                    current_bytes: read_i64(buf)?,
                })
            })?;
        }
        if version >= 975 {
            packet.entity_diagnostics = read_array(buf, |buf| {
                Ok(EntityDiagnosticTimingInfo {
                    display_name: buf.read_string()?,
                    entity: buf.read_string()?,
                    time_in_ns: read_i64(buf)?,
                    percent_of_total: read_i8(buf)?,
                })
            })?;
            packet.system_diagnostics = read_array(buf, |buf| {
                Ok(SystemDiagnosticTimingInfo {
                    display_name: buf.read_string()?,
                    system_index: read_i64(buf)?,
                    time_in_ns: read_i64(buf)?,
                    percent_of_total: read_i8(buf)?,
                })
            })?;
        }
        if version >= 2168 {
            packet.system_categories = read_array(buf, |buf| {
                Ok(SystemCategory {
                    category_name: buf.read_string()?,
                    system_index: read_i64(buf)?,
                })
            })?;
            packet.whisker_scopes = read_whisker_scopes(buf)?;
        } else if version >= 1001 {
            packet.whisker_scopes = read_whisker_scopes(buf)?;
        }
        Ok(packet)
    }
}

fn write_whisker_scopes(buf: &mut BytesMut, scopes: &[WhiskerScopeDataSummary]) {
    write_array(buf, scopes, |buf, info| {
        buf.write_string(&info.label);
        buf.write_string(&info.indentation);
        buf.put_i64_le(info.total_high_cost_ns);
        buf.put_i64_le(info.total_mid_cost_ns);
        buf.put_i64_le(info.total_low_cost_ns);
    });
}

fn read_whisker_scopes(
    buf: &mut Bytes,
) -> Result<Vec<WhiskerScopeDataSummary>, ProtocolError> {
    read_array(buf, |buf| {
        Ok(WhiskerScopeDataSummary {
            label: buf.read_string()?,
            indentation: buf.read_string()?,
            total_high_cost_ns: read_i64(buf)?,
            total_mid_cost_ns: read_i64(buf)?,
            total_low_cost_ns: read_i64(buf)?,
        })
    })
}

fn write_array<T>(buf: &mut BytesMut, values: &[T], mut write: impl FnMut(&mut BytesMut, &T)) {
    buf.write_unsigned_var_int(values.len() as u32);
    for value in values {
        write(buf, value);
    }
}

fn read_array<T>(
    buf: &mut Bytes,
    mut read: impl FnMut(&mut Bytes) -> Result<T, ProtocolError>,
) -> Result<Vec<T>, ProtocolError> {
    let len = buf.read_unsigned_var_int()? as usize;
    if len > 4095 {
        return Err(ProtocolError::DeserializeError(format!(
            "diagnostics array contains {len} entries, maximum is 4095"
        )));
    }
    let mut values = Vec::with_capacity(len);
    for _ in 0..len {
        values.push(read(buf)?);
    }
    Ok(values)
}

fn read_f32(buf: &mut Bytes) -> Result<f32, ProtocolError> {
    if buf.remaining() < 4 {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_f32_le())
}

fn read_i64(buf: &mut Bytes) -> Result<i64, ProtocolError> {
    if buf.remaining() < 8 {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_i64_le())
}

fn read_i8(buf: &mut Bytes) -> Result<i8, ProtocolError> {
    if !buf.has_remaining() {
        return Err(ProtocolError::BufferUnderflow);
    }
    Ok(buf.get_i8())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet() -> ServerboundDiagnosticsPacket {
        ServerboundDiagnosticsPacket {
            avg_fps: 1.0,
            avg_server_sim_tick_time_ms: 2.0,
            avg_client_sim_tick_time_ms: 3.0,
            avg_begin_frame_time_ms: 4.0,
            avg_input_time_ms: 5.0,
            avg_render_time_ms: 6.0,
            avg_end_frame_time_ms: 7.0,
            avg_remainder_time_percent: 8.0,
            avg_unaccounted_time_percent: 9.0,
            memory_category_values: vec![MemoryCategoryCounter {
                category: MemoryCategory::Actor,
                current_bytes: 10,
            }],
            entity_diagnostics: vec![EntityDiagnosticTimingInfo {
                display_name: "cube".into(),
                entity: "minecraft:sulfur_cube".into(),
                time_in_ns: 11,
                percent_of_total: 12,
            }],
            system_diagnostics: vec![SystemDiagnosticTimingInfo {
                display_name: "render".into(),
                system_index: 13,
                time_in_ns: 14,
                percent_of_total: 15,
            }],
            whisker_scopes: vec![WhiskerScopeDataSummary {
                label: "scope".into(),
                indentation: "  ".into(),
                total_high_cost_ns: 16,
                total_mid_cost_ns: 17,
                total_low_cost_ns: 18,
            }],
            system_categories: vec![SystemCategory {
                category_name: "game".into(),
                system_index: 19,
            }],
        }
    }

    fn roundtrip(version: i32) -> ServerboundDiagnosticsPacket {
        let mut bytes = BytesMut::new();
        packet().serialize(&mut bytes, version).unwrap();
        ServerboundDiagnosticsPacket::deserialize(&mut bytes.freeze(), version).unwrap()
    }

    #[test]
    fn v712_has_only_timing_averages() {
        let decoded = roundtrip(712);
        assert_eq!(decoded.avg_unaccounted_time_percent, 9.0);
        assert!(decoded.memory_category_values.is_empty());
    }

    #[test]
    fn v924_adds_memory_categories() {
        let decoded = roundtrip(924);
        assert_eq!(decoded.memory_category_values, packet().memory_category_values);
        assert!(decoded.entity_diagnostics.is_empty());
    }

    #[test]
    fn v975_adds_entity_and_system_timings() {
        let decoded = roundtrip(975);
        assert_eq!(decoded.entity_diagnostics, packet().entity_diagnostics);
        assert_eq!(decoded.system_diagnostics, packet().system_diagnostics);
        assert!(decoded.whisker_scopes.is_empty());
    }

    #[test]
    fn v1001_appends_whisker_scopes() {
        let decoded = roundtrip(1001);
        assert_eq!(decoded.whisker_scopes, packet().whisker_scopes);
        assert!(decoded.system_categories.is_empty());
    }

    #[test]
    fn v2168_inserts_system_categories_before_whisker_scopes() {
        let decoded = roundtrip(2168);
        assert_eq!(decoded.system_categories, packet().system_categories);
        assert_eq!(decoded.whisker_scopes, packet().whisker_scopes);
    }
}
