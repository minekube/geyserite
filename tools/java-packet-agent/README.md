# Java Packet Capture Agent

A Java instrumentation agent that captures packets from Java Geyser with full raw data.

## Building

```bash
cd tools/java-packet-agent
./gradlew build
# Output: build/libs/java-packet-agent-1.0-SNAPSHOT.jar
```

## Usage

```bash
java -javaagent:java-packet-agent-1.0-SNAPSHOT.jar -jar Geyser-Standalone.jar
```

## Output

Captures are written to `captures/java-geyser-raw/` in JSONL format:

```json
{"ts":26549,"dir":"C→P","proto":"Bedrock","id":193,"name":"RequestNetworkSettings","state":"InGame","size":4,"data":"AAADAA=="}
```

Fields:
- `ts` - Timestamp in microseconds since session start
- `dir` - Direction: `C→P`, `P→C`, `P→S`, `S→P`
- `proto` - Protocol: `Bedrock` or `Java`
- `id` - Packet ID
- `name` - Packet class name
- `state` - Connection state
- `size` - Data size in bytes
- `data` - Base64-encoded packet data

## How It Works

The agent uses ByteBuddy to intercept key methods in Geyser:

1. **Bedrock Egress (P→C)**: `GeyserSession.sendUpstreamPacket()`
2. **Bedrock Ingress (C→P)**: `UpstreamSession.handle()`
3. **Java Egress (P→S)**: `GeyserSession.sendDownstreamPacket()`
4. **Java Ingress (S→P)**: Various packet handler `packetReceived()` methods
