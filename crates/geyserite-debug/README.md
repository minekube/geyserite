# geyserite-debug

Debugging and packet capture infrastructure for Geyserite.

## Overview

This crate provides systematic debugging tools for the Geyserite protocol translator, following the principle: **"Never debug a proxy in isolation. Always diff it against a known-good implementation."**

## Features

- **Packet Timeline Recording** - Capture semantic packet data at both protocol boundaries (Bedrock ↔ Geyserite ↔ Java)
- **JSONL Export** - Human-readable, Git-friendly format for packet captures
- **Minimal Overhead** - Zero-cost when disabled via feature flag, <5% overhead when enabled
- **Configurable Filtering** - Include/exclude specific packet types to reduce noise

## Usage

### Enable in Cargo.toml

```toml
geyserite-core = { path = "../geyserite-core", features = ["packet-capture"] }
```

### Configure in config.yml

```yaml
advanced:
  packet-capture:
    enabled: true
    mode: summary  # full | summary | raw
    output_dir: captures
    format: jsonl
    filter:
      include_packets: []  # Empty = all packets
      exclude_packets:
        - NetworkStackLatency  # High-frequency packets to reduce noise
    buffer_size: 1000
```

### Output Format

Packets are written to `{output_dir}/{session_id}_{timestamp}.jsonl`:

```json
{"ts":0,"dir":"C→P","proto":"Bedrock","id":193,"name":"RequestNetworkSettings","state":"WaitingForNetworkSettings","size":8,"data":{"protocol_version":729}}
{"ts":1234,"dir":"P→C","proto":"Bedrock","id":194,"name":"NetworkSettings","state":"WaitingForLogin","size":16,"data":{"compression_threshold":512}}
{"ts":2456,"dir":"P→S","proto":"Java","id":0,"name":"JavaPacket_0x0","state":"Handshake","size":24,"data":{"size":24}}
```

### Data Structure

Each packet entry contains:
- `ts` - Timestamp in microseconds since session start (monotonic)
- `dir` - Direction: `C→P` (client to proxy), `P→C` (proxy to client), `P→S` (proxy to server), `S→P` (server to proxy)
- `proto` - Protocol: `Bedrock` or `Java`
- `id` - Packet ID
- `name` - Human-readable packet name
- `state` - Session/protocol state when packet was sent/received
- `size` - Packet size in bytes
- `data` - Packet data (varies by capture mode)

## Capture Modes

### Summary (Recommended)
Records only key fields from each packet. Low overhead, sufficient for most debugging.

### Full
Records complete deserialized packet data as JSON. Higher overhead, complete information.

### Raw
Records raw packet bytes. Minimal overhead, requires re-parsing for analysis.

## Performance

- **Disabled (default)**: Zero overhead - code is not compiled
- **Enabled but not configured**: Minimal overhead from feature checks
- **Actively capturing**: <5% overhead in summary mode

## Integration with Debugging Workflow

This crate is designed to work with:

1. **Automated golden file testing** - Compare packet sequences against known-good captures
2. **Manual debugging tools** - Analyze captures with packet-diff CLI and TUI inspector
3. **CI regression detection** - Automatically detect protocol translation changes

See `/path/to/geyserite/tmp/debug.md` for the full debugging methodology.

## Architecture

- `timeline.rs` - Core data structures for packet timelines
- `recorder.rs` - Packet recording logic with filtering
- `writer.rs` - Async file writer with ring buffer
- `config.rs` - Configuration types
- `error.rs` - Error types

## Thread Safety

PacketRecorder uses `Arc` for shared ownership and is safe to use across async tasks. The internal writer uses a bounded channel with async file I/O to prevent blocking the protocol handling.
