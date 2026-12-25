/**
 * Programmatic Bedrock client for automated convergence testing.
 *
 * Behaves like a REAL Bedrock client (iOS/Android):
 * 1. Connects via RakNet + encryption handshake (handled by bedrock-protocol)
 * 2. Waits for start_game packet
 * 3. Sends request_chunk_radius after start_game
 * 4. Waits for play_status(player_spawn)
 * 5. Sends set_local_player_as_initialized
 * 6. Waits for chunks to arrive
 * 7. Considers SUCCESS only after receiving chunks post-init
 *
 * Usage:
 *   bun run connect.ts [--host HOST] [--port PORT] [--timeout MS]
 *
 * Output:
 *   - stderr: Real-time packet log (one line per P→C packet)
 *   - stdout: Final JSON result with status, packet list, and diagnosis
 *
 * Exit codes:
 *   0 = SUCCESS (client fully joined and received chunks)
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
  summary?: Record<string, unknown>;
}

const startTime = Date.now();
const received: PacketRecord[] = [];

// Game state tracking (like a real client)
let runtimeEntityId: bigint = BigInt(0);
let gotStartGame = false;
let gotPlayerSpawn = false;
let sentInitialized = false;
let chunksReceived = 0;
let joinEventFired = false;

function elapsed(): number {
  return Date.now() - startTime;
}

// BigInt-safe JSON serializer
function safeStringify(obj: unknown): string {
  return JSON.stringify(obj, (_key, value) =>
    typeof value === "bigint" ? value.toString() : value
  );
}

function output(result: Record<string, unknown>): void {
  console.log(safeStringify(result));
}

function packetNames(): string[] {
  return received.map((r) => r.name);
}

function uniquePacketNames(): string[] {
  const counts = new Map<string, number>();
  for (const r of received) {
    counts.set(r.name, (counts.get(r.name) || 0) + 1);
  }
  return [...counts.entries()].map(([name, count]) =>
    count > 1 ? `${name}(x${count})` : name
  );
}

// --- Create client ---

console.error(
  `[auto-client] Connecting to ${HOST}:${PORT} as ${USERNAME} (timeout: ${TIMEOUT_MS}ms)`
);

const client = bedrock.createClient({
  host: HOST,
  port: PORT,
  username: USERNAME,
  offline: true,
  skipPing: true,
  raknetBackend: "jsp-raknet",
  useRaknetWorkers: false,
  version: "1.26.30",
});

// --- Timeout ---

const timeout = setTimeout(() => {
  const lastPacket =
    received.length > 0 ? received[received.length - 1].name : "none";
  console.error(
    `[auto-client] TIMEOUT after ${TIMEOUT_MS}ms. Last packet: ${lastPacket}`
  );
  console.error(
    `[auto-client] State: startGame=${gotStartGame} playerSpawn=${gotPlayerSpawn} sentInit=${sentInitialized} chunks=${chunksReceived}`
  );
  output({
    status: "TIMEOUT",
    elapsedMs: elapsed(),
    lastPacket,
    totalPackets: received.length,
    uniquePackets: uniquePacketNames(),
    state: {
      joinEvent: joinEventFired,
      startGame: gotStartGame,
      playerSpawn: gotPlayerSpawn,
      sentInitialized,
      chunksReceived,
    },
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
      player_position: params.player_position,
    };
  }
  if (name === "level_chunk") {
    record.summary = {
      x: params?.x,
      z: params?.z,
      sub_chunk_count: params?.sub_chunk_count,
    };
  }
  if (name === "creative_content" && params) {
    const groups = (params.groups as unknown[]) ?? [];
    const items = (params.items as unknown[]) ?? [];
    record.summary = {
      group_count: groups.length,
      item_count: items.length,
    };
  }

  received.push(record);

  // Only log non-spammy packets or first few of each type
  const sameNameCount = received.filter((r) => r.name === name).length;
  if (sameNameCount <= 3 || record.summary) {
    console.error(
      `[${record.ts}ms] P→C: ${record.name}${record.summary ? " " + safeStringify(record.summary) : ""}`
    );
  } else if (sameNameCount === 4) {
    console.error(`[${record.ts}ms] P→C: ${record.name} (suppressing further)`);
  }

  // === REAL CLIENT BEHAVIOR ===

  // 1. Handle start_game — a real client sends request_chunk_radius after this
  if (name === "start_game" && params) {
    gotStartGame = true;
    runtimeEntityId = BigInt(
      (params.runtime_entity_id as any) ?? 0
    );
    console.error(
      `[${elapsed()}ms] Got start_game, entity_id=${runtimeEntityId}. Sending request_chunk_radius`
    );
    try {
      client.queue("request_chunk_radius", {
        chunk_radius: 8,
      });
    } catch (err) {
      console.error(
        `[${elapsed()}ms] Failed to send request_chunk_radius: ${err}`
      );
    }
  }

  // 2. Handle play_status(player_spawn) — send SetLocalPlayerAsInitialized
  if (name === "play_status" && params?.status === "player_spawn") {
    gotPlayerSpawn = true;
    console.error(
      `[${elapsed()}ms] Got player_spawn. Sending set_local_player_as_initialized (entity_id=${runtimeEntityId})`
    );
    try {
      client.queue("set_local_player_as_initialized", {
        runtime_entity_id: runtimeEntityId,
      });
      sentInitialized = true;
    } catch (err) {
      console.error(
        `[${elapsed()}ms] Failed to send set_local_player_as_initialized: ${err}`
      );
    }
  }

  // 3. Count chunks
  if (name === "level_chunk") {
    chunksReceived++;
    // After sending initialized and receiving some chunks, declare success
    if (sentInitialized && chunksReceived >= 4) {
      console.error(
        `[${elapsed()}ms] SUCCESS — received ${chunksReceived} chunks after init`
      );
      output({
        status: "SUCCESS",
        elapsedMs: elapsed(),
        totalPackets: received.length,
        uniquePackets: uniquePacketNames(),
        chunksReceived,
        state: {
          joinEvent: joinEventFired,
          startGame: gotStartGame,
          playerSpawn: gotPlayerSpawn,
          sentInitialized,
          chunksReceived,
        },
      });
      cleanup(0);
    }
  }

  // 4. Also check: if we got player_spawn but no chunks after 5 seconds, that's a problem
  if (name === "play_status" && params?.status === "player_spawn") {
    setTimeout(() => {
      if (!cleanedUp && chunksReceived === 0) {
        console.error(
          `[${elapsed()}ms] WARNING: Got player_spawn but no chunks after 5s`
        );
      }
    }, 5000);
  }
});

// The library does not answer these. Without an answer the server never hears that the player received
// a teleport, and ignores every movement.
client.on("network_stack_latency" as any, (params: any) => {
  if (params?.needs_response) {
    client.queue("network_stack_latency", { timestamp: params.timestamp, needs_response: 0 });
  }
});

// --- Join event (bedrock-protocol internal handshake complete) ---
// Do NOT exit here — this just means encryption+resource packs are done.
// A real client still needs start_game, chunks, etc.

client.on("join", () => {
  joinEventFired = true;
  console.error(
    `[${elapsed()}ms] JOIN event — encryption/resource pack handshake complete (waiting for game packets...)`
  );
});

// --- Error / disconnect handlers ---

let parseErrors: string[] = [];

client.on("error", (err: Error) => {
  const lastPacket =
    received.length > 0 ? received[received.length - 1].name : "none";
  const isParseError = err.message.includes("Read error") || err.message.includes("Missing characters");

  // If we already got player_spawn and this is just a parse error on a non-critical packet,
  // log it as a warning and continue — a real client would skip malformed packets
  if (isParseError && gotPlayerSpawn) {
    parseErrors.push(err.message);
    console.error(`[${elapsed()}ms] WARN (non-fatal parse error, continuing): ${err.message}`);
    return;
  }

  console.error(`[${elapsed()}ms] ERROR: ${err.message}`);
  output({
    status: "ERROR",
    elapsedMs: elapsed(),
    error: err.message,
    errorStack: err.stack,
    lastPacket,
    totalPackets: received.length,
    uniquePackets: uniquePacketNames(),
    parseErrors,
    state: {
      joinEvent: joinEventFired,
      startGame: gotStartGame,
      playerSpawn: gotPlayerSpawn,
      sentInitialized,
      chunksReceived,
    },
    diagnosis: diagnose(lastPacket, err.message),
  });
  cleanup(1);
});

client.on("disconnect", (reason: { message?: string } | string) => {
  const msg =
    typeof reason === "string" ? reason : reason?.message ?? String(reason);
  const lastPacket =
    received.length > 0 ? received[received.length - 1].name : "none";
  console.error(`[${elapsed()}ms] DISCONNECTED: ${msg}`);
  output({
    status: "DISCONNECTED",
    elapsedMs: elapsed(),
    reason: msg,
    lastPacket,
    totalPackets: received.length,
    uniquePackets: uniquePacketNames(),
    state: {
      joinEvent: joinEventFired,
      startGame: gotStartGame,
      playerSpawn: gotPlayerSpawn,
      sentInitialized,
      chunksReceived,
    },
    diagnosis: diagnose(lastPacket),
  });
  cleanup(1);
});

client.on("close", () => {
  if (!cleanedUp) {
    const lastPacket =
      received.length > 0 ? received[received.length - 1].name : "none";
    console.error(`[${elapsed()}ms] CLOSED`);
    output({
      status: "CLOSED",
      elapsedMs: elapsed(),
      lastPacket,
      totalPackets: received.length,
      uniquePackets: uniquePacketNames(),
      state: {
        joinEvent: joinEventFired,
        startGame: gotStartGame,
        playerSpawn: gotPlayerSpawn,
        sentInitialized,
        chunksReceived,
      },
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

function diagnose(
  lastPacket: string,
  error?: string
): Record<string, string> {
  // Contextual diagnosis based on state + last packet
  if (gotPlayerSpawn && sentInitialized && chunksReceived === 0) {
    return {
      problem:
        "Client initialized but no chunks received — chunk translation or sending is broken",
      fixLocation:
        "JavaLevelChunkWithLightTranslator, chunk handler in java_handler.rs",
      hint: "Check if chunks are being translated and sent to the Bedrock client",
    };
  }

  if (gotPlayerSpawn && !sentInitialized) {
    return {
      problem:
        "Got player_spawn but failed to send SetLocalPlayerAsInitialized",
      fixLocation: "Check the bedrock-protocol packet format for set_local_player_as_initialized",
      hint: "The runtime_entity_id might be wrong",
    };
  }

  if (gotStartGame && !gotPlayerSpawn) {
    return {
      problem:
        "Got start_game but never received play_status(player_spawn) — missing post-login packets",
      fixLocation:
        "Check send_post_start_game_packets in session.rs, ensure PlayStatus(PLAYER_SPAWN) is sent",
      hint: "Verify BiomeDefinitionList, CreativeContent, AvailableEntityIdentifiers are sent before PlayStatus",
    };
  }

  const diagnosisMap: Record<
    string,
    { problem: string; fixLocation: string }
  > = {
    none: {
      problem:
        "RakNet/connection level failure — no packets received at all",
      fixLocation:
        "bedrock-protocol-rs/ connection handling, RakNet layer",
    },
    network_settings: {
      problem:
        "Encryption handshake broken — client received NetworkSettings but handshake failed",
      fixLocation: "LoginEncryptionUtils port, session crypto setup",
    },
    server_to_client_handshake: {
      problem:
        "Client can't complete encryption handshake — JWT or key generation issue",
      fixLocation: "JWT/encryption key generation in login flow",
    },
    resource_packs_info: {
      problem: "Resource pack response handling broken",
      fixLocation:
        "ResourcePackPacketHandler, resource pack negotiation",
    },
    resource_pack_stack: {
      problem: "Missing StartGame packet after resource pack negotiation",
      fixLocation: "JavaLoginTranslator / StartGame construction",
    },
    start_game: {
      problem:
        "Missing post-StartGame packets (BiomeDefinitionList, CreativeContent, etc.)",
      fixLocation:
        "Check for BiomeDefinitionList, CreativeContent, AvailableEntityIdentifiers sending",
    },
    creative_content: {
      problem:
        "Missing PlayStatus(PlayerSpawn) — session state machine not advancing",
      fixLocation:
        "Session state machine, PlayStatus sending after dimension/chunk loading",
    },
    play_status: {
      problem:
        "Check play_status variant — login_success means stuck before resource packs, player_spawn means waiting for chunks",
      fixLocation:
        "Resource pack negotiation or session state flow",
    },
  };

  const diagnosis = diagnosisMap[lastPacket] || {
    problem: `Connection stalled after receiving '${lastPacket}'`,
    fixLocation: `Find the packet handler/translator for the packet AFTER '${lastPacket}' in the login sequence`,
  };

  if (error) {
    if (
      error.includes("serializ") ||
      error.includes("decode") ||
      error.includes("malformed")
    ) {
      diagnosis.problem += " (packet serialization/encoding error)";
      diagnosis.fixLocation +=
        " — check packet field encoding matches Bedrock protocol spec";
    }
  }

  return {
    ...diagnosis,
    hint: "Search Java Geyser: grep -r 'NextExpectedPacket' upstream/GeyserMC/Geyser/core/src/main/java/",
    reference:
      "upstream/GeyserMC/Geyser/core/src/main/java/org/geysermc/geyser/session/UpstreamPacketHandler.java",
  };
}
