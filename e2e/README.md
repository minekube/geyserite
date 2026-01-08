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
