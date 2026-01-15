# Native Paper Server for E2E Tests

Lightweight Paper server setup without Docker, using `/tmp` for minimal disk footprint.

## Why Native Mode?

**Docker on macOS requires a VM (Colima/Docker Desktop):**
- Heavy memory/CPU overhead
- Extra disk space for VM
- Slower startup times
- Network virtualization complexity

**Native mode runs Paper directly:**
- No VM needed
- Uses `/tmp` (auto-cleaned on reboot)
- Faster startup (15-30s vs 60s+)
- Direct localhost networking
- Minimal disk usage (~50MB for Paper jar + world)

## Usage

### Start Paper Server

```bash
# From e2e directory
bun run paper:start

# Or directly
./scripts/native-paper.sh start
```

**First run:**
- Downloads Paper 1.21.4 (~50MB)
- Generates minimal world
- Waits for "Done" in logs (~30s)

**Subsequent runs:**
- Reuses existing jar and world
- Starts in ~10s

### Stop Paper Server

```bash
bun run paper:stop
```

### Check Status

```bash
bun run paper:status
# Output:
# Paper server is running (PID: 12345)
# Server directory: /tmp/geyserite-e2e-paper
# Disk usage: 87M
```

### View Logs

```bash
bun run paper:logs
# Or:
tail -f /tmp/geyserite-e2e-paper/server.log
```

### Clean Up

```bash
bun run paper:clean
# Removes /tmp/geyserite-e2e-paper (jar, world, configs)
```

## Configuration

The script creates a minimal Paper server optimized for testing:

**server.properties:**
- `online-mode=false` - No Mojang auth
- `view-distance=4` - Minimal world loading
- `spawn-monsters=false` - No mob spawning
- `server-port=25565` - Standard port

**Performance optimizations:**
- 512M-1G heap (vs 2G+ default)
- Aggressive chunk GC
- Minimal simulation distance
- Disabled features (structures, animals, etc.)

## E2E Test Integration

Tests auto-detect and prefer native mode:

```typescript
import { startPaper, waitForPaper } from './src/server';

// Auto-detects: native if available, else Docker
const env = await startPaper();
await waitForPaper();

// Run tests...

await stopPaper(env.mode);
```

**Force native mode:**

```typescript
const env = await startPaper("native");
```

**Force Docker mode:**

```typescript
const env = await startPaper("docker");
```

## Requirements

- **Java 21+** - Paper 1.21.4 requires modern Java
- **curl** - For downloading Paper jar
- **~100MB disk** - Initial setup (jar + world)
- **~500MB RAM** - Paper process (tunable)

## Troubleshooting

### Java not found

```bash
# macOS (Homebrew)
brew install openjdk@21
sudo ln -sfn $(brew --prefix)/opt/openjdk@21/libexec/openjdk.jdk \
  /Library/Java/JavaVirtualMachines/openjdk-21.jdk

# Verify
java -version
```

### Port 25565 in use

```bash
# Find process using port
lsof -i :25565

# Kill it
kill <PID>
```

### Server won't start

```bash
# Check logs
cat /tmp/geyserite-e2e-paper/server.log

# Clean and retry
./scripts/native-paper.sh clean
./scripts/native-paper.sh start
```

### Out of disk space

```bash
# Clean Paper
./scripts/native-paper.sh clean

# Clean Rust build artifacts
cd .. && cargo clean

# Check disk usage
df -h /
```

## Comparison: Native vs Docker

| Feature | Native | Docker (Colima) |
|---------|--------|-----------------|
| First startup | 30s | 60s+ |
| Subsequent startup | 10s | 30s+ |
| Memory overhead | ~500MB | ~1GB (VM + container) |
| Disk usage | ~100MB | ~500MB (VM + image) |
| Cleanup | Instant | `docker compose down` |
| Networking | Direct localhost | Bridge network |
| macOS support | Direct | Requires VM |

## CI Usage

GitHub Actions (Linux) can use native mode too:

```yaml
- name: Setup Java
  uses: actions/setup-java@v4
  with:
    java-version: '21'

- name: Start Paper
  run: cd e2e && ./scripts/native-paper.sh start

- name: Run tests
  run: cd e2e && bun test

- name: Cleanup
  if: always()
  run: cd e2e && ./scripts/native-paper.sh stop
```

Faster than Docker on GitHub's runners.
