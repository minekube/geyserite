# Geyserite E2E Tests

> **Capture safety:** automated artifacts are restricted to metadata-only
> `geyserite.trace-v2`. Raw packet payloads, decoded fields, authentication data,
> and server/client logs must not be published. The protocol-898 goldens are
> quarantined and are not a CI reference. See `CAPTURE_ARTIFACT_POLICY.md`.

End-to-end tests for the Geyserite proxy using PrismarineJS bedrock-protocol client.

## Purpose

These tests verify that Geyserite correctly:

- Accepts Bedrock client connections (without Xbox Live auth in test mode)
- Proxies packets to/from a real Java Edition backend (Paper server)
- Handles Floodgate authentication when the plugin is installed
- Maintains session state across the proxy boundary

## Stack

- **Runtime**: Bun (fast TypeScript runtime)
- **Test Framework**: bun:test (built-in)
- **Bedrock Client**: [bedrock-protocol](https://github.com/PrismarineJS/bedrock-protocol)
- **Backend Server**: Paper (Java Edition server)
- **Containerization**: Docker Compose for reproducible test environments

## Directory Structure

```
e2e/
├── AGENTS.md           # Concise always-loaded rules
├── package.json        # Dependencies
├── tsconfig.json       # TypeScript config
├── docker-compose.yml  # Paper server + Geyserite setup
├── src/
│   ├── client.ts       # Bedrock client wrapper
│   ├── server.ts       # Paper server management
│   └── geyserite.ts    # Geyserite process management
├── tests/
│   ├── connection.test.ts    # Basic proxy connection tests
│   ├── authentication.test.ts # Auth flow tests
│   ├── floodgate.test.ts     # Floodgate integration tests
│   └── packets.test.ts       # Packet translation tests
├── fixtures/
│   └── config/               # Test server configurations
└── docker/
    └── paper/                # Paper server Dockerfile + plugins
```

## Running Tests

### Quick Start (Recommended)

```bash
# Auto-setup everything (native Paper, no Docker needed on macOS)
./quick-start.sh

# Or force Docker mode
./quick-start.sh --docker
```

### Local Development (Native Mode - Recommended for macOS)

```bash
# Start native Paper server (no Docker, faster, lighter)
bun run paper:start
# or: ./scripts/native-paper.sh start

# Build Geyserite
cargo build -p geyserite-standalone

# Run tests
bun test

# View logs
bun run paper:logs

# Cleanup
bun run paper:stop
```

See `scripts/README.md` for full native Paper documentation.

### Local Development (Docker Mode)

```bash
# Start backend services (Paper server in Docker)
bun run docker:up

# Wait for Paper to be ready, then run tests
bun test

# Or run specific test file
bun test tests/connection.test.ts

# Cleanup
bun run docker:down
```

### CI (GitHub Actions)

Tests run automatically on PR and push to main. The workflow uses the **same `docker-compose.yml`**
as local development (not GitHub's `services:` block) for perfect local/CI parity:

1. Builds Geyserite from source
2. Runs `docker compose up -d paper` (identical to local)
3. Waits for health check to pass
4. Starts Geyserite proxy
5. Runs E2E test suite
6. Collects logs on failure
7. Cleans up with `docker compose down`

**Why Docker Compose over GitHub Services?**

- Identical config locally and in CI - no "works on my machine" bugs
- Proper health checks and startup ordering
- Same networking model (localhost ports)
- Full control over container lifecycle

## Test Scenarios

### 1. Basic Connection (No Auth)

- Connect Bedrock client to Geyserite proxy
- Verify handshake completes
- Verify player spawns in world

### 2. Paper Server (No Floodgate)

- `online-mode: false` on Paper
- Geyserite in `auth-type: offline` mode
- Tests basic packet translation

### 3. Paper Server + Floodgate

- Floodgate plugin installed on Paper
- Geyserite in `auth-type: floodgate` mode
- Tests Bedrock UUID/skin passthrough

### 4. Packet Translation

- Verify specific packets translate correctly
- Test edge cases (long chat, commands, etc.)

## Configuration

### Geyserite Test Config

```yaml
# config.yml for testing
bedrock:
  address: 0.0.0.0
  port: 19132

remote:
  address: localhost # Docker Paper server
  port: 25565
  auth-type: offline # or floodgate for those tests

# Disable auth for automated testing
xbox-auth: false
```

### Paper Server Config

```properties
# server.properties
online-mode=false
enforce-secure-profile=false
```

## Writing Tests

```typescript
import { test, expect, beforeAll, afterAll } from 'bun:test';
import { createBedrockClient } from '../src/client';
import { waitForGeyserite, waitForPaper } from '../src/server';

beforeAll(async () => {
  await waitForPaper();
  await waitForGeyserite();
});

test('bedrock client can connect through proxy', async () => {
  const client = await createBedrockClient({
    host: 'localhost',
    port: 19132,
    username: 'TestPlayer',
    offline: true,
  });

  // Wait for spawn
  const spawnEvent = await client.waitForPacket('start_game', 10000);
  expect(spawnEvent).toBeDefined();

  client.disconnect();
});
```

## Debugging

```bash
# Run with verbose logging
DEBUG=bedrock-protocol* bun test

# Run Geyserite with debug logs
RUST_LOG=debug cargo run -p geyserite-standalone

# Inspect Docker containers
docker compose logs -f paper
```

## Expanding Test Coverage

As the Geyserite port progresses, add E2E tests for newly ported features:

### Priority Test Areas

| Feature         | Test File           | When to Add                      |
| --------------- | ------------------- | -------------------------------- |
| Chat messages   | `chat.test.ts`      | After text translator works      |
| Commands        | `commands.test.ts`  | After command translator works   |
| Player movement | `movement.test.ts`  | After position translators work  |
| Inventory       | `inventory.test.ts` | After container translators work |
| Entity spawn    | `entities.test.ts`  | After entity system works        |
| Chunk loading   | `world.test.ts`     | After chunk translators work     |

### Test Pattern for New Features

```typescript
// tests/chat.test.ts
describe("Chat Translation", () => {
  test("client chat reaches Java server", async () => {
    const client = await createBedrockClient({ ... });

    client.sendPacket("text", {
      type: "chat",
      message: "Hello from Bedrock!",
      ...
    });

    // Verify no disconnect (message was handled)
    await Bun.sleep(1000);
    expect(client.isConnected()).toBe(true);

    client.disconnect();
  });

  test("server chat reaches Bedrock client", async () => {
    const client = await createBedrockClient({ ... });

    // Wait for any server broadcast (MOTD, join message, etc.)
    const textPacket = await client.waitForPacket("text", 10000);
    expect(textPacket).toBeDefined();

    client.disconnect();
  });
});
```

## Notes

- Tests use `offline: true` to skip Xbox Live authentication
- Paper server runs in `online-mode=false` for testing
- Each test should clean up its connections
- Timeouts are set generously for CI environments
- Run `bun test` locally before pushing to catch issues early
