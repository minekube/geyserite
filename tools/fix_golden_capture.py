#!/usr/bin/env python3
"""
Fix packet IDs and merge Java Geyser capture files for golden file generation.

The Java instrumentation agent has a bug where packet IDs fall back to class name
hashes (e.g., 52049 instead of 58 for LevelChunkPacket). This script fixes the IDs
based on packet names and merges all capture files into one golden file.

Usage:
    python3 tools/fix_golden_capture.py \
        captures/java-geyser-raw/bedrock_session_*.jsonl \
        captures/java-geyser-raw/java_session_*.jsonl \
        > golden_files/java_geyser_full_session.jsonl
"""
import json
import sys
import os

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

def fix_packet_id(entry):
    """Fix packet ID based on packet name."""
    name = entry.get("name", "")
    if name in BEDROCK_PACKET_IDS:
        entry["id"] = BEDROCK_PACKET_IDS[name]
    return entry

def normalize_direction(entry):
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
                    entry = fix_packet_id(entry)
                    entry = normalize_direction(entry)
                    all_entries.append(entry)
                except json.JSONDecodeError as e:
                    print(f"Warning: Invalid JSON at {filename}:{line_num}: {e}", file=sys.stderr)

    if files_processed == 0:
        print("Error: No files processed", file=sys.stderr)
        sys.exit(1)

    # Sort by timestamp
    all_entries.sort(key=lambda x: x.get("ts", 0))

    # Output merged entries
    for entry in all_entries:
        print(json.dumps(entry))

    # Print summary to stderr
    directions = {}
    for e in all_entries:
        d = e.get("dir", "unknown")
        directions[d] = directions.get(d, 0) + 1

    print(f"\nProcessed {files_processed} files, {len(all_entries)} total packets", file=sys.stderr)
    print("Directions:", file=sys.stderr)
    for d, count in sorted(directions.items()):
        print(f"  {d}: {count}", file=sys.stderr)

if __name__ == "__main__":
    main()
