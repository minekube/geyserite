# Golden Files

This directory contains packet capture recordings from Java Geyser that serve as the reference for behavioral equivalence testing.

## Files

- `java_geyser_full_session.jsonl` - Complete login → spawn → gameplay session

## Recording New Golden Files

Recording requires a **real Bedrock client** (iOS/Android/Windows) to play through the login sequence. This captures authentic client behavior that we then replay in automated tests.

### Prerequisites

1. **Paper Server** - Minecraft 1.21.1 Java server
2. **Java Geyser** - Built with instrumentation agent
3. **Real Bedrock Client** - iOS/Android/Windows 10 Minecraft (you connect and play)

### Build Instrumentation Agent

```bash
cd upstream/java-instrumentation
mvn package
```

### Build Java Geyser

```bash
cd upstream/GeyserMC/Geyser
./gradlew build
```

### Start Paper Server

```bash
cd minecraft-server
java -jar paper-1.21.1-*.jar --nogui
```

### Start Java Geyser with Instrumentation

```bash
java -javaagent:upstream/java-instrumentation/target/packet-capture-agent.jar=captures/recording \
     -jar upstream/GeyserMC/Geyser/bootstrap/standalone/build/libs/Geyser-Standalone*.jar
```

### Record Session

1. Connect with Bedrock client (iOS recommended)
2. Complete login sequence
3. Wait for world to load fully
4. Move around a bit to capture gameplay packets
5. Disconnect

### Save Golden File

```bash
# Find the latest capture
ls -la captures/recording/

# Copy to golden files
cp captures/recording/session_*.jsonl \
   crates/geyserite-test-harness/tests/golden_files/java_geyser_full_session.jsonl
```

### Verify Recording

```bash
cargo test -p geyserite-test-harness --test equivalence_test -- test_golden_file_completeness --nocapture
```

## When to Re-record

Re-record golden files when:

1. **Test `test_validate_golden_with_java_geyser` fails** - Geyser protocol changed
2. **Upstream Geyser updates** - After bumping `upstream/GeyserMC/Geyser`
3. **Minecraft version changes** - New Bedrock/Java protocol version
4. **Missing packets detected** - Golden file doesn't have all 4 directions

## File Format

JSONL format, one packet per line:

```json
{"ts":26549,"dir":"C→P","proto":"Bedrock","id":193,"name":"RequestNetworkSettings","state":"Login","size":4,"data":[...]}
```

Fields:
- `ts` - Timestamp in microseconds since session start
- `dir` - Direction: `C→P`, `P→C`, `P→S`, `S→P`
- `proto` - Protocol: `Bedrock` or `Java`
- `id` - Packet ID
- `name` - Human-readable packet name
- `state` - Session state when captured
- `size` - Packet size in bytes
- `data` - Raw packet bytes as JSON array

## Required Packets

A valid golden file must contain:

### Critical Spawn Sequence (P→C)
- NetworkSettingsPacket
- ServerToClientHandshakePacket (if encryption enabled)
- PlayStatusPacket (LOGIN_SUCCESS)
- ResourcePacksInfoPacket
- ResourcePackStackPacket
- StartGamePacket
- BiomeDefinitionListPacket
- AvailableEntityIdentifiersPacket
- CreativeContentPacket
- LevelChunkPacket (100+ chunks)
- PlayStatusPacket (PLAYER_SPAWN)

### Spawn Confirmation (C→P)
- SetLocalPlayerAsInitializedPacket

If SetLocalPlayerAsInitialized is missing, the session did not complete successfully.
