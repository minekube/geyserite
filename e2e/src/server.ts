/**
 * Server management utilities for E2E tests
 * Handles Paper server and Geyserite process lifecycle
 */

import { $ } from "bun";

export interface ServerStatus {
  ready: boolean;
  host: string;
  port: number;
}

/**
 * Wait for Paper server to be ready (accepts connections)
 */
export async function waitForPaper(
  host = "localhost",
  port = 25565,
  timeout = 120000,
  pollInterval = 2000
): Promise<ServerStatus> {
  const start = Date.now();

  while (Date.now() - start < timeout) {
    try {
      // Try to connect via TCP to check if server is accepting connections
      const socket = await Bun.connect({
        hostname: host,
        port,
        socket: {
          data() {},
          open(socket) {
            socket.end();
          },
          close() {},
          error() {},
        },
      });
      socket.end();
      
      return { ready: true, host, port };
    } catch {
      // Server not ready yet, wait and retry
      await Bun.sleep(pollInterval);
    }
  }

  throw new Error(`Paper server not ready after ${timeout}ms`);
}

/**
 * Wait for Geyserite proxy to be ready
 */
export async function waitForGeyserite(
  host = "localhost",
  port = 19132,
  timeout = 60000,
  pollInterval = 1000
): Promise<ServerStatus> {
  const start = Date.now();

  while (Date.now() - start < timeout) {
    try {
      // For UDP (Bedrock), we try to ping
      const { pingServer } = await import("./client");
      await pingServer(host, port, 3000);
      return { ready: true, host, port };
    } catch {
      // Proxy not ready yet
      await Bun.sleep(pollInterval);
    }
  }

  throw new Error(`Geyserite proxy not ready after ${timeout}ms`);
}

/**
 * Check if Docker is available
 */
export async function checkDocker(): Promise<boolean> {
  try {
    await $`docker --version`.quiet();
    return true;
  } catch {
    return false;
  }
}

/**
 * Check if native Paper is available
 */
export async function checkNativePaper(): Promise<boolean> {
  try {
    const scriptPath = import.meta.dir + "/../scripts/native-paper.sh";
    await $`test -x ${scriptPath}`.quiet();
    return true;
  } catch {
    return false;
  }
}

/**
 * Start Paper server via Docker Compose
 */
export async function startPaperDocker(): Promise<void> {
  console.log("Starting Paper server via Docker...");
  await $`docker compose up -d paper`.cwd(import.meta.dir + "/..");
}

/**
 * Start Paper server natively (no Docker)
 */
export async function startPaperNative(): Promise<void> {
  console.log("Starting Paper server natively (no Docker)...");
  const scriptPath = import.meta.dir + "/../scripts/native-paper.sh";
  await $`${scriptPath} start`;
}

/**
 * Stop native Paper server
 */
export async function stopPaperNative(): Promise<void> {
  console.log("Stopping native Paper server...");
  const scriptPath = import.meta.dir + "/../scripts/native-paper.sh";
  await $`${scriptPath} stop`;
}

/**
 * Get native Paper server logs
 */
export async function getNativePaperLogs(): Promise<string> {
  const logPath = "/tmp/geyserite-e2e-paper/server.log";
  try {
    const file = await Bun.file(logPath);
    return await file.text();
  } catch {
    return "";
  }
}

/**
 * Clean native Paper server (delete /tmp data)
 */
export async function cleanPaperNative(): Promise<void> {
  console.log("Cleaning native Paper server...");
  const scriptPath = import.meta.dir + "/../scripts/native-paper.sh";
  await $`${scriptPath} clean`;
}

/**
 * Stop Docker containers
 */
export async function stopDocker(): Promise<void> {
  console.log("Stopping Docker containers...");
  await $`docker compose down`.cwd(import.meta.dir + "/..");
}

/**
 * Get Docker container logs
 */
export async function getDockerLogs(service: string): Promise<string> {
  const result = await $`docker compose logs ${service}`.cwd(import.meta.dir + "/..");
  return result.text();
}

export type ServerMode = "native" | "docker";

export interface ServerEnvironment {
  mode: ServerMode;
  paperHost: string;
  paperPort: number;
}

/**
 * Detect best server mode (prefer native on macOS for disk/performance)
 */
export async function detectServerMode(): Promise<ServerMode> {
  // Prefer native if available (lighter weight, no VM needed on macOS)
  if (await checkNativePaper()) {
    return "native";
  }

  // Fall back to Docker if available
  if (await checkDocker()) {
    return "docker";
  }

  throw new Error(
    "No server backend available. Need either Docker or native Paper script."
  );
}

/**
 * Start Paper server (auto-detect native vs Docker)
 */
export async function startPaper(mode?: ServerMode): Promise<ServerEnvironment> {
  const selectedMode = mode ?? (await detectServerMode());

  if (selectedMode === "native") {
    await startPaperNative();
  } else {
    await startPaperDocker();
  }

  return {
    mode: selectedMode,
    paperHost: "localhost",
    paperPort: 25565,
  };
}

/**
 * Stop Paper server
 */
export async function stopPaper(mode: ServerMode): Promise<void> {
  if (mode === "native") {
    await stopPaperNative();
  } else {
    await stopDocker();
  }
}

/**
 * Get Paper server logs
 */
export async function getPaperLogs(mode: ServerMode): Promise<string> {
  if (mode === "native") {
    return await getNativePaperLogs();
  } else {
    return await getDockerLogs("paper");
  }
}

export interface ProcessHandle {
  pid: number;
  kill: () => void;
  waitForExit: () => Promise<number>;
}

/**
 * Start Geyserite proxy process
 */
export async function startGeyserite(
  configPath?: string
): Promise<ProcessHandle> {
  const args = ["run", "-p", "geyserite-standalone"];
  
  if (configPath) {
    args.push("--", "--config", configPath);
  }

  const proc = Bun.spawn(["cargo", ...args], {
    cwd: import.meta.dir + "/../..",
    stdout: "pipe",
    stderr: "pipe",
    env: {
      ...process.env,
      RUST_LOG: process.env.RUST_LOG || "info",
    },
  });

  return {
    pid: proc.pid,
    kill: () => proc.kill(),
    waitForExit: async () => {
      const exitCode = await proc.exited;
      return exitCode;
    },
  };
}
