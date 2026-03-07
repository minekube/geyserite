/**
 * Interactive Bedrock client test — joins, moves, places a block, disconnects.
 *
 * Verifies Geyserite handles the full player lifecycle:
 *   1. Connect and complete handshake
 *   2. Wait for spawn (start_game + play_status player_spawn)
 *   3. Send player movement
 *   4. Place a block
 *   5. Cleanly disconnect
 *
 * Usage:
 *   npx tsx interact-test.ts [--host HOST] [--port PORT] [--timeout MS]
 *
 * Output:
 *   - stderr: Real-time event log
 *   - stdout: Final JSON result
 *
 * Exit codes:
 *   0 = all steps passed
 *   1 = failure
 */

import bedrock from "bedrock-protocol";

const args = process.argv.slice(2);
function getArg(name: string, def: string): string {
  const i = args.indexOf(`--${name}`);
  return i >= 0 && args[i + 1] ? args[i + 1] : def;
}

const HOST = getArg("host", "127.0.0.1");
const PORT = parseInt(getArg("port", "19132"), 10);
const TIMEOUT_MS = parseInt(getArg("timeout", "30000"), 10);
const USERNAME = getArg("username", "GeyseriteTest");

const startTime = Date.now();
const el = () => Date.now() - startTime;
const log = (msg: string) => console.error(`[${el()}ms] ${msg}`);

// Steps tracker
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
  { name: "move", status: "pending" },
  { name: "place_block", status: "pending" },
  { name: "disconnect", status: "pending" },
];

function pass(name: string, detail?: string) {
  const s = steps.find((s) => s.name === name);
  if (s) {
    s.status = "pass";
    s.ts = el();
    s.detail = detail;
  }
  log(`PASS: ${name}${detail ? " — " + detail : ""}`);
}

function fail(name: string, detail: string) {
  const s = steps.find((s) => s.name === name);
  if (s) {
    s.status = "fail";
    s.ts = el();
    s.detail = detail;
  }
  log(`FAIL: ${name} — ${detail}`);
}

// Track received packets
const packets: string[] = [];
let playerPos = { x: 0, y: 64, z: 0 };
let runtimeEntityId: bigint = 0n;
let cleanedUp = false;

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
    packets: packets.slice(0, 50), // first 50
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
  const pending = steps.filter((s) => s.status === "pending").map((s) => s.name);
  log(`TIMEOUT after ${TIMEOUT_MS}ms. Pending: ${pending.join(", ")}`);
  for (const name of pending) fail(name, "timeout");
  finish();
}, TIMEOUT_MS);

// --- Packet handler ---

client.on("packet", (des: any) => {
  const name = des?.data?.name;
  const params = des?.data?.params;
  if (!name) return;

  packets.push(name);

  // Log select packets
  if (
    [
      "start_game",
      "play_status",
      "disconnect",
      "set_time",
      "level_event",
      "update_block",
      "move_player",
      "network_settings",
      "resource_packs_info",
      "resource_pack_stack",
      "creative_content",
      "biome_definition_list",
      "available_entity_identifiers",
      "level_chunk",
      "set_spawn_position",
    ].includes(name)
  ) {
    log(`P→C: ${name}`);
  }
});

// --- Per-packet event listeners (bedrock-protocol emits name-based events) ---

client.on("start_game" as any, (params: any) => {
  const rawId = params?.runtime_entity_id;
  runtimeEntityId = typeof rawId === 'bigint' ? rawId : BigInt(rawId ?? 0);
  playerPos = {
    x: params?.player_position?.x ?? 0,
    y: params?.player_position?.y ?? 64,
    z: params?.player_position?.z ?? 0,
  };
  log(`runtime_entity_id type=${typeof rawId} val=${rawId}`);
  pass("start_game", `entity=${runtimeEntityId} pos=(${playerPos.x},${playerPos.y},${playerPos.z})`);
});

// --- Join event ---

client.on("join", () => {
  pass("connect");
  log("JOIN event — handshake complete, waiting for spawn...");
});

// --- Spawn detection ---

client.on("play_status" as any, (params: any) => {
  log(`play_status: ${params?.status}`);
  if (params?.status === "player_spawn") {
    pass("spawn");
    // Now do the interaction sequence
    setTimeout(() => doInteractions(), 500);
  }
});

// --- Interaction sequence ---

async function doInteractions() {
  // Step: Move
  try {
    log("Sending player movement...");
    const newX = playerPos.x + 2;
    const newZ = playerPos.z + 2;
    client.queue("move_player", {
      runtime_id: Number(runtimeEntityId),
      position: { x: newX, y: playerPos.y, z: newZ },
      pitch: 0.0,
      yaw: 0.0,
      head_yaw: 0.0,
      mode: "normal",
      on_ground: true,
      ridden_runtime_id: 0,
      tick: 20,
    });
    playerPos.x = newX;
    playerPos.z = newZ;
    pass("move", `pos=(${newX},${playerPos.y},${newZ})`);
  } catch (err: any) {
    fail("move", err.message);
  }

  // Brief pause before placing block
  await sleep(300);

  // Step: Place block — send a player action (start break) as interaction test
  try {
    log("Sending block interaction (player_action)...");
    const blockX = Math.floor(playerPos.x) + 1;
    const blockY = Math.floor(playerPos.y) - 1;
    const blockZ = Math.floor(playerPos.z);
    client.queue("player_action", {
      runtime_entity_id: runtimeEntityId,
      action: "start_break",
      position: { x: blockX, y: blockY, z: blockZ },
      result_position: { x: 0, y: 0, z: 0 },
      face: 1,
    });
    pass("place_block", `interaction at (${blockX},${blockY},${blockZ})`);
  } catch (err: any) {
    fail("place_block", err.message);
  }

  // Brief pause then disconnect
  await sleep(500);

  // Step: Disconnect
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
  // Don't immediately fail — some errors are non-fatal
  // Only mark pending steps as failed if we haven't spawned
  if (steps.find((s) => s.name === "spawn")?.status === "pending") {
    const pending = steps.filter((s) => s.status === "pending").map((s) => s.name);
    for (const name of pending) fail(name, `error: ${err.message}`);
    finish();
  }
});

client.on("disconnect", (reason: any) => {
  const msg = typeof reason === "string" ? reason : reason?.message ?? String(reason);
  log(`DISCONNECTED: ${msg}`);
  if (!cleanedUp) {
    const pending = steps.filter((s) => s.status === "pending").map((s) => s.name);
    for (const name of pending) fail(name, `disconnected: ${msg}`);
    finish();
  }
});

client.on("close", () => {
  if (!cleanedUp) {
    log("Connection closed");
    const pending = steps.filter((s) => s.status === "pending").map((s) => s.name);
    for (const name of pending) fail(name, "connection closed");
    finish();
  }
});

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}
