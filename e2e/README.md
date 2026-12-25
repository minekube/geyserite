# Geyserite E2E Tests

End-to-end tests for the Geyserite Bedrock→Java proxy using [PrismarineJS bedrock-protocol](https://github.com/PrismarineJS/bedrock-protocol).

## Quick Start

```bash
# Install dependencies
bun install

# Start test servers (requires Docker)
bun run docker:up

# Wait for servers to be ready, then run tests
bun test

# Cleanup
bun run docker:down
```

## Requirements

- [Bun](https://bun.sh/) (v1.0+)
- [Docker](https://docker.com/) & Docker Compose
- Rust toolchain (for building Geyserite)

## Whole sessions on a real server

One command proves without a human that players can really play. Clients in Rust join a Paper server
through the proxy, over RakNet and NetherNet, and check everything they receive:

```bash
cargo test -p geyserite-test-harness --test live                  # all scenarios, about two minutes
cargo test -p geyserite-test-harness --test live -- chest horse   # only those with these in their names
cargo test -p geyserite-test-harness --test live -- load          # twenty players for three minutes
cargo test -p geyserite-test-harness --test live -- --list
```

It needs Docker and nothing else. It builds the proxy, starts it on free ports, and starts the
Paper server as the container `geyserite-e2e-paper` (`paper-live` in `docker-compose.yml`), which it
removes at the end. The logins are not checked, so nobody needs a Microsoft account.

| Scenarios | What they prove |
|-----------|-----------------|
| `join::` | Joining over both transports and with every version of the game, leaving, joining again at once and ten times in a row, resource packs, a client that vanishes |
| `players::` | Several players see each other with skin, name, equipment and movement. Abilities, operator level, inventory, health and position belong to the right one |
| `world::` | Chunks, block changes, breaking and placing, a chest, death and respawn, the Nether and the End, long teleports |
| `entities::` | Mobs, dropped items, item frames, armor stands, riding a horse, trading with a villager |
| `looks::` | Every type of entity in all its variants, almost a thousand, has the identifier, size, metadata, properties and equipment that the original Geyser sends, and disappears when it is removed |
| `events::` | The same for what happens to them: hurt, death, love, taming, totems, equipment, effects, riding, and what mobs do on their own |
| `talk::` | Chat, commands, dialogs that are answered as forms, a transfer to another server |
| `load::` | Twenty players join, walk, build and leave all the time. Nobody gets stuck and the memory does not grow. Only runs if it is named |

In every scenario each packet of the proxy has to be known, to decode completely, and to be written
again by our codec with the same bytes. It also has to make sense: no packet is about an entity that
the client has never seen. The log of the proxy has to stay free of errors, and nobody may stay on
the server.

| Variable | Description |
|----------|-------------|
| `GEYSERITE_BIN` | Another binary of the proxy instead of the one of this checkout |
| `GEYSERITE_LIVE_KEEP_PAPER` | Lets the Paper server run at the end and uses it again, which saves its start |
| `GEYSERITE_LIVE_PAPER_NAME` | The container of the Paper server, `geyserite-e2e-paper` |
| `GEYSERITE_LIVE_PAPER_PORT`, `GEYSERITE_LIVE_RCON_PORT` | The ports of the Paper server, 25580 and 25581 |
| `GEYSERITE_LIVE_LOAD_SECONDS` | How long the twenty players play, 180 |
| `GEYSERITE_LIVE_SERVER` | The address of another proxy in front of the same Paper server, where the clients join instead |
| `GEYSERITE_LIVE_RECORD` | Writes what `looks::` and `events::` see into their files instead of comparing it |
| `GEYSERITE_LIVE_SCENE` | Only the scenes of `events::` with this in what they summon, such as `warden` |
| `GEYSERITE_LIVE_CLIENT_LOG` | What the clients log, such as `bedrock_protocol_rs=debug` |
| `RUST_LOG` | What the proxy logs. Its log is in `target/tmp/proxy.log` |

What `looks::` and `events::` expect is in `looks.txt` and `events.txt` next to them. It comes from the
original Geyser, never from ours. To add an entity, write the line that summons it, start the
[build of Geyser](https://download.geysermc.org/v2/projects/geyser/versions/2.13.0/builds/1354/downloads/standalone)
that belongs to the ported commit with `auth-type: offline`, `validate-bedrock-login: false` and the
port of the Paper server, and record it:

```bash
GEYSERITE_LIVE_SERVER=127.0.0.1:19132 GEYSERITE_LIVE_RECORD=1 \
  cargo test -p geyserite-test-harness --test live -- looks events
```

The clients are in `crates/geyserite-test-harness/src/client`, the scenarios in `tests/live` next to it.

## Test Scenarios

| Test | Description | Backend |
|------|-------------|---------|
| `connection.test.ts` | Basic proxy connection, ping, packet handling | Paper (offline mode) |
| `floodgate.test.ts` | Floodgate authentication flow | Paper + Floodgate |

## Running Locally

### 1. Start Backend Servers

```bash
# Start Paper server (takes ~2 minutes first time)
bun run docker:up

# Check logs
bun run docker:logs
```

### 2. Start Geyserite

In a separate terminal:

```bash
# From repo root
cargo run -p geyserite-standalone -- --config e2e/fixtures/config/test-config.yml
```

### 3. Run Tests

```bash
bun test

# Or specific test file
bun test tests/connection.test.ts
```

## Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| `GEYSERITE_HOST` | `localhost` | Geyserite proxy host |
| `GEYSERITE_PORT` | `19132` | Geyserite proxy port |
| `PAPER_HOST` | `localhost` | Paper server host |
| `PAPER_PORT` | `25565` | Paper server port |
| `RUST_LOG` | `info` | Geyserite log level |
| `DEBUG` | - | Set `bedrock-protocol*` for client debug logs |

## CI/CD

Tests run automatically on GitHub Actions for every PR and push to main.

**Local/CI Parity**: The CI workflow uses the exact same `docker-compose.yml` as local development
(not GitHub's `services:` block), ensuring identical behavior across environments.

See `.github/workflows/e2e.yml` for the workflow configuration.

## Writing Tests

```typescript
import { test, expect } from "bun:test";
import { createBedrockClient } from "../src/client";

test("example test", async () => {
  const client = await createBedrockClient({
    host: "localhost",
    port: 19132,
    username: "TestPlayer",
    offline: true,
  });

  expect(client.isConnected()).toBe(true);
  
  // Wait for specific packet
  const packet = await client.waitForPacket("start_game", 10000);
  expect(packet).toBeDefined();

  client.disconnect();
});
```

## Troubleshooting

### Server Not Starting

```bash
# Check Docker logs
docker compose logs paper

# Check if port is in use
lsof -i :25565
lsof -i :19132
```

### Connection Timeouts

- Ensure Paper server is fully started (check health)
- Ensure Geyserite is running and listening
- Check firewall settings

### bedrock-protocol Issues

```bash
# Update to latest version
bun update bedrock-protocol

# Run with debug logging
DEBUG=bedrock-protocol* bun test
```
