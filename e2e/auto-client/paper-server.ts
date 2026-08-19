/**
 * Paper Minecraft server manager — downloads and runs Paper server.
 *
 * No Docker needed. Downloads the Paper JAR via PaperMC API, sets up
 * minimal server config, and spawns Java. Designed for automated testing.
 *
 * Usage:
 *   bun run paper-server.ts start [--version VERSION] [--port PORT] [--dir DIR]
 *   bun run paper-server.ts stop
 *   bun run paper-server.ts status
 *
 * The server runs in the foreground by default. Use converge.sh which
 * manages it as a background process.
 */

import { spawn, execSync } from "child_process";
import { existsSync, mkdirSync, writeFileSync, readFileSync, unlinkSync } from "fs";
import { join } from "path";

const PAPER_API = "https://api.papermc.io/v2/projects/paper";
const DEFAULT_VERSION = "1.21.11"; // Must match Geyserite's Java protocol (774 = 1.21.11)
const DEFAULT_PORT = 25565;
const DEFAULT_DIR = join(import.meta.dirname ?? ".", ".paper-server");
const PID_FILE = join(DEFAULT_DIR, "paper.pid");

// --- PaperMC API ---

interface PaperVersions {
  versions: string[];
}

interface PaperBuilds {
  builds: { build: number; channel: string }[];
}

async function getLatestBuild(version: string): Promise<number> {
  const resp = await fetch(`${PAPER_API}/versions/${version}/builds`);
  if (!resp.ok) throw new Error(`Failed to fetch builds for ${version}: ${resp.statusText}`);
  const data = (await resp.json()) as PaperBuilds;
  // Get latest stable build, fall back to any build
  const stable = data.builds.filter((b) => b.channel === "default");
  const builds = stable.length > 0 ? stable : data.builds;
  return builds[builds.length - 1].build;
}

async function downloadPaper(version: string, build: number, destPath: string): Promise<void> {
  const filename = `paper-${version}-${build}.jar`;
  const url = `${PAPER_API}/versions/${version}/builds/${build}/downloads/${filename}`;

  console.log(`Downloading Paper ${version} build ${build}...`);
  console.log(`  URL: ${url}`);

  const resp = await fetch(url);
  if (!resp.ok) throw new Error(`Failed to download Paper: ${resp.statusText}`);

  const buffer = await resp.arrayBuffer();
  const bytes = new Uint8Array(buffer);

  // Bun and Node compatible write
  writeFileSync(destPath, bytes);
  console.log(`  Saved to: ${destPath} (${(bytes.length / 1024 / 1024).toFixed(1)} MB)`);
}

// --- Server setup ---

function setupServerDir(dir: string, port: number): void {
  mkdirSync(dir, { recursive: true });

  // Accept EULA
  writeFileSync(join(dir, "eula.txt"), "eula=true\n");

  // Minimal server.properties for testing
  writeFileSync(
    join(dir, "server.properties"),
    [
      "# Auto-generated for Geyserite testing",
      `server-port=${port}`,
      "online-mode=false",
      "enforce-secure-profile=false",
      "max-players=10",
      "view-distance=4",
      "simulation-distance=4",
      "motd=Geyserite E2E Test Server",
      "gamemode=survival",
      "difficulty=peaceful",
      "spawn-protection=0",
      "spawn-monsters=false",
      "spawn-animals=false",
      "spawn-npcs=false",
      "pvp=false",
      "enable-command-block=false",
      "generate-structures=false",
      "level-type=minecraft\\:flat",
      "level-seed=geyserite-test",
      "allow-flight=true",
      "",
    ].join("\n")
  );
}

// --- Server lifecycle ---

async function startServer(version: string, port: number, dir: string): Promise<void> {
  // Check Java
  try {
    execSync("java -version", { stdio: "pipe" });
  } catch {
    console.error("ERROR: Java not found. Install Java 21+ to run Paper.");
    process.exit(1);
  }

  // Check if already running
  if (isRunning()) {
    console.log(`Paper server already running (PID: ${readPid()})`);
    return;
  }

  // Setup directory
  setupServerDir(dir, port);

  // Find or download Paper JAR
  const jarPattern = new RegExp(`paper-${version.replace(".", "\\.")}-\\d+\\.jar`);
  const existing = existsSync(dir)
    ? (await import("fs")).readdirSync(dir).find((f: string) => jarPattern.test(f))
    : null;

  let jarPath: string;
  if (existing) {
    jarPath = join(dir, existing);
    console.log(`Using existing Paper JAR: ${jarPath}`);
  } else {
    const build = await getLatestBuild(version);
    jarPath = join(dir, `paper-${version}-${build}.jar`);
    await downloadPaper(version, build, jarPath);
  }

  // Start server
  console.log(`Starting Paper ${version} on port ${port}...`);
  const proc = spawn("java", ["-Xms512M", "-Xmx1G", "-jar", jarPath, "--nogui"], {
    cwd: dir,
    stdio: ["pipe", "pipe", "pipe"],
    detached: true,
  });

  // Save PID
  writeFileSync(PID_FILE, String(proc.pid));

  // Wait for "Done" message indicating server is ready
  return new Promise((resolve, reject) => {
    const timeout = setTimeout(() => {
      reject(new Error("Paper server did not start within 120 seconds"));
    }, 120000);

    let output = "";

    proc.stdout?.on("data", (data: Buffer) => {
      const text = data.toString();
      output += text;
      process.stderr.write(text); // Show server output

      if (text.includes("Done (") || output.includes("Done (")) {
        clearTimeout(timeout);
        console.log(`\nPaper server ready on port ${port} (PID: ${proc.pid})`);
        // Detach stdio so bun/Node event loop can exit
        proc.stdout?.destroy();
        proc.stderr?.destroy();
        proc.stdin?.destroy();
        proc.unref();
        resolve();
      }
    });

    proc.stderr?.on("data", (data: Buffer) => {
      process.stderr.write(data.toString());
    });

    proc.on("error", (err) => {
      clearTimeout(timeout);
      reject(err);
    });

    proc.on("exit", (code) => {
      clearTimeout(timeout);
      if (code !== 0) {
        reject(new Error(`Paper server exited with code ${code}`));
      }
    });
  });
}

function readPid(): number | null {
  try {
    return parseInt(readFileSync(PID_FILE, "utf-8").trim(), 10);
  } catch {
    return null;
  }
}

function isRunning(): boolean {
  const pid = readPid();
  if (!pid) return false;
  try {
    process.kill(pid, 0); // Signal 0 = check if process exists
    return true;
  } catch {
    // Process doesn't exist, clean up stale PID file
    try { unlinkSync(PID_FILE); } catch { /* ignore */ }
    return false;
  }
}

function stopServer(): void {
  const pid = readPid();
  if (!pid) {
    console.log("No Paper server PID file found.");
    return;
  }

  if (!isRunning()) {
    console.log("Paper server is not running (stale PID file cleaned up).");
    return;
  }

  console.log(`Stopping Paper server (PID: ${pid})...`);
  try {
    process.kill(pid, "SIGTERM");
    console.log("Sent SIGTERM. Waiting for graceful shutdown...");
    // Wait for the process to actually exit (up to 15s)
    const deadline = Date.now() + 15000;
    while (Date.now() < deadline) {
      try {
        process.kill(pid, 0);
        // Still alive — wait a bit
        execSync("sleep 0.5", { stdio: "pipe" });
      } catch {
        break; // Process gone
      }
    }
  } catch (err) {
    console.error(`Failed to stop server: ${err}`);
  }
  try { unlinkSync(PID_FILE); } catch { /* ignore */ }
}

function resetWorld(dir: string): void {
  const worldDir = join(dir, "world");
  const playerDataDir = join(dir, "world", "playerdata");

  // Stop server if running (world files are locked while server runs)
  if (isRunning()) {
    console.log("Stopping server before world reset...");
    stopServer();
  }

  if (existsSync(worldDir)) {
    console.log(`Deleting world directory: ${worldDir}`);
    const { rmSync } = require("fs");
    rmSync(worldDir, { recursive: true, force: true });
    console.log("World reset complete. Next server start will generate a fresh world.");
  } else {
    console.log("No world directory found — nothing to reset.");
  }
}

function showStatus(): void {
  if (isRunning()) {
    console.log(`Paper server is RUNNING (PID: ${readPid()})`);
  } else {
    console.log("Paper server is NOT RUNNING");
  }
}

// --- CLI ---

const command = process.argv[2];
const args = process.argv.slice(3);

function getCliArg(name: string, defaultVal: string): string {
  const idx = args.indexOf(`--${name}`);
  return idx >= 0 && args[idx + 1] ? args[idx + 1] : defaultVal;
}

switch (command) {
  case "start": {
    const version = getCliArg("version", DEFAULT_VERSION);
    const port = parseInt(getCliArg("port", String(DEFAULT_PORT)), 10);
    const dir = getCliArg("dir", DEFAULT_DIR);
    await startServer(version, port, dir);
    process.exit(0);
    break;
  }
  case "stop":
    stopServer();
    break;
  case "status":
    showStatus();
    break;
  case "reset-world": {
    const dir = getCliArg("dir", DEFAULT_DIR);
    resetWorld(dir);
    break;
  }
  default:
    console.log("Usage: bun run paper-server.ts {start|stop|status|reset-world} [--version VERSION] [--port PORT] [--dir DIR]");
    process.exit(1);
}
