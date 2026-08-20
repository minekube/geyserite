/**
 * Mock Java Edition server using PrismarineJS minecraft-protocol.
 *
 * Replaces Paper server for automated testing. Handles the full Java
 * protocol handshake, login, and sends enough game data for a Bedrock
 * client to join through Geyserite.
 *
 * Usage:
 *   npx tsx mock-java-server.ts [--port PORT] [--version VERSION]
 *
 * This server:
 * - Accepts offline-mode connections (no Mojang auth)
 * - Sends login packet with proper dimension/registry data
 * - Sends player position
 * - Sends keepalives
 * - Sends a flat world with spawn chunks
 * - Logs all received packets from Geyserite for debugging
 */

import mc from "minecraft-protocol";
import mcData from "minecraft-data";

const args = process.argv.slice(2);
function getArg(name: string, defaultVal: string): string {
  const idx = args.indexOf(`--${name}`);
  return idx >= 0 && args[idx + 1] ? args[idx + 1] : defaultVal;
}

const PORT = parseInt(getArg("port", "25565"), 10);
// NOTE: Geyserite's Java protocol is at 776 (26.2, see geyserite-protocol-java's
// minecraft_codec.rs). As of this fix, `minecraft-data` (pinned to 3.113.2, still the latest
// version published to npm - verified via `npm view minecraft-data versions`) knows protocol
// 776/"26.2" *exists* (it's listed in protocolVersions.json, alongside newer 26.3 snapshots)
// but has NOT generated a full data/pc/26.2/ dataset for it yet (missing from dataPaths.json -
// only up to "26.1"/775 has real protocol.json data). So `mcData("26.2")` resolves to `null`
// rather than throwing, and the mock server can't speak wire-format 776 wholesale. This test
// only needs the mock Java server to get a Bedrock client through Geyserite's login/spawn
// sequence (see e2e/CLAUDE.md: "Tier 1 (--mock) proves the Bedrock-side protocol translation is
// correct; it does not exercise a real Java server"), so pin to the newest dataset that
// actually exists rather than the newest protocol number Geyserite speaks. Bump this back to
// "26.2" once `minecraft-data` publishes that dataset (`dataPaths.json` will have a "26.2" key).
const VERSION = getArg("version", "26.1");

console.log(`[mock-java] Starting mock Java server on port ${PORT}, version ${VERSION}`);

// Geyserite's ClientboundLoginFinishedPacket decoder (crates/geyserite-protocol-java/src/
// packets/login.rs) requires a `session_id` UUID appended after the game profile - added for
// real protocol 776 (26.2) servers per MCProtocolLib's `ClientboundLoginFinishedPacket`
// (upstream/GeyserMC/MCProtocolLib), matching `MinecraftTypes.writeStaticGameProfile` +
// trailing sessionId UUID. The pinned 26.1 dataset's `packet_success` schema predates this
// field, so `minecraft-protocol`'s automatic login-success write (in its own
// `src/server/login.js`, not code we own) would silently omit it and Geyserite would reject
// the packet as truncated. Rather than have this test double claim protocol 775 while actually
// sending 776-shaped bytes on the wire, we widen just this one packet's schema via
// `customPackets` (a first-class minecraft-protocol extension point for exactly this) to add
// the field, and pair it with a small patch-package patch
// (patches/minecraft-protocol+1.66.0.patch) that makes the library's login-success write
// actually include a `sessionId` - synthesized here as a random UUID with `client.sessionId`,
// set via the `beforeLogin` hook below. This keeps the mock server internally consistent: it
// negotiates 26.1 wire format everywhere else, but explicitly documents and adds the one field
// Geyserite additionally needs to complete login.
// Same reasoning applies to the Game-state "login" (Join Game) packet: protocol 776 (26.2)
// inserted a new `online_mode` bool between `worldState` (SpawnInfo) and `enforcesSecureChat` -
// see ClientboundLoginPacket::deserialize in crates/geyserite-protocol-java/src/packets/
// clientbound.rs, which errors with "Login packet too short for online_mode/secure_chat" if
// that field is missing. The 26.1 dataset's `packet_login` schema predates it too, so it gets
// the same customPackets treatment: widen the schema, then send a value for it (see the
// `client.write("login", ...)` call below).
const customPackets = {
  "26.1": {
    login: {
      toClient: {
        types: {
          packet_success: [
            "container",
            [
              { name: "uuid", type: "UUID" },
              { name: "username", type: "string" },
              {
                name: "properties",
                type: [
                  "array",
                  {
                    countType: "varint",
                    type: [
                      "container",
                      [
                        { name: "name", type: "string" },
                        { name: "value", type: "string" },
                        { name: "signature", type: ["option", "string"] },
                      ],
                    ],
                  },
                ],
              },
              { name: "sessionId", type: "UUID" },
            ],
          ],
        },
      },
    },
    play: {
      toClient: {
        types: {
          packet_login: [
            "container",
            [
              { name: "entityId", type: "i32" },
              { name: "isHardcore", type: "bool" },
              {
                name: "worldNames",
                type: ["array", { countType: "varint", type: "string" }],
              },
              { name: "maxPlayers", type: "varint" },
              { name: "viewDistance", type: "varint" },
              { name: "simulationDistance", type: "varint" },
              { name: "reducedDebugInfo", type: "bool" },
              { name: "enableRespawnScreen", type: "bool" },
              { name: "doLimitedCrafting", type: "bool" },
              { name: "worldState", type: "SpawnInfo" },
              { name: "onlineMode", type: "bool" },
              { name: "enforcesSecureChat", type: "bool" },
            ],
          ],
        },
      },
    },
  },
};

const server = mc.createServer({
  "online-mode": false,
  port: PORT,
  version: VERSION,
  motd: "Geyserite Mock Java Server",
  "max-players": 20,
  keepAlive: true,
  customPackets,
  beforeLogin: (client: mc.Client) => {
    (client as any).sessionId = crypto.randomUUID();
  },
});

const data = mcData(VERSION);
const loginPacket = data.loginPacket;

// Track connected players
const players = new Map<string, mc.Client>();

server.on("playerJoin", (client: mc.Client) => {
  const username = (client as any).username ?? "unknown";
  const addr = (client as any).socket?.remoteAddress ?? "unknown";
  console.log(`[mock-java] Player joined: ${username} from ${addr}`);
  players.set(username, client);

  // Send login packet — minecraft-protocol handles the config state
  // transition automatically. We send the login packet which includes
  // all dimension/registry data that Geyserite needs to translate.
  client.write("login", {
    ...loginPacket,
    entityId: (client as any).id ?? 1,
    isHardcore: false,
    gameMode: 0, // Survival
    previousGameMode: 255, // Undefined
    hashedSeed: [0, 0],
    maxPlayers: 20,
    viewDistance: 4,
    simulationDistance: 4,
    reducedDebugInfo: false,
    enableRespawnScreen: true,
    doLimitedCrafting: false,
    isDebug: false,
    isFlat: true,
    // Protocol 776 (26.2) field - see the packet_login customPackets override above.
    // Offline-mode mock server, so false matches the mock's own online-mode: false.
    onlineMode: false,
    enforcesSecureChat: false,
  });

  // Send spawn position
  client.write("position", {
    x: 0,
    y: 64,
    z: 0,
    yaw: 0,
    pitch: 0,
    flags: 0x00,
  });

  // Send empty chunk data for spawn area so client isn't stuck loading
  sendSpawnChunks(client);

  // Send game event: start waiting for chunks
  try {
    client.write("game_state_change", {
      reason: 13, // Start waiting for level chunks
      gameMode: 0,
    });
  } catch {
    // Older versions may not support this
  }

  // Log all packets received from Geyserite for debugging
  (client as any).on("packet", (data: any, meta: any) => {
    if (meta.name !== "keep_alive" && meta.name !== "position" && meta.name !== "position_look") {
      console.log(`[mock-java] C→S: ${meta.name}`);
    }
  });

  client.on("end", () => {
    console.log(`[mock-java] Player disconnected: ${username}`);
    players.delete(username);
  });
});

/**
 * Send empty chunk data for a small area around spawn.
 * This prevents the client from getting stuck on "Loading terrain..."
 */
function sendSpawnChunks(client: mc.Client): void {
  const VIEW_DISTANCE = 3;

  // Send chunk center
  try {
    client.write("update_view_position", {
      chunkX: 0,
      chunkZ: 0,
    });
  } catch {
    // Older versions may not have this
  }

  // Send empty chunks in a small grid around spawn
  for (let cx = -VIEW_DISTANCE; cx <= VIEW_DISTANCE; cx++) {
    for (let cz = -VIEW_DISTANCE; cz <= VIEW_DISTANCE; cz++) {
      sendEmptyChunk(client, cx, cz);
    }
  }
}

/**
 * Send an empty chunk column. The format varies by protocol version
 * but minecraft-protocol/minecraft-data handles the schema.
 */
function sendEmptyChunk(client: mc.Client, chunkX: number, chunkZ: number): void {
  try {
    // For 1.18+ the chunk format uses a heightmaps + sections structure.
    // We send a minimal valid chunk with empty sections.
    const sectionCount = 24; // -64 to 320 = 384 blocks = 24 sections
    const buf = Buffer.alloc(0);

    // Build minimal chunk data
    // Each section: 2 bytes block count (0) + block states palette (single entry) + biomes palette (single entry)
    const sections: Buffer[] = [];
    for (let i = 0; i < sectionCount; i++) {
      // Block count: 0 (no blocks)
      const blockCount = Buffer.alloc(2);
      blockCount.writeInt16BE(0);

      // Block states: single-valued palette (bits per entry = 0, palette = [0 = air], data length = 0)
      const blockStates = Buffer.from([
        0, // bits per entry
        0, // palette: varint 0 = air
        0, // data array length: varint 0
      ]);

      // Biomes: single-valued palette (bits per entry = 0, palette = [0 = plains], data length = 0)
      const biomes = Buffer.from([
        0, // bits per entry
        0, // palette: varint 0
        0, // data array length: varint 0
      ]);

      sections.push(Buffer.concat([blockCount, blockStates, biomes]));
    }

    const chunkData = Buffer.concat(sections);

    // Empty heightmaps NBT (required but can be minimal)
    // This is a compound tag with MOTION_BLOCKING and WORLD_SURFACE as empty long arrays
    const heightmapsNbt = {
      type: "compound",
      name: "",
      value: {
        MOTION_BLOCKING: {
          type: "longArray",
          value: new Array(37).fill([0, 0]),
        },
        WORLD_SURFACE: {
          type: "longArray",
          value: new Array(37).fill([0, 0]),
        },
      },
    };

    client.write("map_chunk", {
      x: chunkX,
      z: chunkZ,
      groundUp: true,
      bitMap: undefined,
      biomes: undefined,
      heightmaps: heightmapsNbt,
      chunkData: chunkData,
      blockEntities: [],
      // Trust inlined data (1.20+)
      trustEdges: undefined,
      skyLightMask: [],
      blockLightMask: [],
      emptySkyLightMask: [],
      emptyBlockLightMask: [],
      skyLight: [],
      blockLight: [],
    });
  } catch (err) {
    // Chunk format errors are expected on first attempt — log but don't crash
    if (chunkX === 0 && chunkZ === 0) {
      console.log(`[mock-java] Warning: chunk write error (this may be OK): ${(err as Error).message?.slice(0, 100)}`);
    }
  }
}

server.on("error", (err: Error) => {
  console.error(`[mock-java] Server error: ${err.message}`);
});

server.on("listening", () => {
  console.log(`[mock-java] Mock Java server listening on port ${PORT}`);
  console.log(`[mock-java] Version: ${VERSION} (protocol ${data.version.version})`);
  console.log(`[mock-java] Online mode: false`);
  console.log(`[mock-java] Ready for Geyserite connections`);
});
