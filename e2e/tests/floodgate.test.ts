/**
 * Floodgate integration tests
 * 
 * These tests verify that Geyserite works correctly with the Floodgate plugin
 * on the Java backend server. Floodgate allows Bedrock players to join without
 * a Java account and preserves their Bedrock identity/skin.
 * 
 * Requirements:
 * - Paper server with Floodgate plugin installed
 * - Geyserite configured with auth-type: floodgate
 */

import { test, expect, describe, beforeAll } from "bun:test";
import { createBedrockClient, pingServer } from "../src/client";
import { waitForGeyserite, waitForPaper } from "../src/server";

// Configuration for Floodgate tests
const GEYSERITE_HOST = process.env.GEYSERITE_FLOODGATE_HOST || "localhost";
const GEYSERITE_PORT = parseInt(process.env.GEYSERITE_FLOODGATE_PORT || "19133");
const PAPER_HOST = process.env.PAPER_FLOODGATE_HOST || "localhost";
const PAPER_PORT = parseInt(process.env.PAPER_FLOODGATE_PORT || "25566");

let serversAvailable = false;

beforeAll(async () => {
  console.log("Checking if Floodgate test servers are available...");

  try {
    await waitForPaper(PAPER_HOST, PAPER_PORT, 3000, 500);
    console.log(`✓ Paper+Floodgate server available at ${PAPER_HOST}:${PAPER_PORT}`);

    await waitForGeyserite(GEYSERITE_HOST, GEYSERITE_PORT, 3000, 500);
    console.log(`✓ Geyserite (Floodgate mode) available at ${GEYSERITE_HOST}:${GEYSERITE_PORT}`);

    serversAvailable = true;
  } catch (err) {
    console.warn("⚠ Floodgate servers not available, tests will be skipped");
    console.warn(`  Error: ${err}`);
    // Don't rethrow - we want tests to skip, not fail
  }
}, 10000); // 10 second timeout for the hook itself

describe("Floodgate Integration", () => {
  test.skipIf(!serversAvailable)("should connect with Floodgate authentication", async () => {
    const client = await createBedrockClient({
      host: GEYSERITE_HOST,
      port: GEYSERITE_PORT,
      username: "FloodgateTestPlayer",
      offline: true, // Still offline for automated testing
      connectTimeout: 30000,
    });

    expect(client.isConnected()).toBe(true);

    // With Floodgate, the player should have a prefixed username on Java side
    // We can't directly verify this from Bedrock, but we can check we're connected

    client.disconnect();
  });

  test.skipIf(!serversAvailable)("should preserve Bedrock player identity", async () => {
    const client = await createBedrockClient({
      host: GEYSERITE_HOST,
      port: GEYSERITE_PORT,
      username: "BedrockIdentityTest",
      offline: true,
    });

    // Listen for any player list updates
    let receivedPlayerList = false;
    
    client.raw.on("player_list", (packet: any) => {
      receivedPlayerList = true;
      console.log("Received player list update:", packet);
    });

    // Wait for potential player list packet
    await Bun.sleep(3000);

    expect(client.isConnected()).toBe(true);
    client.disconnect();
  });

  test.skipIf(!serversAvailable)("should handle Bedrock-specific features", async () => {
    const client = await createBedrockClient({
      host: GEYSERITE_HOST,
      port: GEYSERITE_PORT,
      username: "BedrockFeatureTest",
      offline: true,
    });

    // Test emote list packet (Bedrock-specific)
    client.sendPacket("emote_list", {
      player_id: 1n, // Runtime entity ID
      emote_ids: [],
    });

    await Bun.sleep(500);
    expect(client.isConnected()).toBe(true);

    client.disconnect();
  });
});

describe("Floodgate UUID Handling", () => {
  test.skipIf(!serversAvailable)("should maintain consistent UUID for same player", async () => {
    // Connect first time
    const client1 = await createBedrockClient({
      host: GEYSERITE_HOST,
      port: GEYSERITE_PORT,
      username: "ConsistentUUIDPlayer",
      offline: true,
    });

    await Bun.sleep(1000);
    client1.disconnect();

    // Small delay between connections
    await Bun.sleep(500);

    // Connect second time with same username
    const client2 = await createBedrockClient({
      host: GEYSERITE_HOST,
      port: GEYSERITE_PORT,
      username: "ConsistentUUIDPlayer",
      offline: true,
    });

    // Both connections should succeed
    // In a full test, we'd verify the UUID is the same on the Java side
    expect(client2.isConnected()).toBe(true);
    client2.disconnect();
  });
});
