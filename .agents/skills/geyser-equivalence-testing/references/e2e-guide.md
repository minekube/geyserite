# Geyserite E2E Tests

> **Capture safety:** automated artifacts are restricted to metadata-only
> `geyserite.trace-v2`. Raw packet payloads, decoded fields, authentication data,
> and server/client logs must not be published. The protocol-898 goldens are
> quarantined and are not a CI reference. See `CAPTURE_ARTIFACT_POLICY.md`.

`e2e/README.md` says which tests there are, what each one proves and how to run it:

- `cargo test -p geyserite-test-harness --test live` is the main one. Clients in Rust play on a real
  Paper server through the proxy, over both transports and with every supported version.
- `e2e/tests/floodgate.test.ts` proves the login over Floodgate.

## A scenario for something new

Add it to the module in `crates/geyserite-test-harness/tests/live` that fits, and to the list in
`main.rs` there. Wait for what has to happen with `Client::until`, never for a fixed time. "Still
connected" proves nothing: check what the other side sees, on the Paper server with `Live::server_says` or with a
second client.

Don't use a client in JavaScript for that. The newest version that PrismarineJS `bedrock-protocol` knows is
older than the oldest one the proxy accepts. `e2e/auto-client` patches it and is only for quick looks at a
join.
