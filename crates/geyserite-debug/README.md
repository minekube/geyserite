# geyserite-debug

Writes which packets went through Geyserite, on both sides, without what was in them. It is only compiled
with the feature `packet-capture` of `geyserite-core`:

```yaml
advanced:
  packet-capture:
    enabled: true
    output_dir: captures
    filter:
      exclude_packets: [NetworkStackLatency]
```

Each session gets a file `trace_<time>_<number>.jsonl` with a line per packet:

```json
{"schema":"geyserite.trace-v2","v":2,"seq":1,"ts":0,"dir":"C→P","proto":"Bedrock","bedrock_protocol":2259,"id":193,"name":"RequestNetworkSettings","state":"WaitingForNetworkSettings","size":4,"classification":"payload-redacted","data":{"kind":"payload-removed","byte_length":4}}
```

`ts` are microseconds since the start of the session. `dir` is one of `C→P`, `P→C`, `P→S` and `S→P`, for client,
proxy and server. The fields are in [`timeline.rs`](src/timeline.rs).

## What a trace may contain

Packets have login tokens, names, addresses, chat and skins of real people. That is why a trace has
names, sizes and numbers of packets, but never their bytes or fields:

- The recorder removes the payload before a packet reaches the writer.
- The writer checks each line for secrets and stops if it finds one. The error names the kind, never the text.
- `mode: raw` and `mode: full` of old configs are refused at the start.

Packet dumps, pcaps, logs of servers and clients, and decoded packets never belong in the repository, in an
issue or in an artifact of a workflow. If one is needed to find a bug, record it with a made-up player on a
server of your own, and delete it afterwards. Tests that compare packets keep them in memory.
`tools/port-analyzer/tests/recordings.test.ts` looks for recordings in every file of the repository.
