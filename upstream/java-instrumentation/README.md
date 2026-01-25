# Java Geyser Packet Capture Agent

Java agent for instrumenting Java Geyser to capture packet timelines in the same JSONL format as Rust Geyserite.

## Building

```bash
./gradlew build
```

Output: `build/libs/geyser-packet-capture-1.0.0.jar`

## Usage

### Run Java Geyser with Packet Capture

```bash
java -javaagent:path/to/geyser-packet-capture-1.0.0.jar=captures/java-geyser \
     -jar geyser-standalone.jar
```

### Arguments

The agent accepts an optional argument specifying the output directory:

```bash
-javaagent:agent.jar=<output-directory>
```

Default: `captures/java-geyser`

## Output Format

The agent produces JSONL files (one JSON object per line) compatible with Rust Geyserite:

```json
{"ts":21052,"dir":"C→P","proto":"Bedrock","id":193,"name":"RequestNetworkSettings","state":"...","size":4,"data":{...}}
{"ts":272205,"dir":"S→P","proto":"Java","id":1,"name":"LoginSuccess","state":"...","size":120,"data":{...}}
```

Files are named: `java_session_<uuid>_<timestamp>.jsonl`

## How It Works

The agent uses ByteBuddy to:
1. **Hook BedrockPacketTranslator** - Captures C→P (client to proxy) Bedrock packets
2. **Hook JavaPacketTranslator** - Captures S→P (server to proxy) Java packets
3. **Write JSONL** - Outputs packet timelines in real-time

## Limitations

- **Size field**: Currently placeholder (0) - would need actual packet serialization
- **P→C and P→S packets**: Not currently captured (need additional hooks for outbound packets)
- **Packet data**: Currently only captures metadata, not full packet contents

## Comparing with Rust Geyserite

Use the packet-diff tool to compare captures:

```bash
cd ../../tools/packet-diff
bun run src/cli.ts compare \
  ../../captures/java-geyser/java_session_xxx.jsonl \
  ../../captures/reference/iphone_login_sequence.jsonl \
  -o diff-report.html
```

## Future Enhancements

- Capture full packet data (requires packet serialization)
- Hook outbound packet handlers for P→C and P→S directions
- Add configurable filtering (exclude certain packet types)
- Capture performance metrics (packet processing time)
