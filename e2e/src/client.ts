/**
 * Bedrock client wrapper for E2E testing
 * Uses PrismarineJS bedrock-protocol to connect to Geyserite proxy
 */

import bedrock from "bedrock-protocol";

export interface ClientOptions {
  host: string;
  port: number;
  username: string;
  offline?: boolean;
  /** Timeout in ms for connection */
  connectTimeout?: number;
}

export interface BedrockClient {
  /** The underlying bedrock-protocol client */
  raw: bedrock.Client;
  /** Wait for a specific packet type */
  waitForPacket: <T = unknown>(
    name: string,
    timeout?: number
  ) => Promise<T>;
  /** Send a packet */
  sendPacket: (name: string, data: object) => void;
  /** Disconnect from server */
  disconnect: () => void;
  /** Check if connected */
  isConnected: () => boolean;
}

/**
 * Create a Bedrock client that connects to Geyserite
 */
export async function createBedrockClient(
  options: ClientOptions
): Promise<BedrockClient> {
  const {
    host,
    port,
    username,
    offline = true,
    connectTimeout = 30000,
  } = options;

  return new Promise((resolve, reject) => {
    const timeout = setTimeout(() => {
      reject(new Error(`Connection timeout after ${connectTimeout}ms`));
    }, connectTimeout);

    const client = bedrock.createClient({
      host,
      port,
      username,
      offline,
      // Skip Xbox Live auth for testing
      skipPing: false,
      // Use pure JS RakNet (no native compilation needed)
      raknetBackend: "jsp-raknet",
    });

    let connected = false;

    client.on("join", () => {
      clearTimeout(timeout);
      connected = true;

      const wrapper: BedrockClient = {
        raw: client,

        waitForPacket: <T>(name: string, timeout = 10000): Promise<T> => {
          return new Promise((resolve, reject) => {
            const timer = setTimeout(() => {
              reject(new Error(`Timeout waiting for packet: ${name}`));
            }, timeout);

            client.once(name as any, (packet: T) => {
              clearTimeout(timer);
              resolve(packet);
            });
          });
        },

        sendPacket: (name: string, data: object) => {
          client.write(name as any, data);
        },

        disconnect: () => {
          connected = false;
          client.close();
        },

        isConnected: () => connected,
      };

      resolve(wrapper);
    });

    client.on("error", (err) => {
      clearTimeout(timeout);
      reject(err);
    });

    client.on("close", () => {
      connected = false;
    });
  });
}

/**
 * Create a client that only pings the server (doesn't join)
 */
export async function pingServer(
  host: string,
  port: number,
  timeout = 5000
): Promise<{
  motd: string;
  playersOnline: number;
  playersMax: number;
  version: string;
}> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      reject(new Error(`Ping timeout after ${timeout}ms`));
    }, timeout);

    bedrock.ping({ host, port, raknetBackend: "jsp-raknet" })
      .then((response) => {
        clearTimeout(timer);
        resolve({
          motd: response.motd || "",
          playersOnline: response.playersOnline || 0,
          playersMax: response.playersMax || 0,
          version: response.version || "",
        });
      })
      .catch((err) => {
        clearTimeout(timer);
        reject(err);
      });
  });
}
