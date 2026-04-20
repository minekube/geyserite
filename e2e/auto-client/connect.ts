/**
 * Programmatic Bedrock client for automated convergence testing.
 *
 * Connects to Geyserite the same way a real iOS/Android client would,
 * using bedrock-protocol (PrismarineJS) which handles the full RakNet +
 * encryption + login handshake. Reports exactly where the connection
 * stalls so the agent can diagnose and fix packet-by-packet.
 *
 * Usage:
 *   bun run connect.ts [--host HOST] [--port PORT] [--timeout MS]
 *
 * Output:
 *   - stderr: Real-time packet log (one line per P→C packet)
 *   - stdout: Final JSON result with status, packet list, and diagnosis
 *
 * Exit codes:
 *   0 = SUCCESS (client fully joined)
 *   1 = TIMEOUT/ERROR/DISCONNECT (connection failed)
 */

import bedrock from "bedrock-protocol";

// Parse CLI args
const args = process.argv.slice(2);
function getArg(name: string, defaultVal: string): string {
  const idx = args.indexOf(`--${name}`);
  return idx >= 0 && args[idx + 1] ? args[idx + 1] : defaultVal;
}

const HOST = getArg("host", "127.0.0.1");
const PORT = parseInt(getArg("port", "19132"), 10);
const TIMEOUT_MS = parseInt(getArg("timeout", "30000"), 10);
const USERNAME = getArg("username", "GeyseriteTest");

// Track all received packets with timestamps
interface PacketRecord {
  ts: number;
  name: string;
  /** Selected fields for diagnosis (not full payload) */
  summary?: Record<string, unknown>;
}

const startTime = Date.now();
const received: PacketRecord[] = [];
let clientRef: bedrock.Client | null = null;

function elapsed(): number {
  return Date.now() - startTime;
}

function output(result: Record<string, unknown>): void {
  console.log(JSON.stringify(result, (_k, v) => typeof v === "bigint" ? v.toString() : v));
}

function packetNames(): string[] {
  return received.map((r) => r.name);
}

// --- Create client ---

console.error(`[auto-client] Connecting to ${HOST}:${PORT} as ${USERNAME} (timeout: ${TIMEOUT_MS}ms)`);

const client = bedrock.createClient({
  host: HOST,
  port: PORT,
  username: USERNAME,
  offline: true, // matches auth-type: offline — no Xbox auth
  skipPing: true, // Skip ping — jsp-raknet crashes if ping callback is undefined
  raknetBackend: "jsp-raknet",
  useRaknetWorkers: false, // Avoid worker thread race conditions
  version: "1.21.130", // Must match Geyserite's supported protocol (898)
});

clientRef = client;

// --- Timeout ---

const timeout = setTimeout(() => {
  const lastPacket = received.length > 0 ? received[received.length - 1].name : "none";
  console.error(`[auto-client] TIMEOUT after ${TIMEOUT_MS}ms. Last packet: ${lastPacket}`);
  output({
    status: "TIMEOUT",
    elapsedMs: elapsed(),
    lastPacket,
    totalPackets: received.length,
    packets: packetNames(),
    diagnosis: diagnose(lastPacket),
  });
  cleanup(1);
}, TIMEOUT_MS);

// --- Packet handler ---

client.on("packet", (des: any) => {
  const name: string = des?.data?.name;
  const params: Record<string, unknown> | undefined = des?.data?.params;
  const record: PacketRecord = {
    ts: elapsed(),
    name: name ?? "unknown",
  };

  // Extract diagnostic fields for key packets
  if (name === "play_status" && params) {
    record.summary = { status: params.status };
  }
  if (name === "disconnect" && params) {
    record.summary = {
      message: params.message,
      reason: params.reason,
    };
  }
  if (name === "start_game" && params) {
    record.summary = {
      entity_id: String(params.runtime_entity_id),
      gamemode: params.gamemode,
      world_name: params.world_name,
    };
  }

  received.push(record);
  const summaryStr = record.summary
    ? " " + JSON.stringify(record.summary, (_k, v) => typeof v === "bigint" ? v.toString() : v)
    : "";
  console.error(`[${record.ts}ms] P→C: ${record.name}${summaryStr}`);

  // React to play_status(player_spawn) — send SetLocalPlayerAsInitialized
  // and declare full success
  if (name === "play_status" && params?.status === "player_spawn") {
    console.error(`[${elapsed()}ms] Got player_spawn — sending set_local_player_as_initialized`);
    try {
      client.queue("set_local_player_as_initialized", {
        runtime_entity_id: BigInt(0),
      });
    } catch (err) {
      console.error(`[${elapsed()}ms] Failed to send set_local_player_as_initialized: ${err}`);
    }
    output({
      status: "SUCCESS",
      elapsedMs: elapsed(),
      totalPackets: received.length,
      packets: packetNames(),
      milestone: "player_spawn",
    });
    cleanup(0);
    return;
  }

  // start_game means the server sent the world data — major milestone
  if (name === "start_game") {
    console.error(`[${elapsed()}ms] Got start_game — player is entering the world`);
  }
});

// --- Join event (bedrock-protocol considers the handshake complete) ---
// NOTE: The JOIN event fires at play_status(login_success), NOT when the
// player is fully in the world. We log it but keep waiting for start_game
// and play_status(player_spawn) which indicate full world entry.

client.on("join", () => {
  console.error(`[${elapsed()}ms] JOIN event — bedrock-protocol handshake complete (continuing to wait for full login)`);
});

// --- Error / disconnect handlers ---

client.on("error", (err: Error) => {
  const lastPacket = received.length > 0 ? received[received.length - 1].name : "none";
  console.error(`[${elapsed()}ms] ERROR: ${err.message}`);
  output({
    status: "ERROR",
    elapsedMs: elapsed(),
    error: err.message,
    errorStack: err.stack,
    lastPacket,
    totalPackets: received.length,
    packets: packetNames(),
    diagnosis: diagnose(lastPacket, err.message),
  });
  cleanup(1);
});

client.on("disconnect", (reason: { message?: string } | string) => {
  const msg = typeof reason === "string" ? reason : reason?.message ?? String(reason);
  const lastPacket = received.length > 0 ? received[received.length - 1].name : "none";
  console.error(`[${elapsed()}ms] DISCONNECTED: ${msg}`);
  output({
    status: "DISCONNECTED",
    elapsedMs: elapsed(),
    reason: msg,
    lastPacket,
    totalPackets: received.length,
    packets: packetNames(),
    diagnosis: diagnose(lastPacket),
  });
  cleanup(1);
});

client.on("close", () => {
  // Only handle if we haven't already output a result
  if (!cleanedUp) {
    const lastPacket = received.length > 0 ? received[received.length - 1].name : "none";
    console.error(`[${elapsed()}ms] CLOSED`);
    output({
      status: "CLOSED",
      elapsedMs: elapsed(),
      lastPacket,
      totalPackets: received.length,
      packets: packetNames(),
      diagnosis: diagnose(lastPacket),
    });
    cleanup(1);
  }
});

// --- Cleanup ---

let cleanedUp = false;

function cleanup(exitCode: number): void {
  if (cleanedUp) return;
  cleanedUp = true;
  clearTimeout(timeout);
  try {
    client.close();
  } catch {
    // ignore
  }
  setTimeout(() => process.exit(exitCode), 1000);
}

// --- Diagnosis engine ---

/**
 * Maps the last received packet to a likely problem area and fix location.
 * This helps the agent know exactly where to look when the connection stalls.
 */
function diagnose(lastPacket: string, error?: string): Record<string, string> {
  const diagnosisMap: Record<string, { problem: string; fixLocation: string }> = {
    none: {
      problem: "RakNet/connection level failure — no packets received at all",
      fixLocation: "bedrock-protocol-rs/ connection handling, RakNet layer",
    },
    network_settings: {
      problem: "Encryption handshake broken — client received NetworkSettings but handshake failed",
      fixLocation: "LoginEncryptionUtils port, session crypto setup",
    },
    server_to_client_handshake: {
      problem: "Client can't complete encryption handshake — JWT or key generation issue",
      fixLocation: "JWT/encryption key generation in login flow",
    },
    resource_packs_info: {
      problem: "Resource pack response handling broken",
      fixLocation: "ResourcePackPacketHandler, resource pack negotiation",
    },
    resource_pack_stack: {
      problem: "Missing StartGame packet after resource pack negotiation",
      fixLocation: "JavaLoginTranslator / StartGame construction",
    },
    start_game: {
      problem: "Missing post-StartGame packets (BiomeDefinitionList, CreativeContent, etc.)",
      fixLocation: "Check for BiomeDefinitionList, CreativeContent, AvailableEntityIdentifiers sending",
    },
    creative_content: {
      problem: "Missing PlayStatus(PlayerSpawn) — session state machine not advancing",
      fixLocation: "Session state machine, PlayStatus sending after dimension/chunk loading",
    },
    play_status: {
      problem: "Check play_status variant — login_success means stuck before resource packs, player_spawn means SUCCESS",
      fixLocation: "Resource pack negotiation or session state flow",
    },
  };

  const diagnosis = diagnosisMap[lastPacket] || {
    problem: `Connection stalled after receiving '${lastPacket}'`,
    fixLocation: `Find the packet handler/translator for the packet AFTER '${lastPacket}' in the login sequence`,
  };

  if (error) {
    // Add error context
    if (error.includes("serializ") || error.includes("decode") || error.includes("malformed")) {
      diagnosis.problem += " (packet serialization/encoding error)";
      diagnosis.fixLocation += " — check packet field encoding matches Bedrock protocol spec";
    }
  }

  return {
    ...diagnosis,
    hint: "Search Java Geyser: grep -r 'NextExpectedPacket' upstream/GeyserMC/Geyser/core/src/main/java/",
    reference: "upstream/GeyserMC/Geyser/core/src/main/java/org/geysermc/geyser/session/UpstreamPacketHandler.java",
  };
}
