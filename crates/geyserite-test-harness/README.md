# Geyserite test harness

This crate contains capture parsing, comparison, mock Bedrock/Java peers, and
replay orchestration. Its legacy replay tests and fixtures are not a current
equivalence gate.

## M0 capture safety boundary

Only metadata-only `geyserite.trace-v2` JSONL may be persisted or uploaded by
automated tests. Packet payloads and decoded fields are removed before the
writer boundary. See [`CAPTURE_ARTIFACT_POLICY.md`](../../CAPTURE_ARTIFACT_POLICY.md)
and the shared
[`trace-v2.schema.json`](../geyserite-debug/trace-v2.schema.json).

The former protocol-898 goldens contained raw packet bytes, did not carry enough
provenance, and do not match the current Bedrock protocol. They were removed
from the active tree. Their manifest and non-executed migration tests live under
`tests/quarantine/protocol-898/`; they must not be used as CI references.

M0 metadata traces are useful for packet order, IDs, directions, sizes, timing,
and bounded codec verdicts. They cannot prove byte-exact Java Geyser parity or
drive byte replay. A future replay corpus must be current, provenance-pinned,
secret-scanned, and based on an explicit safe-field allowlist.

## Active tests

```bash
cargo test -p geyserite-test-harness
```

The active policy test fails if the raw protocol-898 fixtures return or if their
quarantine is misrepresented as current/CI-eligible.
