#!/usr/bin/env python3
"""
Fix packet IDs and merge Java Geyser capture files for golden file generation.

The Java instrumentation agent has a bug where packet IDs fall back to class name
hashes (e.g., 52049 instead of 58 for LevelChunkPacket). This script fixes the IDs
based on packet names and merges all capture files into one golden file.

IMPORTANT: This script also fixes the framed_base64 binary data which contains
the wrong packet IDs baked in. It re-encodes the frames with correct packet IDs.

Usage:
    python3 tools/fix_golden_capture.py \
        captures/java-geyser-raw/bedrock_session_*.jsonl \
        captures/java-geyser-raw/java_session_*.jsonl \
        > golden_files/java_geyser_full_session.jsonl
"""
import json
import sys
import os
import base64
from typing import Tuple, Optional

# Bedrock packet name -> correct ID mapping (CloudburstMC Protocol)
BEDROCK_PACKET_IDS = {
    "LoginPacket": 1,
    "PlayStatusPacket": 2,
    "ServerToClientHandshakePacket": 3,
    "ClientToServerHandshakePacket": 4,
    "DisconnectPacket": 5,
    "ResourcePacksInfoPacket": 6,
    "ResourcePackStackPacket": 7,
    "ResourcePackClientResponsePacket": 8,
    "TextPacket": 9,
    "SetTimePacket": 10,
    "StartGamePacket": 11,
    "AddPlayerPacket": 12,
    "AddEntityPacket": 13,
    "RemoveEntityPacket": 14,
    "AddItemEntityPacket": 15,
    "TakeItemEntityPacket": 17,
    "MoveEntityAbsolutePacket": 18,
    "MovePlayerPacket": 19,
    "UpdateBlockPacket": 21,
    "LevelEventPacket": 25,
    "EntityEventPacket": 27,
    "MobEffectPacket": 28,
    "UpdateAttributesPacket": 29,
    "InventoryTransactionPacket": 30,
    "MobEquipmentPacket": 31,
    "MobArmorEquipmentPacket": 32,
    "InteractPacket": 33,
    "PlayerActionPacket": 36,
    "SetEntityDataPacket": 39,
    "SetEntityMotionPacket": 40,
    "SetSpawnPositionPacket": 43,
    "AnimatePacket": 44,
    "RespawnPacket": 45,
    "ContainerOpenPacket": 46,
    "ContainerClosePacket": 47,
    "PlayerHotbarPacket": 48,
    "InventoryContentPacket": 49,
    "InventorySlotPacket": 50,
    "CraftingDataPacket": 52,
    "LevelChunkPacket": 58,
    "SetCommandsEnabledPacket": 59,
    "SetDifficultyPacket": 60,
    "SetPlayerGameTypePacket": 62,
    "PlayerListPacket": 63,
    "RequestChunkRadiusPacket": 69,
    "ChunkRadiusUpdatedPacket": 70,
    "GameRulesChangedPacket": 72,
    "AvailableCommandsPacket": 76,
    "CommandRequestPacket": 77,
    "SetTitlePacket": 88,
    "MoveEntityDeltaPacket": 111,
    "SetLocalPlayerAsInitializedPacket": 113,
    "AvailableEntityIdentifiersPacket": 119,
    "NetworkChunkPublisherUpdatePacket": 121,
    "BiomeDefinitionListPacket": 122,
    "LevelSoundEventPacket": 123,
    "ClientCacheStatusPacket": 128,
    "PlayerAuthInputPacket": 144,
    "CreativeContentPacket": 145,
    "ItemStackResponsePacket": 148,
    "ItemComponentPacket": 162,
    "SyncEntityPropertyPacket": 165,
    "UpdateAbilitiesPacket": 187,
    "UpdateAdventureSettingsPacket": 188,
    "DeathInfoPacket": 189,
    "RequestNetworkSettingsPacket": 193,
    "NetworkSettingsPacket": 194,
    "CameraPresetsPacket": 198,
    "UnlockedRecipesPacket": 199,
    "ServerboundLoadingScreenPacket": 200,
    "CameraAimAssistInstructionPacket": 321,
    "TrimDataPacket": 302,
}

# Java packet name -> correct ID mapping BY STATE
# IDs based on MCProtocolLib protocol version 774 (1.21.4)

JAVA_LOGIN_CLIENTBOUND_IDS = {
    "ClientboundLoginDisconnectPacket": 0,
    "ClientboundLoginHelloPacket": 1,
    "ClientboundLoginFinishedPacket": 2,
    "ClientboundLoginCompressionPacket": 3,
    "ClientboundCustomQueryPacket": 4,
    "ClientboundCookieRequestPacket": 5,
}

JAVA_LOGIN_SERVERBOUND_IDS = {
    "ServerboundLoginHelloPacket": 0,
    "ServerboundKeyPacket": 1,
    "ServerboundCustomQueryAnswerPacket": 2,
    "ServerboundLoginAcknowledgedPacket": 3,
    "ServerboundCookieResponsePacket": 4,
}

JAVA_CONFIGURATION_CLIENTBOUND_IDS = {
    "ClientboundCookieRequestPacket": 0,
    "ClientboundCustomPayloadPacket": 1,
    "ClientboundDisconnectPacket": 2,
    "ClientboundFinishConfigurationPacket": 3,
    "ClientboundKeepAlivePacket": 4,
    "ClientboundPingPacket": 5,
    # skip 6: ResetChat
    "ClientboundRegistryDataPacket": 7,
    # skip 8: ResourcePackPop
    "ClientboundResourcePackPushPacket": 9,
    "ClientboundStoreCookiePacket": 10,
    "ClientboundTransferPacket": 11,
    "ClientboundUpdateEnabledFeaturesPacket": 12,
    "ClientboundUpdateTagsPacket": 13,
    "ClientboundSelectKnownPacks": 14,  # Note: may appear without "Packet" suffix
    "ClientboundSelectKnownPacksPacket": 14,
    # skip 15: CustomReportDetails
    "ClientboundServerLinksPacket": 16,
    "ClientboundClearDialogPacket": 17,
    "ClientboundShowDialogConfigurationPacket": 18,
    "ClientboundCodeOfConductPacket": 19,
}

JAVA_CONFIGURATION_SERVERBOUND_IDS = {
    "ServerboundClientInformationPacket": 0,
    "ServerboundCookieResponsePacket": 1,
    "ServerboundCustomPayloadPacket": 2,
    "ServerboundFinishConfigurationPacket": 3,
    "ServerboundKeepAlivePacket": 4,
    "ServerboundPongPacket": 5,
    "ServerboundResourcePackResponsePacket": 6,
    "ServerboundSelectKnownPacksPacket": 7,
    "ServerboundSelectKnownPacks": 7,  # Without Packet suffix
    "ServerboundCustomClickActionPacket": 8,
    "ServerboundAcceptCodeOfConductPacket": 9,
}

JAVA_GAME_CLIENTBOUND_IDS = {
    # ID 0: Delimiter
    "ClientboundDelimiterPacket": 0,
    "ClientboundAddEntityPacket": 1,
    "ClientboundAnimatePacket": 2,
    "ClientboundAwardStatsPacket": 3,
    "ClientboundBlockChangedAckPacket": 4,
    "ClientboundBlockDestructionPacket": 5,
    "ClientboundBlockEntityDataPacket": 6,
    "ClientboundBlockEventPacket": 7,
    "ClientboundBlockUpdatePacket": 8,
    "ClientboundBossEventPacket": 9,
    "ClientboundChangeDifficultyPacket": 10,
    "ClientboundChunkBatchFinishedPacket": 11,
    "ClientboundChunkBatchStartPacket": 12,
    # skip 13: ChunksBiomes
    "ClientboundClearTitlesPacket": 14,
    # skip 15: CommandSuggestions
    "ClientboundCommandsPacket": 16,
    "ClientboundContainerClosePacket": 17,
    "ClientboundContainerSetContentPacket": 18,
    "ClientboundContainerSetDataPacket": 19,
    "ClientboundContainerSetSlotPacket": 20,
    # skip 21: CookieRequest
    "ClientboundCooldownPacket": 22,
    # skip 23: CustomChatCompletions
    "ClientboundCustomPayloadPacket": 24,
    "ClientboundDamageEventPacket": 25,
    # skip 26-31
    "ClientboundDisconnectPacket": 32,
    "ClientboundDisguisedChatPacket": 33,
    "ClientboundEntityEventPacket": 34,
    "ClientboundEntityPositionSyncPacket": 35,
    "ClientboundExplodePacket": 36,
    "ClientboundForgetLevelChunkPacket": 37,
    "ClientboundGameEventPacket": 38,
    # skip 39
    "ClientboundMountScreenOpenPacket": 40,
    "ClientboundHurtAnimationPacket": 41,
    "ClientboundInitializeBorderPacket": 42,
    "ClientboundKeepAlivePacket": 43,
    "ClientboundLevelChunkWithLightPacket": 44,
    "ClientboundLevelEventPacket": 45,
    "ClientboundLevelParticlesPacket": 46,
    # skip 47
    "ClientboundLoginPacket": 48,
    "ClientboundMapItemDataPacket": 49,
    "ClientboundMerchantOffersPacket": 50,
    "ClientboundMoveEntityPosPacket": 51,
    "ClientboundMoveEntityPosRotPacket": 52,
    "ClientboundMoveMinecartPacket": 53,
    "ClientboundMoveEntityRotPacket": 54,
    "ClientboundMoveVehiclePacket": 55,
    "ClientboundOpenBookPacket": 56,
    "ClientboundOpenScreenPacket": 57,
    "ClientboundOpenSignEditorPacket": 58,
    "ClientboundPingPacket": 59,
    # skip 60-61
    "ClientboundPlayerAbilitiesPacket": 62,
    "ClientboundPlayerChatPacket": 63,
    # skip 64-65
    "ClientboundPlayerCombatKillPacket": 66,
    "ClientboundPlayerInfoRemovePacket": 67,
    "ClientboundPlayerInfoUpdatePacket": 68,
    "ClientboundPlayerLookAtPacket": 69,
    "ClientboundPlayerPositionPacket": 70,
    "ClientboundPlayerRotationPacket": 71,
    "ClientboundRecipeBookAddPacket": 72,
    "ClientboundRecipeBookRemovePacket": 73,
    "ClientboundRecipeBookSettingsPacket": 74,
    "ClientboundRemoveEntitiesPacket": 75,
    "ClientboundRemoveMobEffectPacket": 76,
    "ClientboundResetScorePacket": 77,
    # skip 78
    "ClientboundResourcePackPushPacket": 79,
    "ClientboundRespawnPacket": 80,
    "ClientboundRotateHeadPacket": 81,
    "ClientboundSectionBlocksUpdatePacket": 82,
    "ClientboundSelectAdvancementsTabPacket": 83,
    "ClientboundServerDataPacket": 84,
    "ClientboundSetActionBarTextPacket": 85,
    "ClientboundSetBorderCenterPacket": 86,
    "ClientboundSetBorderLerpSizePacket": 87,
    "ClientboundSetBorderSizePacket": 88,
    "ClientboundSetBorderWarningDelayPacket": 89,
    "ClientboundSetBorderWarningDistancePacket": 90,
    # skip 91
    "ClientboundSetChunkCacheCenterPacket": 92,
    "ClientboundSetChunkCacheRadiusPacket": 93,
    "ClientboundSetCursorItemPacket": 94,
    "ClientboundSetDefaultSpawnPositionPacket": 95,
    "ClientboundSetDisplayObjectivePacket": 96,
    "ClientboundSetEntityDataPacket": 97,
    "ClientboundSetEntityLinkPacket": 98,
    "ClientboundSetEntityMotionPacket": 99,
    "ClientboundSetEquipmentPacket": 100,
    "ClientboundSetExperiencePacket": 101,
    "ClientboundSetHealthPacket": 102,
    "ClientboundSetHeldSlotPacket": 103,
    "ClientboundSetObjectivePacket": 104,
    "ClientboundSetPassengersPacket": 105,
    "ClientboundSetPlayerInventoryPacket": 106,
    "ClientboundSetPlayerTeamPacket": 107,
    "ClientboundSetScorePacket": 108,
    # skip 109
    "ClientboundSetSubtitleTextPacket": 110,
    "ClientboundSetTimePacket": 111,
    "ClientboundSetTitleTextPacket": 112,
    "ClientboundSetTitlesAnimationPacket": 113,
    "ClientboundSoundEntityPacket": 114,
    "ClientboundSoundPacket": 115,
    "ClientboundStartConfigurationPacket": 116,
    "ClientboundStopSoundPacket": 117,
    # skip 118
    "ClientboundSystemChatPacket": 119,
    # skip 120-121
    "ClientboundTakeItemEntityPacket": 122,
    "ClientboundTeleportEntityPacket": 123,
    # skip 124
    "ClientboundTickingStatePacket": 125,
    "ClientboundTickingStepPacket": 126,
    "ClientboundTransferPacket": 127,
    "ClientboundUpdateAdvancementsPacket": 128,
    "ClientboundUpdateAttributesPacket": 129,
    "ClientboundUpdateMobEffectPacket": 130,
    "ClientboundUpdateRecipesPacket": 131,
    "ClientboundUpdateTagsPacket": 132,
    # skip 133-136
    "ClientboundClearDialogPacket": 137,
    "ClientboundShowDialogGamePacket": 138,
}

JAVA_GAME_SERVERBOUND_IDS = {
    "ServerboundAcceptTeleportationPacket": 0,
    # skip 1
    "ServerboundSelectBundleItemPacket": 2,
    # skip 3
    "ServerboundChangeGameModePacket": 4,
    # skip 5
    "ServerboundChatCommandPacket": 6,
    # skip 7
    "ServerboundChatPacket": 8,
    # skip 9
    "ServerboundChunkBatchReceivedPacket": 10,
    "ServerboundClientCommandPacket": 11,
    "ServerboundClientTickEndPacket": 12,
    "ServerboundClientInformationPacket": 13,
    # skip 14
    "ServerboundConfigurationAcknowledgedPacket": 15,
    "ServerboundContainerButtonClickPacket": 16,
    "ServerboundContainerClickPacket": 17,
    "ServerboundContainerClosePacket": 18,
    "ServerboundContainerSlotStateChangedPacket": 19,
    "ServerboundCookieResponsePacket": 20,
    "ServerboundCustomPayloadPacket": 21,
    # skip 22
    "ServerboundEditBookPacket": 23,
    # skip 24
    "ServerboundInteractPacket": 25,
    # skip 26
    "ServerboundKeepAlivePacket": 27,
    # skip 28
    "ServerboundMovePlayerPosPacket": 29,
    "ServerboundMovePlayerPosRotPacket": 30,
    "ServerboundMovePlayerRotPacket": 31,
    "ServerboundMovePlayerStatusOnlyPacket": 32,
    "ServerboundMoveVehiclePacket": 33,
    "ServerboundPaddleBoatPacket": 34,
    "ServerboundPickItemFromBlockPacket": 35,
    "ServerboundPickItemFromEntityPacket": 36,
    # skip 37-38
    "ServerboundPlayerAbilitiesPacket": 39,
    "ServerboundPlayerActionPacket": 40,
    "ServerboundPlayerCommandPacket": 41,
    "ServerboundPlayerInputPacket": 42,
    "ServerboundPlayerLoadedPacket": 43,
    "ServerboundPongPacket": 44,
    "ServerboundRecipeBookChangeSettingsPacket": 45,
    # skip 46
    "ServerboundRenameItemPacket": 47,
    "ServerboundResourcePackResponsePacket": 48,
    # skip 49
    "ServerboundSelectTradePacket": 50,
    "ServerboundSetBeaconPacket": 51,
    "ServerboundSetCarriedItemPacket": 52,
    "ServerboundSetCommandBlockPacket": 53,
    "ServerboundSetCommandMinecartPacket": 54,
    # skip 55
    "ServerboundSetJigsawBlockPacket": 56,
    # skip 57-58
    "ServerboundSignUpdatePacket": 59,
    "ServerboundSwingPacket": 60,
    # skip 61-62
    "ServerboundUseItemOnPacket": 63,
    "ServerboundUseItemPacket": 64,
    "ServerboundCustomClickActionPacket": 65,
}


def read_varint(data: bytes, offset: int = 0) -> Tuple[int, int]:
    """
    Read a VarInt from bytes at the given offset.
    Returns (value, bytes_consumed).
    """
    value = 0
    shift = 0
    consumed = 0

    while True:
        if offset + consumed >= len(data):
            raise ValueError("VarInt extends past end of data")
        byte = data[offset + consumed]
        consumed += 1
        value |= (byte & 0x7F) << shift
        if (byte & 0x80) == 0:
            break
        shift += 7
        if shift > 35:
            raise ValueError("VarInt too large")

    return value, consumed


def write_varint(value: int) -> bytes:
    """Write a VarInt to bytes."""
    result = []
    while True:
        byte = value & 0x7F
        value >>= 7
        if value != 0:
            byte |= 0x80
        result.append(byte)
        if value == 0:
            break
    return bytes(result)


def fix_framed_base64(entry: dict, correct_id: int) -> Optional[str]:
    """
    Fix the framed_base64 field by replacing the wrong packet ID with the correct one.

    Format: [length varint][packet_id varint][data...]

    Returns the new base64-encoded frame, or None if it can't be fixed.
    """
    framed_b64 = entry.get("framed_base64", "")

    try:
        if not framed_b64:
            # Empty framed_base64 - generate new frame from payload_base64 or data
            payload = None
            if "payload_base64" in entry and entry["payload_base64"]:
                payload = base64.b64decode(entry["payload_base64"])
            elif "data" in entry and entry["data"]:
                payload = bytes(entry["data"])
            else:
                # No payload data - packet with just ID and no data
                payload = b''

            # Build frame: [length][packet_id][payload]
            new_id_bytes = write_varint(correct_id)
            new_inner = new_id_bytes + payload
            new_length_bytes = write_varint(len(new_inner))
            new_frame = new_length_bytes + new_inner
            return base64.b64encode(new_frame).decode('ascii')

        framed_data = base64.b64decode(framed_b64)

        if len(framed_data) == 0:
            # Empty frame data - generate from scratch
            new_id_bytes = write_varint(correct_id)
            new_length_bytes = write_varint(len(new_id_bytes))
            new_frame = new_length_bytes + new_id_bytes
            return base64.b64encode(new_frame).decode('ascii')

        # Parse the original frame
        orig_length, length_bytes = read_varint(framed_data, 0)
        inner_data = framed_data[length_bytes:]

        if len(inner_data) < 1:
            # No inner data after length - create minimal frame
            new_id_bytes = write_varint(correct_id)
            new_length_bytes = write_varint(len(new_id_bytes))
            new_frame = new_length_bytes + new_id_bytes
            return base64.b64encode(new_frame).decode('ascii')

        # Parse the wrong packet ID
        wrong_id, id_bytes = read_varint(inner_data, 0)
        payload = inner_data[id_bytes:]

        # Build new frame with correct packet ID
        new_id_bytes = write_varint(correct_id)
        new_inner = new_id_bytes + payload
        new_length_bytes = write_varint(len(new_inner))
        new_frame = new_length_bytes + new_inner

        return base64.b64encode(new_frame).decode('ascii')
    except Exception as e:
        print(f"Warning: Failed to fix framed_base64: {e}", file=sys.stderr)
        return None


class StateTracker:
    """Track Java protocol state transitions."""

    def __init__(self):
        self.state = "Login"  # Start in Login state

    def get_java_packet_id(self, name: str, direction: str) -> Optional[int]:
        """Get the correct packet ID for a Java packet based on current state."""
        is_serverbound = "Serverbound" in name or direction in ("P→S", "P\u2192S")

        if self.state == "Login":
            if is_serverbound:
                return JAVA_LOGIN_SERVERBOUND_IDS.get(name)
            else:
                return JAVA_LOGIN_CLIENTBOUND_IDS.get(name)
        elif self.state == "Configuration":
            if is_serverbound:
                return JAVA_CONFIGURATION_SERVERBOUND_IDS.get(name)
            else:
                return JAVA_CONFIGURATION_CLIENTBOUND_IDS.get(name)
        elif self.state == "Game":
            if is_serverbound:
                return JAVA_GAME_SERVERBOUND_IDS.get(name)
            else:
                return JAVA_GAME_CLIENTBOUND_IDS.get(name)

        return None

    def update_state(self, packet_name: str):
        """Update state based on packet transitions."""
        # LoginFinished signals transition to Configuration
        if "LoginFinished" in packet_name or "LoginSuccess" in packet_name:
            self.state = "Configuration"
        # FinishConfiguration signals transition to Game
        elif "FinishConfiguration" in packet_name:
            self.state = "Game"
        # StartConfiguration can signal re-entering Configuration from Game
        elif "StartConfiguration" in packet_name:
            self.state = "Configuration"


def fix_packet_id(entry: dict, state_tracker: StateTracker) -> dict:
    """Fix packet ID based on packet name and protocol state."""
    name = entry.get("name", "")
    proto = entry.get("proto", "")
    direction = entry.get("dir", "")

    if proto == "Bedrock":
        if name in BEDROCK_PACKET_IDS:
            entry["id"] = BEDROCK_PACKET_IDS[name]
    elif proto == "Java":
        correct_id = state_tracker.get_java_packet_id(name, direction)
        if correct_id is not None:
            old_id = entry.get("id")
            entry["id"] = correct_id

            # Also fix the framed_base64 data
            new_framed = fix_framed_base64(entry, correct_id)
            if new_framed is not None:
                entry["framed_base64"] = new_framed
                if old_id != correct_id:
                    print(f"Fixed {name}: id {old_id} -> {correct_id}, updated framed_base64", file=sys.stderr)

        # Update state after processing this packet
        state_tracker.update_state(name)

    return entry


def normalize_direction(entry: dict) -> dict:
    """Normalize direction strings."""
    d = entry.get("dir", "")
    # Handle unicode arrow variations
    d = d.replace("\u2192", "→")
    entry["dir"] = d
    return entry


def main():
    if len(sys.argv) < 2:
        print(__doc__, file=sys.stderr)
        sys.exit(1)

    all_entries = []
    files_processed = 0

    for filename in sys.argv[1:]:
        if not os.path.exists(filename):
            print(f"Warning: File not found: {filename}", file=sys.stderr)
            continue

        files_processed += 1
        with open(filename) as f:
            for line_num, line in enumerate(f, 1):
                if not line.strip():
                    continue
                try:
                    entry = json.loads(line)
                    all_entries.append(entry)
                except json.JSONDecodeError as e:
                    print(f"Warning: Invalid JSON at {filename}:{line_num}: {e}", file=sys.stderr)

    if files_processed == 0:
        print("Error: No files processed", file=sys.stderr)
        sys.exit(1)

    # Sort by timestamp first (before fixing IDs)
    all_entries.sort(key=lambda x: x.get("ts", 0))

    # Now process entries in order with state tracking
    state_tracker = StateTracker()
    fixed_entries = []

    for entry in all_entries:
        entry = normalize_direction(entry)
        entry = fix_packet_id(entry, state_tracker)
        fixed_entries.append(entry)

    # Output merged entries
    for entry in fixed_entries:
        print(json.dumps(entry))

    # Print summary to stderr
    directions = {}
    protos = {}
    for e in fixed_entries:
        d = e.get("dir", "unknown")
        p = e.get("proto", "unknown")
        directions[d] = directions.get(d, 0) + 1
        protos[p] = protos.get(p, 0) + 1

    print(f"\nProcessed {files_processed} files, {len(fixed_entries)} total packets", file=sys.stderr)
    print("Directions:", file=sys.stderr)
    for d, count in sorted(directions.items()):
        print(f"  {d}: {count}", file=sys.stderr)
    print("Protocols:", file=sys.stderr)
    for p, count in sorted(protos.items()):
        print(f"  {p}: {count}", file=sys.stderr)

if __name__ == "__main__":
    main()
