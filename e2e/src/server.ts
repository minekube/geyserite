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
 * Start Paper server via Docker Compose
 */
export async function startPaperDocker(): Promise<void> {
  console.log("Starting Paper server via Docker...");
  await $`docker compose up -d paper`.cwd(import.meta.dir + "/..");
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
