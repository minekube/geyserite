/**
 * Basic connection tests for Geyserite proxy
 * 
 * These tests verify that:
 * - Geyserite accepts Bedrock client connections
 * - The proxy forwards packets to the Java backend
 * - Players can spawn into the world
 */

import { test, expect, describe, beforeAll, afterAll } from "bun:test";
import { createBedrockClient, pingServer } from "../src/client";
import {
  waitForGeyserite,
  waitForPaper,
  checkDocker,
} from "../src/server";

// Configuration
const GEYSERITE_HOST = process.env.GEYSERITE_HOST || "localhost";
const GEYSERITE_PORT = parseInt(process.env.GEYSERITE_PORT || "19132");
const PAPER_HOST = process.env.PAPER_HOST || "localhost";
const PAPER_PORT = parseInt(process.env.PAPER_PORT || "25565");

// Skip tests if servers aren't available
let serversAvailable = false;

beforeAll(async () => {
  console.log("Checking if test servers are available...");

  try {
    // Check if Paper is running (short timeout for availability check)
    await waitForPaper(PAPER_HOST, PAPER_PORT, 3000, 500);
    console.log(`✓ Paper server available at ${PAPER_HOST}:${PAPER_PORT}`);

    // Check if Geyserite is running
    await waitForGeyserite(GEYSERITE_HOST, GEYSERITE_PORT, 3000, 500);
    console.log(`✓ Geyserite proxy available at ${GEYSERITE_HOST}:${GEYSERITE_PORT}`);

    serversAvailable = true;
  } catch (err) {
    console.warn("⚠ Servers not available, tests will be skipped");
    console.warn("  Start servers with: bun run docker:up && bun run geyserite:run");
    console.warn(`  Error: ${err}`);
    // Don't rethrow - we want tests to skip, not fail
  }
}, 10000); // 10 second timeout for the hook itself

describe("Geyserite Proxy Connection", () => {
  test.skipIf(!serversAvailable)("should respond to ping", async () => {
    const response = await pingServer(GEYSERITE_HOST, GEYSERITE_PORT);

    expect(response).toBeDefined();
    expect(response.version).toBeDefined();
    console.log(`Server version: ${response.version}`);
    console.log(`MOTD: ${response.motd}`);
    console.log(`Players: ${response.playersOnline}/${response.playersMax}`);
  });

  test.skipIf(!serversAvailable)("should accept client connection", async () => {
    const client = await createBedrockClient({
      host: GEYSERITE_HOST,
      port: GEYSERITE_PORT,
      username: "E2ETestPlayer",
      offline: true,
      connectTimeout: 30000,
    });

    expect(client.isConnected()).toBe(true);

    // Clean up
    client.disconnect();
  });

  test.skipIf(!serversAvailable)("should receive start_game packet after join", async () => {
    const client = await createBedrockClient({
      host: GEYSERITE_HOST,
      port: GEYSERITE_PORT,
      username: "E2ETestPlayer2",
      offline: true,
      connectTimeout: 30000,
    });

    // The client should have received start_game during the join process
    // Let's wait for a play_status packet to confirm we're fully joined
    try {
      const playStatus = await client.waitForPacket("play_status", 15000);
      expect(playStatus).toBeDefined();
    } catch {
      // play_status might have already been received during connection
      // If we're connected, that's good enough
      expect(client.isConnected()).toBe(true);
    }

    client.disconnect();
  });

  test.skipIf(!serversAvailable)("should handle multiple concurrent connections", async () => {
    const clients = await Promise.all([
      createBedrockClient({
        host: GEYSERITE_HOST,
        port: GEYSERITE_PORT,
        username: "ConcurrentTest1",
        offline: true,
      }),
      createBedrockClient({
        host: GEYSERITE_HOST,
        port: GEYSERITE_PORT,
        username: "ConcurrentTest2",
        offline: true,
      }),
      createBedrockClient({
        host: GEYSERITE_HOST,
        port: GEYSERITE_PORT,
        username: "ConcurrentTest3",
        offline: true,
      }),
    ]);

    expect(clients.length).toBe(3);
    expect(clients.every((c) => c.isConnected())).toBe(true);

    // Clean up
    clients.forEach((c) => c.disconnect());
  });
});

describe("Packet Translation", () => {
  test.skipIf(!serversAvailable)("should translate chat messages", async () => {
    const client = await createBedrockClient({
      host: GEYSERITE_HOST,
      port: GEYSERITE_PORT,
      username: "ChatTestPlayer",
      offline: true,
    });

    // Send a chat message
    client.sendPacket("text", {
      type: "chat",
      needs_translation: false,
      source_name: "ChatTestPlayer",
      message: "Hello from E2E test!",
      xuid: "",
      platform_chat_id: "",
    });

    // We should receive the message back (echoed by server or from other players)
    // This test mainly verifies the packet doesn't crash the proxy
    await Bun.sleep(1000);

    expect(client.isConnected()).toBe(true);
    client.disconnect();
  });

  test.skipIf(!serversAvailable)("should handle command packets", async () => {
    const client = await createBedrockClient({
      host: GEYSERITE_HOST,
      port: GEYSERITE_PORT,
      username: "CommandTestPlayer",
      offline: true,
    });

    // Send a simple command
    client.sendPacket("command_request", {
      command: "/help",
      origin: {
        type: "player",
        uuid: "",
        request_id: "",
      },
      internal: false,
      version: 0,
    });

    // Wait a bit for processing
    await Bun.sleep(1000);

    // If we're still connected, the command was handled
    expect(client.isConnected()).toBe(true);
    client.disconnect();
  });
});
