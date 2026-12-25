//! How fast the client runs and what needs its memory
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerboundDiagnosticsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerboundDiagnosticsPacket.java

use bytes::{Bytes, BytesMut};

use crate::types::ProtocolResult;
use crate::wire::prelude::*;
use crate::wire::Codec;

wire_enum! {
    /// `MemoryCategoryCounter.Category`
    pub enum MemoryCategory {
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
}

#[derive(Debug, Clone, PartialEq, Eq, Wire)]
pub struct MemoryCategoryCounter {
    #[wire(U8)]
    pub category: MemoryCategory,
    pub current_bytes: i64,
}

#[derive(Debug, Clone, PartialEq, Wire)]
pub struct EntityDiagnosticTimingInfo {
    pub display_name: String,
    pub entity: String,
    pub time_in_ns: i64,
    pub percent_of_total: i8,
    #[since(2193)]
    #[wire(OptSince<2225>)]
    pub position: Option<Vector3f>,
    #[since(2193)]
    #[wire(OptSince<2225>)]
    pub dimension: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Wire)]
pub struct SystemDiagnosticTimingInfo {
    pub display_name: String,
    pub system_index: i64,
    pub time_in_ns: i64,
    pub percent_of_total: i8,
}

#[derive(Debug, Clone, PartialEq, Eq, Wire)]
pub struct WhiskerScopeDataSummary {
    pub label: String,
    pub indentation: String,
    pub total_high_cost_ns: i64,
    pub total_mid_cost_ns: i64,
    pub total_low_cost_ns: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Wire)]
pub struct SystemCategory {
    pub category_name: String,
    pub system_index: i64,
}

/// Since 2225 the list is missing if it's empty
struct SystemCategories;
impl Codec<Vec<SystemCategory>> for SystemCategories {
    fn write(list: &Vec<SystemCategory>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= 2225 {
            (!list.is_empty()).write(buf, version)?;
            if list.is_empty() {
                return Ok(());
            }
        }
        list.write(buf, version)
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Vec<SystemCategory>> {
        if version >= 2225 && !bool::read(buf, version)? {
            return Ok(Vec::new());
        }
        Wire::read(buf, version)
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 315, internal = true)]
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
    #[wire(List<Own, 111>)]
    pub memory_category_values: Vec<MemoryCategoryCounter>,
    #[since(975)]
    pub entity_diagnostics: Vec<EntityDiagnosticTimingInfo>,
    #[since(975)]
    pub system_diagnostics: Vec<SystemDiagnosticTimingInfo>,
    #[since(2168)]
    #[wire(SystemCategories)]
    pub system_categories: Vec<SystemCategory>,
    #[since(1001)]
    #[wire(List<Own, 100>)]
    pub whisker_scopes: Vec<WhiskerScopeDataSummary>,
}
