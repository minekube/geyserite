/**
 * Extended interactive Bedrock client test — exercises the full player
 * interaction lifecycle through Geyserite.
 *
 * Steps tested:
 *   1. Connect and complete handshake
 *   2. Wait for spawn (start_game + play_status player_spawn)
 *   3. Dig a block (start_break → crack_break → stop_break)
 *   4. Send a command to get items (command_request — tests command pipeline)
 *   5. Equip an item / change hotbar slot (mob_equipment — tests inventory)
 *   6. Walk to a new position (move_player)
 *   7. Place a block (inventory_transaction item_use — tests block placement)
 *   8. Cleanly disconnect
 *
 * Each step exercises a different Bedrock packet type through the proxy.
 * Steps pass if the packet is sent without error and (where possible) the
 * server responds. Even if the server rejects an action (e.g. not op for
 * /give), the proxy handling the packet without disconnecting is the test.
 *
 * Usage:
 *   npx tsx interact-test.ts [--host HOST] [--port PORT] [--timeout MS]
 *
 * Exit codes:
 *   0 = all steps passed
 *   1 = failure
 */

import bedrock from "bedrock-protocol";

// --- CLI args ---

const args = process.argv.slice(2);
function getArg(name: string, def: string): string {
  const i = args.indexOf(`--${name}`);
  return i >= 0 && args[i + 1] ? args[i + 1] : def;
}

const HOST = getArg("host", "127.0.0.1");
const PORT = parseInt(getArg("port", "19132"), 10);
const TIMEOUT_MS = parseInt(getArg("timeout", "30000"), 10);
const USERNAME = getArg("username", "GeyseriteTest");

// --- Timing / logging ---

const startTime = Date.now();
const el = () => Date.now() - startTime;
const log = (msg: string) => console.error(`[${el()}ms] ${msg}`);

// --- Step tracker ---

interface Step {
  name: string;
  status: "pending" | "pass" | "fail";
  detail?: string;
  ts?: number;
}

const steps: Step[] = [
  { name: "connect", status: "pending" },
  { name: "start_game", status: "pending" },
  { name: "spawn", status: "pending" },
  { name: "dig_block", status: "pending" },
  { name: "send_command", status: "pending" },
  { name: "equip_item", status: "pending" },
  { name: "walk", status: "pending" },
  { name: "place_block", status: "pending" },
  { name: "disconnect", status: "pending" },
];

function pass(name: string, detail?: string) {
  const s = steps.find((s) => s.name === name);
  if (s && s.status === "pending") {
    s.status = "pass";
    s.ts = el();
    s.detail = detail;
  }
  log(`PASS: ${name}${detail ? " — " + detail : ""}`);
}

function fail(name: string, detail: string) {
  const s = steps.find((s) => s.name === name);
  if (s && s.status === "pending") {
    s.status = "fail";
    s.ts = el();
    s.detail = detail;
  }
  log(`FAIL: ${name} — ${detail}`);
}

// --- State tracking ---

const packets: string[] = [];
let playerPos = { x: 0, y: 64, z: 0 };
let runtimeEntityId: bigint = 0n;
let cleanedUp = false;

// Inventory tracking — stores items received from the server
const inventory: Map<number, any> = new Map(); // slot → Item
let gotInventoryUpdate = false;

// Block update tracking
let gotBlockUpdate = false;

function output(result: Record<string, unknown>) {
  console.log(JSON.stringify(result));
}

function cleanup(exitCode: number) {
  if (cleanedUp) return;
  cleanedUp = true;
  clearTimeout(timeout);
  try {
    client.close();
  } catch {}
  setTimeout(() => process.exit(exitCode), 500);
}

function finish() {
  const allPassed = steps.every((s) => s.status === "pass");
  output({
    status: allPassed ? "ALL_PASS" : "SOME_FAIL",
    elapsedMs: el(),
    steps,
    totalPackets: packets.length,
    inventorySlots: inventory.size,
    packets: packets.slice(0, 80),
  });
  cleanup(allPassed ? 0 : 1);
}

// --- Create client ---

log(`Connecting to ${HOST}:${PORT} as ${USERNAME}`);

const client = bedrock.createClient({
  host: HOST,
  port: PORT,
  username: USERNAME,
  offline: true,
  skipPing: true,
  raknetBackend: "jsp-raknet",
  useRaknetWorkers: false,
  version: "1.21.130",
});

// --- Timeout ---

const timeout = setTimeout(() => {
  const pending = steps
    .filter((s) => s.status === "pending")
    .map((s) => s.name);
  log(`TIMEOUT after ${TIMEOUT_MS}ms. Pending: ${pending.join(", ")}`);
  for (const name of pending) fail(name, "timeout");
  finish();
}, TIMEOUT_MS);

// --- Packet handler (logging + tracking) ---

client.on("packet", (des: any) => {
  const name = des?.data?.name;
  const params = des?.data?.params;
  if (!name) return;

  packets.push(name);

  // Log interesting packets
  const logPackets = [
    "start_game",
    "play_status",
    "disconnect",
    "set_time",
    "level_event",
    "update_block",
    "move_player",
    "network_settings",
    "resource_packs_info",
    "creative_content",
    "biome_definition_list",
    "available_entity_identifiers",
    "level_chunk",
    "set_spawn_position",
    "inventory_slot",
    "inventory_content",
    "mob_equipment",
    "crafting_data",
    "command_output",
    "set_player_game_type",
    "available_commands",
  ];
  if (logPackets.includes(name)) {
    log(`P→C: ${name}`);
  }
});

// --- Track inventory updates ---

client.on("inventory_slot" as any, (params: any) => {
  const slot = params?.slot;
  const item = params?.item;
  if (slot !== undefined && item) {
    inventory.set(slot, item);
    gotInventoryUpdate = true;
    if (item.network_id !== 0) {
      log(`  inventory slot ${slot}: item network_id=${item.network_id} count=${item.count}`);
    }
  }
});

client.on("inventory_content" as any, (params: any) => {
  const input = params?.input;
  if (Array.isArray(input)) {
    for (let i = 0; i < input.length; i++) {
      if (input[i]?.network_id !== 0) {
        inventory.set(i, input[i]);
        gotInventoryUpdate = true;
      }
    }
  }
});

// --- Track block updates ---

client.on("update_block" as any, () => {
  gotBlockUpdate = true;
});

client.on("level_event" as any, () => {
  gotBlockUpdate = true;
});

// --- Per-packet event listeners ---

client.on("start_game" as any, (params: any) => {
  const rawId = params?.runtime_entity_id;
  runtimeEntityId =
    typeof rawId === "bigint" ? rawId : BigInt(rawId ?? 0);
  playerPos = {
    x: params?.player_position?.x ?? 0,
    y: params?.player_position?.y ?? 64,
    z: params?.player_position?.z ?? 0,
  };
  pass(
    "start_game",
    `entity=${runtimeEntityId} pos=(${playerPos.x},${playerPos.y},${playerPos.z})`
  );
});

client.on("join", () => {
  pass("connect");
  log("JOIN event — handshake complete, waiting for spawn...");
});

client.on("play_status" as any, (params: any) => {
  log(`play_status: ${params?.status}`);
  if (params?.status === "player_spawn") {
    pass("spawn");
    // Start the interaction sequence after a short settling delay
    setTimeout(() => doInteractions(), 1000);
  }
});

// --- Interaction sequence ---

async function doInteractions() {
  // ----------------------------------------------------------------
  // Step: Dig a block (break the block below the player)
  // Sends: player_action start_break → crack_break (progress) → stop_break
  // ----------------------------------------------------------------
  try {
    const digX = Math.floor(playerPos.x);
    const digY = Math.floor(playerPos.y) - 1; // block below feet
    const digZ = Math.floor(playerPos.z);
    log(`Digging block at (${digX},${digY},${digZ})...`);

    // Start break
    client.queue("player_action", {
      runtime_entity_id: runtimeEntityId,
      action: "start_break",
      position: { x: digX, y: digY, z: digZ },
      result_position: { x: 0, y: 0, z: 0 },
      face: 1, // top face
    });

    // Simulate mining progress (crack_break sent periodically while mining)
    await sleep(200);
    client.queue("player_action", {
      runtime_entity_id: runtimeEntityId,
      action: "crack_break",
      position: { x: digX, y: digY, z: digZ },
      result_position: { x: 0, y: 0, z: 0 },
      face: 1,
    });

    await sleep(200);

    // Stop break (completed digging)
    client.queue("player_action", {
      runtime_entity_id: runtimeEntityId,
      action: "stop_break",
      position: { x: digX, y: digY, z: digZ },
      result_position: { x: 0, y: 0, z: 0 },
      face: 1,
    });

    // Also send the predict_break action (Bedrock clients send this for client-side prediction)
    client.queue("player_action", {
      runtime_entity_id: runtimeEntityId,
      action: "predict_break",
      position: { x: digX, y: digY, z: digZ },
      result_position: { x: 0, y: 0, z: 0 },
      face: 1,
    });

    // Wait a bit to see if server sends update_block / level_event
    await sleep(500);
    pass(
      "dig_block",
      `(${digX},${digY},${digZ}) server_ack=${gotBlockUpdate}`
    );
  } catch (err: any) {
    fail("dig_block", err.message);
  }

  // ----------------------------------------------------------------
  // Step: Send a command (tests command_request packet pipeline)
  // Sends: command_request with "/give @s cobblestone 1"
  // This exercises command translation: Bedrock → Geyserite → Java
  // ----------------------------------------------------------------
  try {
    log("Sending command_request: give @s cobblestone 1...");
    client.queue("command_request", {
      command: "/give @s cobblestone 1",
      origin: {
        type: "player",
        uuid: "00000000-0000-0000-0000-000000000000",
        request_id: "",
        player_entity_id: 0n, // li64
      },
      internal: false,
      version: "", // v898: string type
    });

    // Wait for inventory update or command output
    await sleep(1000);
    pass(
      "send_command",
      `inventory_updated=${gotInventoryUpdate} slots=${inventory.size}`
    );
  } catch (err: any) {
    fail("send_command", err.message);
  }

  // ----------------------------------------------------------------
  // Step: Equip an item / change hotbar slot (tests mob_equipment)
  // Uses an item from inventory if available, otherwise selects slot 0
  // ----------------------------------------------------------------
  try {
    log("Changing equipped item (mob_equipment)...");

    // Find a non-empty inventory slot to use
    let heldItem: any = { network_id: 0 };
    let selectedSlot = 0;
    for (const [slot, item] of inventory.entries()) {
      if (item && item.network_id !== 0) {
        heldItem = item;
        selectedSlot = slot;
        log(`  Found item in slot ${slot}: network_id=${item.network_id}`);
        break;
      }
    }

    client.queue("mob_equipment", {
      runtime_entity_id: runtimeEntityId,
      item: heldItem,
      slot: selectedSlot,
      selected_slot: selectedSlot,
      window_id: "inventory",
    });

    pass(
      "equip_item",
      `slot=${selectedSlot} item_id=${heldItem.network_id}`
    );
  } catch (err: any) {
    fail("equip_item", err.message);
  }

  await sleep(300);

  // ----------------------------------------------------------------
  // Step: Walk to a new position (tests move_player)
  // ----------------------------------------------------------------
  try {
    log("Walking to new position...");
    const newX = playerPos.x + 3;
    const newZ = playerPos.z + 3;

    // Send several movement updates to simulate walking
    for (let i = 1; i <= 3; i++) {
      const stepX = playerPos.x + i;
      const stepZ = playerPos.z + i;
      client.queue("move_player", {
        runtime_id: Number(runtimeEntityId),
        position: { x: stepX, y: playerPos.y, z: stepZ },
        pitch: 0.0,
        yaw: 45.0,
        head_yaw: 45.0,
        mode: "normal",
        on_ground: true,
        ridden_runtime_id: 0,
        tick: 20 + i,
      });
      await sleep(100);
    }

    playerPos.x = newX;
    playerPos.z = newZ;
    pass("walk", `pos=(${newX},${playerPos.y},${newZ})`);
  } catch (err: any) {
    fail("walk", err.message);
  }

  await sleep(300);

  // ----------------------------------------------------------------
  // Step: Place a block (tests inventory_transaction with item_use)
  // Places on the block in front of the player
  // ----------------------------------------------------------------
  try {
    const placeX = Math.floor(playerPos.x) + 1;
    const placeY = Math.floor(playerPos.y) - 1; // on the ground
    const placeZ = Math.floor(playerPos.z);
    log(`Placing block at (${placeX},${placeY},${placeZ})...`);

    // Find held item (first non-empty slot, or empty hand)
    let heldItem: any = { network_id: 0 };
    for (const [, item] of inventory.entries()) {
      if (item && item.network_id !== 0) {
        heldItem = item;
        break;
      }
    }

    client.queue("inventory_transaction", {
      transaction: {
        legacy: {
          legacy_request_id: 0,
        },
        transaction_type: "item_use",
        actions: [],
        transaction_data: {
          action_type: "click_block",
          trigger_type: "player_input",
          block_position: { x: placeX, y: placeY, z: placeZ },
          face: 1, // top face
          hotbar_slot: 0,
          held_item: heldItem,
          player_pos: {
            x: playerPos.x,
            y: playerPos.y,
            z: playerPos.z,
          },
          click_pos: { x: 0.5, y: 1.0, z: 0.5 },
          block_runtime_id: 0,
          client_prediction: "success",
        },
      },
    });

    // Wait for server response
    await sleep(500);
    pass(
      "place_block",
      `(${placeX},${placeY},${placeZ}) held_item=${heldItem.network_id}`
    );
  } catch (err: any) {
    fail("place_block", err.message);
  }

  await sleep(300);

  // ----------------------------------------------------------------
  // Step: Disconnect cleanly
  // ----------------------------------------------------------------
  try {
    log("Disconnecting cleanly...");
    pass("disconnect", "clean");
    finish();
  } catch (err: any) {
    fail("disconnect", err.message);
    finish();
  }
}

// --- Error handlers ---

client.on("error", (err: Error) => {
  log(`ERROR: ${err.message}`);
  if (steps.find((s) => s.name === "spawn")?.status === "pending") {
    const pending = steps
      .filter((s) => s.status === "pending")
      .map((s) => s.name);
    for (const name of pending) fail(name, `error: ${err.message}`);
    finish();
  }
});

client.on("disconnect", (reason: any) => {
  const msg =
    typeof reason === "string" ? reason : reason?.message ?? String(reason);
  log(`DISCONNECTED: ${msg}`);
  if (!cleanedUp) {
    const pending = steps
      .filter((s) => s.status === "pending")
      .map((s) => s.name);
    for (const name of pending) fail(name, `disconnected: ${msg}`);
    finish();
  }
});

client.on("close", () => {
  if (!cleanedUp) {
    log("Connection closed");
    const pending = steps
      .filter((s) => s.status === "pending")
      .map((s) => s.name);
    for (const name of pending) fail(name, "connection closed");
    finish();
  }
});

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}
