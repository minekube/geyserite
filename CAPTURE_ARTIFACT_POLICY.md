# Packet capture artifact policy

Packet payloads, decoded packet fields, transport errors, client identity, server
addresses, chat, skins, resource-pack locations, and authentication material are
secret by default. Capture and test tooling must not write them to persistent
outputs. They must never be committed or uploaded as artifacts. Existing
operational server/client logs are untrusted local diagnostics, not safe CI
artifacts.

## Allowed automated artifact

Automated runs may publish only JSONL records conforming to
[`trace-v2.schema.json`](crates/geyserite-debug/trace-v2.schema.json). Trace-v2 is
metadata-only:

- fixed schema/version and monotonic sequence;
- direction, protocol number, packet ID/name, state, and byte length;
- `classification: payload-redacted` and a redaction marker;
- optional bounded codec verdicts containing numeric offsets/counts only.

The payload must be removed before the asynchronous writer or logger boundary.
Every complete serialized line is secret-scanned immediately before output.
Detection is fail-closed and reports only a category, never matched text.

`packet-capture.mode: raw` and `packet-capture.mode: full` are retained only so
old configuration files produce an explicit startup error. They do not enable a
legacy writer. MessagePack output is likewise rejected.

## Prohibited outputs

The following are local diagnostics, not artifact sources:

- Java instrumentation under `upstream/java-instrumentation/`;
- the legacy `tools/java-packet-agent/` implementation;
- Geyserite, Paper, gophertunnel library, auto-client, and transport logs;
- packet dumps, pcaps, decoded structs, panic/error bodies, hex, base64, and raw
  JSONL captures.

The supported Java capture launcher and legacy golden converter abort until a
reviewed trace-v2 Java writer exists. Direct invocation of a legacy agent is not
supported. An exceptional raw investigation requires explicit authorization,
an isolated local environment, no personal account, no CI/artifact upload, and
destruction of the temporary data after use.

## Golden references

Protocol-898 fixtures formerly under
`crates/geyserite-test-harness/tests/golden_files/` were raw, lacked sufficient
provenance, and do not match the current Bedrock protocol 2168. They are removed
from the active tree and recorded in
`tests/quarantine/protocol-898/manifest.json`. Their old integration tests are
kept under the quarantine directory as non-executed migration material.

A future CI golden is acceptable only when all of these hold:

1. It was produced by the pinned Java Geyser revision and contains all four
   directions.
2. Its manifest pins Bedrock/Java protocol versions, upstream revisions, driver,
   Paper/world/scenario, capture schema, and artifact digest.
3. It contains trace-v2-safe data only and passes the secret scanner before
   leaving the capture process.
4. The loader rejects a missing, stale, mismatched, unscanned, or quarantined
   manifest. Authentication handshakes are regenerated, not replayed.

Metadata-only M0 traces cannot provide byte-exact replay. Restoring safe
allowlisted replay data and current Java parity belongs to M2 and must not be
claimed by this change.

## CI checks

At minimum, run:

```bash
cargo test -p geyserite-debug
cargo test -p geyserite-test-harness --test capture_artifact_policy
(cd e2e/gophertunnel-probe && go test ./...)
```

Artifact upload steps must use an explicit allowlist containing only validated
trace-v2 JSONL and bounded result summaries. Directory-wide uploads are forbidden.
