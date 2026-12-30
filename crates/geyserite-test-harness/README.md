# Geyserite test harness

Players, servers and processes for the end-to-end tests. [`e2e/README.md`](../../e2e/README.md) says what each test
proves and how to run it.

- `src/client` is a Bedrock client over RakNet and NetherNet that keeps track of the world it is told about.
- `src/process.rs` starts the proxy and a Paper server.
- `src/compare` compares what the original Geyser and ours send in the same scene.
- `tests/hostile/server.rs` is a small Java server for tests that need no Paper, such as `tests/far`.
- `examples/swarm` lets many of these clients play at once.

Recordings of real packets are not allowed here, see
[what a trace may contain](../geyserite-debug/README.md#what-a-trace-may-contain).
