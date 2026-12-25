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
| `GEYSERITE_LIVE_PAPER_PORT`, `GEYSERITE_LIVE_RCON_PORT` | The ports of the Paper server, 25580 and 25581 |
| `GEYSERITE_LIVE_LOAD_SECONDS` | How long the twenty players play, 180 |
| `GEYSERITE_LIVE_CLIENT_LOG` | What the clients log, such as `bedrock_protocol_rs=debug` |
| `RUST_LOG` | What the proxy logs. Its log is in `target/tmp/proxy.log` |

The clients are in `crates/geyserite-test-harness/src/client`, the scenarios in `tests/live` next to it.

### A network of servers

The same clients play on a network, with the proxy in front of Velocity or Gate, and two Paper
servers behind that which have as little in common as possible: game mode, view distance, resource
pack, data pack, dimensions, biomes, the ground.

```bash
cargo test -p geyserite-test-harness --test network                                # behind Velocity
GEYSERITE_NETWORK_FRONT=gate cargo test -p geyserite-test-harness --test network   # behind Gate
cargo test -p geyserite-test-harness --test network -- switch::                    # only some
```

| Scenarios | What they prove |
|-----------|-----------------|
| `switch::` | Players change the server while they ride, are dead, have a chest or a form open, load chunks, or are in any dimension, quickly and thirty times in a row. Nothing of the old server stays |
| `players::` | Floodgate brings the account and the address of the player to both servers, and refuses a wrong key. Eight players switch at the same time and see each other |
| `failures::` | A kick, or a server or the proxy going down, leads to the other server or to a reason that the player can read. Afterwards everybody can join again |

The containers are called `geyserite-proxy-*` (`e2e/network/docker-compose.yml`). All of Floodgate's
keys are made for the run and deleted afterwards. The players come through a load balancer that says
who they are with the PROXY protocol v2, and the proxy says the same to Velocity and Gate. Nothing is
sent to Mojang or to the servers of GeyserMC, so the upload of skins, which needs a checked Xbox
login, is not part of this.

| Variable | Description |
|----------|-------------|
| `GEYSERITE_NETWORK_FRONT` | `velocity` or `gate` |
| `GEYSERITE_NETWORK_JAVA_GEYSER` | The jar of the Java Geyser, which then plays instead of ours. A scenario that fails there, too, asks for more than the original does |
| `GEYSERITE_BIN`, `GEYSERITE_LIVE_KEEP_PAPER` | As above. The second one keeps the whole network |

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
