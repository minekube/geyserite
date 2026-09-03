# geyserite-debug

Debugging and packet capture infrastructure for Geyserite.

## Overview

This crate provides systematic debugging tools for the Geyserite protocol translator, following the principle: **"Never debug a proxy in isolation. Always diff it against a known-good implementation."**

## Features

- **Metadata-only packet timelines** - Trace both protocol boundaries without persisting payloads
- **Fail-closed JSONL export** - Enforce trace-v2 and scan every line before disk I/O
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
    mode: summary  # the only accepted persistence mode
    output_dir: captures
    format: jsonl
    filter:
      include_packets: []  # Empty = all packets
      exclude_packets:
        - NetworkStackLatency  # High-frequency packets to reduce noise
    buffer_size: 1000
```

### Output Format

Packets are written to `{output_dir}/trace_{timestamp}_{process_sequence}.jsonl`.
The caller's session identifier is not copied into the filesystem path:

```json
{"schema":"geyserite.trace-v2","v":2,"seq":1,"ts":0,"dir":"C→P","proto":"Bedrock","bedrock_protocol":2168,"id":193,"name":"RequestNetworkSettings","state":"WaitingForNetworkSettings","size":4,"classification":"payload-redacted","data":{"kind":"payload-removed","byte_length":4}}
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
- `bedrock_protocol` - negotiated Bedrock protocol version
- `classification` - always `payload-redacted`
- `data` - redaction marker and original byte length; never packet contents

## Capture Modes

### Summary (Required)
Records the metadata-only trace-v2 shape. Raw bytes and decoded fields are removed
before the asynchronous writer queue.

### Full (Rejected)
Retained as a configuration enum only. Recorder initialization fails before file creation.

### Raw (Rejected)
Retained as a configuration enum only. Recorder initialization fails before file creation.

## Performance

- **Disabled (default)**: Zero overhead - code is not compiled
- **Enabled but not configured**: Minimal overhead from feature checks
- **Actively capturing**: <5% overhead in summary mode

## Integration with Debugging Workflow

This crate is designed to work with:

1. **Safe convergence diagnostics** - Compare packet metadata and codec verdicts
2. **Manual debugging tools** - Analyze captures with packet-diff CLI and TUI inspector
3. **CI regression detection** - Automatically detect protocol translation changes

See [`CAPTURE_ARTIFACT_POLICY.md`](../../CAPTURE_ARTIFACT_POLICY.md) for the
artifact trust boundary and golden-reference requirements.

## Architecture

- `timeline.rs` - Core data structures for packet timelines
- `recorder.rs` - Packet recording logic with filtering
- `writer.rs` - Async file writer with ring buffer
- `config.rs` - Configuration types
- `error.rs` - Error types

## Thread Safety

PacketRecorder uses `Arc` for shared ownership and is safe to use across async
tasks. Validation, payload removal, serialization, and secret scanning occur
before a record enters the asynchronous file writer.
