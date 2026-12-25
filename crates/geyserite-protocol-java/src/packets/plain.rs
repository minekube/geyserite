//! Game and configuration packets that are just a row of fields
//!
//! Ported from:
//! - org/geysermc/mcprotocollib/protocol/packet/common/clientbound/ClientboundCustomReportDetailsPacket.java
//! - org/geysermc/mcprotocollib/protocol/packet/common/clientbound/ClientboundResourcePackPopPacket.java
//! - org/geysermc/mcprotocollib/protocol/packet/configuration/clientbound/ClientboundResetChatPacket.java
//! - org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/
//! - org/geysermc/mcprotocollib/protocol/packet/ingame/serverbound/

use bytes::{Buf, BufMut, Bytes, BytesMut};

use super::clientbound::{BlockPos, MessageSignature};
use super::wire::{
    fields, packet, Bool, ByteArray, Component, CompoundTag, Difficulty, Double, Id, List,
    Long, Nullable, Text, VarInt, Wire,
};
use crate::data::level::LightUpdateData;
use crate::data::recipe::RecipeDisplayData;
use crate::error::Result;
use crate::packet::{read_enum, read_string, read_varint, write_string, write_varint};
use crate::registry::MinecraftPacket;

// === Clientbound ===

/// What to do with the entries of a `ClientboundCustomChatCompletionsPacket`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatCompletionAction {
    Add,
    Remove,
    Set,
}

impl Wire for ChatCompletionAction {
    type Value = Self;

    fn read(buf: &mut Bytes) -> Result<Self> {
        // Java takes unknown ids as the first value
        Ok(match read_varint(buf)? {
            1 => Self::Remove,
            2 => Self::Set,
            _ => Self::Add,
        })
    }

    fn write(buf: &mut BytesMut, value: &Self) {
        write_varint(buf, *value as i32);
    }
}

fields! {
    /// New biomes for all sections of a chunk
    struct ChunkBiomeData { position: ChunkPosition, buffer: ByteArray }

    struct CommandSuggestion { text: Text, tooltip: Nullable<Component> }

    struct ReportDetail { title: Text<128>, description: Text<4096> }

    struct RecipeBookTypeSettings { open: Bool, filtering: Bool }
}

/// The two coordinates of a chunk in one long
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkPosition {
    pub x: i32,
    pub z: i32,
}

impl Wire for ChunkPosition {
    type Value = Self;

    fn read(buf: &mut Bytes) -> Result<Self> {
        let packed = buf.try_get_i64()?;
        Ok(Self {
            x: packed as i32,
            z: (packed >> 32) as i32,
        })
    }

    fn write(buf: &mut BytesMut, value: &Self) {
        buf.put_i64(i64::from(value.z) << 32 | i64::from(value.x as u32));
    }
}

/// Three VarInts
///
/// Ported from: `MinecraftTypes.readVec3i`
pub struct Vec3i;

impl Wire for Vec3i {
    type Value = [i32; 3];

    fn read(buf: &mut Bytes) -> Result<[i32; 3]> {
        Ok([VarInt::read(buf)?, VarInt::read(buf)?, VarInt::read(buf)?])
    }

    fn write(buf: &mut BytesMut, value: &[i32; 3]) {
        for axis in value {
            write_varint(buf, *axis);
        }
    }
}

packet! {
    /// Separates the packets of a bundle, which belong to the same tick
    struct ClientboundDelimiterPacket {}

    struct ClientboundChunksBiomesPacket { chunks: List<ChunkBiomeData> }

    struct ClientboundCommandSuggestionsPacket {
        transaction_id: VarInt,
        start: VarInt,
        length: VarInt,
        suggestions: List<CommandSuggestion>,
    }

    struct ClientboundCustomChatCompletionsPacket {
        action: ChatCompletionAction,
        entries: List<Text>,
    }

    struct ClientboundCustomReportDetailsPacket { details: List<ReportDetail> }

    struct ClientboundDeleteChatPacket { signature: MessageSignature }

    struct ClientboundGameTestHighlightPosPacket {
        absolute_pos: BlockPos,
        relative_pos: BlockPos,
    }

    struct ClientboundLightUpdatePacket { x: VarInt, z: VarInt, light_data: LightUpdateData }

    struct ClientboundPlaceGhostRecipePacket {
        container_id: VarInt,
        recipe_display: RecipeDisplayData,
    }

    struct ClientboundPlayerCombatEndPacket { duration: VarInt }

    struct ClientboundPlayerCombatEnterPacket {}

    struct ClientboundProjectilePowerPacket { id: VarInt, acceleration_power: Double }

    struct ClientboundRecipeBookSettingsPacket {
        crafting: RecipeBookTypeSettings,
        furnace: RecipeBookTypeSettings,
        blast_furnace: RecipeBookTypeSettings,
        smoker: RecipeBookTypeSettings,
    }

    struct ClientboundResetChatPacket {}

    /// Removes one resource pack, or all of them without an id
    struct ClientboundResourcePackPopPacket { id: Nullable<Id> }

    struct ClientboundServerDataPacket { motd: Component, icon_bytes: Nullable<ByteArray> }

    struct ClientboundSetSimulationDistancePacket { simulation_distance: VarInt }

    struct ClientboundTabListPacket { header: Component, footer: Component }

    struct ClientboundTagQueryPacket { transaction_id: VarInt, nbt: CompoundTag }

    struct ClientboundTestInstanceBlockStatus { status: Component, size: Nullable<Vec3i> }
}

// === Serverbound ===

fields! {
    struct TestInstanceBlockEntity {
        test: Nullable<Text>,
        size: Vec3i,
        rotation: VarInt,
        ignore_entities: Bool,
        status: VarInt,
        error_message: Nullable<Component>,
    }
}

packet! {
    struct ServerboundBlockEntityTagQueryPacket { transaction_id: VarInt, position: BlockPos }

    struct ServerboundChangeDifficultyPacket { difficulty: Difficulty }

    struct ServerboundChatAckPacket { offset: VarInt }

    struct ServerboundChatSessionUpdatePacket {
        session_id: Id,
        expires_at: Long,
        /// The RSA key in X.509 format
        public_key: ByteArray,
        key_signature: ByteArray,
    }

    struct ServerboundCommandSuggestionPacket { transaction_id: VarInt, text: Text }

    struct ServerboundEntityTagQuery { transaction_id: VarInt, entity_id: VarInt }

    struct ServerboundJigsawGeneratePacket {
        position: BlockPos,
        levels: VarInt,
        keep_jigsaws: Bool,
    }

    struct ServerboundLockDifficultyPacket { locked: Bool }

    struct ServerboundPlaceRecipePacket {
        container_id: VarInt,
        recipe: VarInt,
        use_max_items: Bool,
    }

    struct ServerboundRecipeBookSeenRecipePacket { recipe: VarInt }

    struct ServerboundSetTestBlockPacket { position: BlockPos, mode: VarInt, message: Text }

    struct ServerboundTeleportToEntityPacket { target: Id }

    struct ServerboundTestInstanceBlockActionPacket {
        pos: BlockPos,
        action: VarInt,
        data: TestInstanceBlockEntity,
    }
}

/// What the player looks at in the advancements screen
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerboundSeenAdvancementsPacket {
    OpenedTab(String),
    ClosedScreen,
}

impl MinecraftPacket for ServerboundSeenAdvancementsPacket {
    fn serialize(&self, buf: &mut BytesMut) {
        match self {
            Self::OpenedTab(tab_id) => {
                write_varint(buf, 0);
                write_string(buf, tab_id);
            }
            Self::ClosedScreen => write_varint(buf, 1),
        }
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self> {
        let opened = read_enum(buf, "advancement tab action", |id| match id {
            0 => Some(true),
            1 => Some(false),
            _ => None,
        })?;
        Ok(if opened {
            Self::OpenedTab(read_string(buf)?)
        } else {
            Self::ClosedScreen
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packets::exact::{fails, packet, POS, TEXT};
    use nbtx::Value as NbtValue;

    const UUID: [u8; 16] = [1; 16];

    #[test]
    fn chunk_biomes_have_x_in_the_low_half() {
        let packet: ClientboundChunksBiomesPacket =
            packet(&[1, 0xFF, 0xFF, 0xFF, 0xFE, 0, 0, 0, 5, 2, 7, 8]);
        assert_eq!(packet.chunks[0].position, ChunkPosition { x: 5, z: -2 });
        assert_eq!(packet.chunks[0].buffer, [7, 8]);
    }

    #[test]
    fn command_suggestions() {
        let bytes = [&[9, 1, 2, 2, 1, b'x', 0, 1, b'y', 1][..], &TEXT].concat();
        let packet: ClientboundCommandSuggestionsPacket = packet(&bytes);
        assert_eq!(
            (packet.transaction_id, packet.start, packet.length),
            (9, 1, 2)
        );
        assert_eq!(packet.suggestions[0].text, "x");
        assert_eq!(packet.suggestions[0].tooltip, None);
        assert!(packet.suggestions[1].tooltip.is_some());
    }

    #[test]
    fn chat_completions() {
        let read: ClientboundCustomChatCompletionsPacket = packet(&[2, 1, 1, b'x']);
        assert_eq!(read.action, ChatCompletionAction::Set);
        assert_eq!(read.entries, ["x"]);
        fails::<ClientboundCustomChatCompletionsPacket>(&[3, 0]);
    }

    #[test]
    fn report_details_have_a_limit() {
        let read: ClientboundCustomReportDetailsPacket = packet(&[1, 1, b'a', 1, b'b']);
        assert_eq!(
            (
                read.details[0].title.as_str(),
                read.details[0].description.as_str()
            ),
            ("a", "b")
        );
        let mut long = vec![1, 0x81, 1];
        long.extend([b'a'; 129]);
        long.extend([1, b'b']);
        fails::<ClientboundCustomReportDetailsPacket>(&long);
    }

    #[test]
    fn deleted_chat_has_an_id_or_a_signature() {
        let read: ClientboundDeleteChatPacket = packet(&[5]);
        assert_eq!(read.signature.id, 4);
        let read: ClientboundDeleteChatPacket = packet(&[&[0][..], &[7; 256]].concat());
        assert_eq!(read.signature.signature, Some([7; 256]));
    }

    #[test]
    fn light_update() {
        // Sky light of the sections 0 and 1, no block light, the empty masks have one long each
        let bytes = [
            &[1, 2][..],
            &[1, 0, 0, 0, 0, 0, 0, 0, 1],
            &[0],
            &[1, 0, 0, 0, 0, 0, 0, 0, 2],
            &[0],
            &[1, 3, 4, 5, 6],
            &[0],
        ]
        .concat();
        let read: ClientboundLightUpdatePacket = packet(&bytes);
        assert_eq!((read.x, read.z), (1, 2));
        assert_eq!(read.light_data.sky_light, [vec![4, 5, 6]]);
        assert!(read.light_data.block_light.is_empty());
    }

    #[test]
    fn ghost_recipe() {
        // Stonecutter recipe with three empty slots
        let read: ClientboundPlaceGhostRecipePacket = packet(&[7, 3, 0, 0, 0]);
        assert_eq!(read.container_id, 7);
        assert!(matches!(
            read.recipe_display,
            RecipeDisplayData::Stonecutter { .. }
        ));
    }

    #[test]
    fn small_clientbound_packets() {
        packet::<ClientboundDelimiterPacket>(&[]);
        packet::<ClientboundPlayerCombatEnterPacket>(&[]);
        packet::<ClientboundResetChatPacket>(&[]);
        assert_eq!(
            packet::<ClientboundPlayerCombatEndPacket>(&[0x80, 1]).duration,
            128
        );
        assert_eq!(
            packet::<ClientboundSetSimulationDistancePacket>(&[12]).simulation_distance,
            12
        );

        let read: ClientboundGameTestHighlightPosPacket = packet(&[POS, [0; 8]].concat());
        assert_eq!(read.absolute_pos, BlockPos::new(1, 2, 3));
        assert_eq!(read.relative_pos, BlockPos::new(0, 0, 0));

        let read: ClientboundProjectilePowerPacket = packet(&[3, 0x3F, 0xF0, 0, 0, 0, 0, 0, 0]);
        assert_eq!((read.id, read.acceleration_power), (3, 1.0));

        let read: ClientboundRecipeBookSettingsPacket = packet(&[1, 0, 0, 1, 1, 1, 0, 0]);
        assert!(read.crafting.open && !read.crafting.filtering);
        assert!(!read.furnace.open && read.furnace.filtering);
        assert!(read.blast_furnace.open && read.blast_furnace.filtering);
        assert!(!read.smoker.open && !read.smoker.filtering);

        assert_eq!(packet::<ClientboundResourcePackPopPacket>(&[0]).id, None);
        let read: ClientboundResourcePackPopPacket = packet(&[&[1][..], &UUID].concat());
        assert_eq!(read.id, Some(uuid::Uuid::from_bytes(UUID)));

        let read: ClientboundServerDataPacket = packet(&[&TEXT[..], &[1, 2, 8, 9]].concat());
        assert_eq!(read.icon_bytes, Some(vec![8, 9]));

        packet::<ClientboundTabListPacket>(&[TEXT, TEXT].concat());

        let read: ClientboundTestInstanceBlockStatus =
            packet(&[&TEXT[..], &[1, 1, 2, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F]].concat());
        assert_eq!(read.size, Some([1, 2, -1]));
    }

    #[test]
    fn tag_query_needs_a_compound() {
        assert!(packet::<ClientboundTagQueryPacket>(&[1, 0]).nbt.is_none());
        let read: ClientboundTagQueryPacket = packet(&[1, 10, 1, 0, 1, b'a', 5, 0]);
        assert!(matches!(read.nbt, Some(NbtValue::Compound(tag)) if tag.len() == 1));
        fails::<ClientboundTagQueryPacket>(&[1, 1, 5]);
    }

    #[test]
    fn small_serverbound_packets() {
        let read: ServerboundBlockEntityTagQueryPacket = packet(&[&[4][..], &POS].concat());
        assert_eq!(
            (read.transaction_id, read.position),
            (4, BlockPos::new(1, 2, 3))
        );
        assert_eq!(
            packet::<ServerboundChangeDifficultyPacket>(&[3]).difficulty,
            3
        );
        assert_eq!(packet::<ServerboundChatAckPacket>(&[6]).offset, 6);
        let read: ServerboundCommandSuggestionPacket = packet(&[2, 2, b'/', b'a']);
        assert_eq!((read.transaction_id, read.text.as_str()), (2, "/a"));
        let read: ServerboundEntityTagQuery = packet(&[1, 2]);
        assert_eq!((read.transaction_id, read.entity_id), (1, 2));
        let read: ServerboundJigsawGeneratePacket = packet(&[&POS[..], &[7, 1]].concat());
        assert_eq!((read.levels, read.keep_jigsaws), (7, true));
        assert!(packet::<ServerboundLockDifficultyPacket>(&[1]).locked);
        let read: ServerboundPlaceRecipePacket = packet(&[1, 0x80, 2, 1]);
        assert_eq!(
            (read.container_id, read.recipe, read.use_max_items),
            (1, 256, true)
        );
        assert_eq!(
            packet::<ServerboundRecipeBookSeenRecipePacket>(&[5]).recipe,
            5
        );
        let read: ServerboundSetTestBlockPacket = packet(&[&POS[..], &[2, 1, b'm']].concat());
        assert_eq!((read.mode, read.message.as_str()), (2, "m"));
        let read: ServerboundTeleportToEntityPacket = packet(&UUID);
        assert_eq!(read.target, uuid::Uuid::from_bytes(UUID));
    }

    #[test]
    fn chat_session_update() {
        let bytes = [&UUID[..], &[0, 0, 0, 0, 0, 0, 0, 9], &[2, 1, 2], &[1, 3]].concat();
        let read: ServerboundChatSessionUpdatePacket = packet(&bytes);
        assert_eq!(read.expires_at, 9);
        assert_eq!(read.public_key, [1, 2]);
        assert_eq!(read.key_signature, [3]);
    }

    #[test]
    fn seen_advancements() {
        let read: ServerboundSeenAdvancementsPacket = packet(&[0, 1, b'a']);
        assert_eq!(
            read,
            ServerboundSeenAdvancementsPacket::OpenedTab("a".into())
        );
        let read: ServerboundSeenAdvancementsPacket = packet(&[1]);
        assert_eq!(read, ServerboundSeenAdvancementsPacket::ClosedScreen);
        fails::<ServerboundSeenAdvancementsPacket>(&[2]);
    }

    #[test]
    fn test_instance_block_action() {
        let bytes = [&POS[..], &[3], &[1, 1, b't', 4, 5, 6, 2, 1, 1, 1], &TEXT].concat();
        let read: ServerboundTestInstanceBlockActionPacket = packet(&bytes);
        assert_eq!(read.action, 3);
        assert_eq!(read.data.test.as_deref(), Some("t"));
        assert_eq!(read.data.size, [4, 5, 6]);
        assert_eq!(
            (
                read.data.rotation,
                read.data.ignore_entities,
                read.data.status
            ),
            (2, true, 1)
        );
        assert!(read.data.error_message.is_some());
    }
}
