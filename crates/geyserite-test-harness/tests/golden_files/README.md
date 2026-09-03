# Active golden references

There is currently no CI-eligible packet golden.

The former protocol-898 captures were raw, potentially identity-bearing, and
stale relative to the current Bedrock protocol. They were removed from the
active tree. Their hashes and non-eligibility are recorded in
[`../quarantine/protocol-898/manifest.json`](../quarantine/protocol-898/manifest.json).

Do not copy JSONL, gzip, packet dumps, pcaps, decoded structures, or transport
logs into this directory. A replacement belongs to M2 and must satisfy
[`CAPTURE_ARTIFACT_POLICY.md`](../../../../CAPTURE_ARTIFACT_POLICY.md): trace-v2
safety, a current pinned Java Geyser source, all four directions, complete
provenance, and fail-closed manifest validation.

M0 deliberately disables the legacy replay tests. Their source remains under
`tests/quarantine/protocol-898/legacy-tests/` for migration only and is not
compiled by Cargo.
