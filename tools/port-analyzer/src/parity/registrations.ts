/**
 * Compares what Java registers with what Rust registers: the packets of both protocols with their ids,
 * which packets reach a translator, and which have bytes from the libraries of Java that the tests of Rust
 * read. A class can be ported and still never run, or not in every state.
 */

import { basename } from "path";
import { plainName, withoutTests } from "./rust-facts.js";
import { readTokens } from "./tokens.js";

export interface RegistrationFinding {
  check: "java-packets" | "java-dispatch" | "bedrock-packets" | "bedrock-dispatch" | "java-bytes" | "bedrock-bytes";
  /** The packet, with its state or version */
  subject: string;
  problem: string;
  /** Path in the upstream repository */
  java: string;
  rust: string;
}

const RUST_CODEC = "crates/geyserite-protocol-java/src/minecraft_codec.rs";
const RUST_BEDROCK_PACKETS = "crates/bedrock-protocol-rs/src/codec/packets.rs";
/** Bytes that the libraries of Java wrote, from tools/java-wire-vectors */
const JAVA_BYTES = "crates/geyserite-protocol-java/tests/data/";
const BEDROCK_BYTES = "crates/bedrock-protocol-rs/tests/fixtures/cloudburst.tsv";
const NETWORK = "crates/geyserite-core/src/network";
/** Where packets of the Java server get to their translator, by state */
const JAVA_DISPATCH: Record<string, string> = {
  LOGIN: `${NETWORK}/java_login_handler.rs`,
  CONFIGURATION: `${NETWORK}/java_config_handler.rs`,
  GAME: `${NETWORK}/java_handler.rs`,
};
const BEDROCK_DISPATCH = [`${NETWORK}/handler.rs`, `${NETWORK}/connection_handler.rs`, `${NETWORK}/login_packet_handler.rs`];
const JAVA_CODEC = "protocol/src/main/java/org/geysermc/mcprotocollib/protocol/codec/MinecraftCodec.java";
const BEDROCK_CODECS = "bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/";

/** Packets with another name in Rust */
const JAVA_NAMES: Record<string, string> = {
  ServerboundHelloPacket: "ServerboundLoginHelloPacket",
  ServerboundResourcePackPacket: "ServerboundResourcePackResponsePacket",
};

/** Packets that can't have bytes from Java, with the reason */
const NO_BYTES: Record<string, string> = {
  ClientboundTransferPacket: "its writer in Java forgets the properties, so byte_tests.rs has bytes by hand",
};

/** The oldest version of Bedrock that a supported client can speak */
const OLDEST_BEDROCK = 924;

type Directions = { clientbound: string[]; serverbound: string[] };

/** State -> packets in the order of their ids */
export function readJavaCodec(source: string): Map<string, Directions> {
  const states = new Map<string, Directions>();
  for (const part of source.split(/\.state\(ProtocolState\./).slice(1)) {
    const names = (direction: string) => [...part.matchAll(new RegExp(`\\.register${direction}Packet\\((\\w+)\\.class`, "g"))].map((it) => it[1]!);
    states.set(/^\w+/.exec(part)![0], { clientbound: names("Clientbound"), serverbound: names("Serverbound") });
  }
  return states;
}

export function readRustCodec(source: string): Map<string, Directions> {
  const states = new Map<string, Directions>();
  for (const part of source.split(/\nfn (?=\w+_state_registry)/).slice(1)) {
    const names = (direction: string) => [...part.matchAll(new RegExp(`\\n\\s*\\.register_${direction}::<(\\w+)>`, "g"))].map((it) => it[1]!);
    states.set(/^[a-z]+/.exec(part)![0].toUpperCase(), { clientbound: names("clientbound"), serverbound: names("serverbound") });
  }
  return states;
}

const packetName = (name: string) => plainName((JAVA_NAMES[name] ?? name).replace(/Packet$/, ""));

export function compareJavaPackets(javaSource: string, rustSource: string): RegistrationFinding[] {
  const [java, rust] = [readJavaCodec(javaSource), readRustCodec(rustSource)];
  if (java.size === 0 || rust.size === 0) throw new Error("No packets in the codec, its source must have another form now");
  return [...java].flatMap(([state, packets]) => (["clientbound", "serverbound"] as const).flatMap((direction) => {
    const ours = rust.get(state)?.[direction] ?? [];
    const findings: RegistrationFinding[] = [];
    for (let id = 0; id < Math.max(ours.length, packets[direction].length); id++) {
      const [theirs, own] = [packets[direction][id], ours[id]];
      if (theirs && own && packetName(theirs) === packetName(own)) continue;
      findings.push({
        check: "java-packets", subject: `${state} ${direction} 0x${id.toString(16).padStart(2, "0")}`,
        problem: `is ${theirs ?? "no packet"} in Java and ${own ?? "no packet"} in Rust, so all ids after it can be wrong`,
        java: JAVA_CODEC, rust: RUST_CODEC,
      });
      // One missing packet moves all others
      break;
    }
    return findings;
  }));
}

/** Packet -> path of its translator */
export function readTranslators(java: Map<string, string>): Map<string, string> {
  const translators = new Map<string, string>();
  for (const [path, source] of java) {
    for (const match of source.matchAll(/^@Translator\(\s*packet\s*=\s*(\w+)\.class\s*\)/gm)) translators.set(match[1]!, path);
  }
  return translators;
}

export interface Dispatch {
  java: Map<string, string>;
  javaCodec: string;
  /** Rust path -> source */
  rust: Map<string, string>;
}

/** Without comments, imports and tests, where a name says nothing about what runs. `use a as b` is taken back. */
function readCode(source: string): string {
  const imports = source.match(/^\s*(?:pub )?use [^;]*;$/gm) ?? [];
  const aliases = new Map(imports.flatMap((it) => [...it.matchAll(/\b(\w+) as (\w+)/g)].map((alias) => [alias[2]!, alias[1]!] as const)));
  return withoutTests(readTokens(source.replace(/^\s*(?:pub )?use [^;]*;$/gm, ""), "rust")).map((it) => (it.kind === "string" ? "" : (aliases.get(it.text) ?? it.text))).join(" ");
}

const mentions = (code: string, packet: string) => {
  const name = (JAVA_NAMES[packet] ?? packet).replace(/Packet$/, "");
  return new RegExp(`\\b${name}(?:Packet)?\\b`).test(code);
};

/** Some translators of Java are called like their packet */
const translatorName = (javaClass: string) => plainName(javaClass.replace(/^JavaClientbound/, "Java").replace(/Packet$/, "Translator"));

/** What is wrong with the way from a packet to its translator, or null */
function findBreak(source: string, code: string, packet: string, translator: string): string | null {
  const name = JAVA_NAMES[packet] ?? packet;
  // `add::<Packet>(handlers, handle)`, in the files that have such a table
  if (code.includes("add : : <") && !code.includes(`add : : < ${name} >`)) return "the table of the packets doesn't have it";
  // `Translator.translate(packet)` or `translate(Translator, packet)`
  const called = [...code.matchAll(/\b([A-Z]\w+) \. translate \(|\btranslate \( (\w+)/g)].map((it) => plainName(it[1] ?? it[2]!));
  if (called.includes(translatorName(translator))) return null;
  // The handler can be the port itself
  const isHere = new RegExp(`Ported from:.*\\b${translator}\\b`).test(source) && code.includes(`read : : < ${name} >`);
  return isHere ? null : `nothing here calls ${translator}`;
}

/** Java looks a translator up by the packet alone, so it runs in every state that has the packet */
export function compareJavaDispatch({ java, javaCodec, rust }: Dispatch): RegistrationFinding[] {
  const translators = readTranslators(java);
  return [...readJavaCodec(javaCodec)].flatMap(([state, { clientbound }]) => {
    const file = JAVA_DISPATCH[state];
    if (!file) return [];
    const source = rust.get(file);
    if (source === undefined) throw new Error(`${file} is gone, tell registrations.ts where these packets are handled now`);
    const code = readCode(source);
    return clientbound.flatMap((it): RegistrationFinding[] => {
      const path = translators.get(it);
      if (!path) return [];
      const translator = basename(path, ".java");
      const problem = mentions(code, it) ? findBreak(source, code, it, translator) : `Java runs ${translator} for it, here the packet is ignored in this state`;
      return problem ? [{ check: "java-dispatch", subject: `${it} in ${state}`, problem, java: path, rust: file }] : [];
    });
  });
}

export function compareBedrockDispatch({ java, rust }: Pick<Dispatch, "java" | "rust">): RegistrationFinding[] {
  const code = BEDROCK_DISPATCH.map((it) => readCode(rust.get(it) ?? "")).join("\n");
  const wanted = new Map([...readTranslators(java)].filter(([, path]) => path.includes("/translator/protocol/bedrock/")));
  for (const [path, text] of java) {
    if (!/\/(?:Upstream|Login)PacketHandler\.java$/.test(path)) continue;
    for (const match of text.matchAll(/public PacketSignal handle\((\w+Packet) \w+\)/g)) wanted.set(match[1]!, path);
  }
  const constant = (packet: string) => packet.replace(/Packet$/, "").replace(/([a-z\d])([A-Z])|([A-Z])([A-Z][a-z])/g, "$1$3_$2$4").toUpperCase();
  return [...wanted].flatMap(([packet, path]): RegistrationFinding[] => {
    const name = basename(path, ".java");
    const isNamed = mentions(code, packet) || new RegExp(`packet_ids : : ${constant(packet)}\\b`).test(code);
    const problem = !isNamed ? `Java handles it in ${name}, nothing in the handlers here names it` : path.includes("/translator/") ? findBreak("", code, packet, name) : null;
    return problem ? [{ check: "bedrock-dispatch", subject: packet, problem, java: path, rust: BEDROCK_DISPATCH[0]! }] : [];
  });
}

export interface BedrockPacket {
  name: string;
  recipient: string;
}

/** Protocol version -> id -> packet, after everything that the codecs before it add and remove */
export function readBedrockCodecs(sources: Map<string, string>): Map<string, Map<number, BedrockPacket>> {
  const byClass = new Map([...sources].map(([path, source]) => [basename(path, ".java"), source]));
  const done = new Map<string, Map<number, BedrockPacket>>();
  const read = (name: string): Map<number, BedrockPacket> => {
    const known = done.get(name);
    if (known) return known;
    const source = byClass.get(name);
    if (source === undefined) throw new Error(`No source of the codec ${name}`);
    const at = source.search(/\bBedrockCodec CODEC\s*=/);
    const text = source.slice(at, source.indexOf("\n}", at));
    const parent = /=\s*(Bedrock_\w+)\s*\.CODEC/.exec(text)?.[1];
    const packets = new Map(parent ? read(parent) : []);
    for (const match of text.matchAll(/\.registerPacket\(\s*(?:\(\)\s*->\s*new\s+)?(\w+)(?:::new|\(\))\s*,[\s\S]*?,\s*(\d+)\s*(?:,\s*PacketRecipient\.(\w+)\s*)?\)|\.deregisterPacket\(\s*(\w+)\.class/g)) {
      const removed = match[4];
      if (removed) {
        for (const [id, it] of packets) if (it.name === removed) packets.delete(id);
      } else packets.set(Number(match[2]), { name: match[1]!, recipient: match[3] ?? "BOTH" });
    }
    done.set(name, packets);
    return packets;
  };
  const versions = new Map<string, Map<number, BedrockPacket>>();
  for (const name of byClass.keys()) if (/^Bedrock_v\d+$/.test(name)) versions.set(name.slice("Bedrock_v".length), read(name));
  return versions;
}

export function compareBedrockPackets(codecs: Map<string, string>, rustSource: string): RegistrationFinding[] {
  const ours = [...rustSource.matchAll(/^\s+(\d+) (\w+) (Client|Server|Both) (\d+)\.\.(\d+)?;/gm)].map((it) => ({
    id: Number(it[1]), name: it[2]!, recipient: it[3]!.toUpperCase(), since: Number(it[4]), until: it[5] ? Number(it[5]) : Infinity,
  }));
  if (ours.length === 0) throw new Error(`No packets in ${RUST_BEDROCK_PACKETS}, it must have another form now`);
  const findings = new Map<string, RegistrationFinding>();
  for (const [version, packets] of [...readBedrockCodecs(codecs)].sort((a, b) => Number(a[0]) - Number(b[0]))) {
    if (Number(version) < OLDEST_BEDROCK) continue;
    const add = (id: number, name: string, problem: string) => {
      const key = `${id}:${name}`;
      if (!findings.has(key)) findings.set(key, {
        check: "bedrock-packets", subject: `${id} ${name} since ${version}`, problem,
        java: `${BEDROCK_CODECS}v${version}/Bedrock_v${version}.java`, rust: RUST_BEDROCK_PACKETS,
      });
    };
    const own = new Map(ours.filter((it) => it.since <= Number(version) && Number(version) < it.until).map((it) => [it.id, it]));
    for (const [id, packet] of packets) {
      const it = own.get(id);
      if (!it) add(id, packet.name, "is missing in Rust");
      else if (plainName(it.name) !== plainName(packet.name)) add(id, packet.name, `is called ${it.name} in Rust`);
      else if (it.recipient !== packet.recipient) add(id, packet.name, `goes to ${packet.recipient} in Java and to ${it.recipient} in Rust`);
    }
    for (const [id, it] of own) if (!packets.has(id)) add(id, it.name, "is gone in Java, but not in Rust");
  }
  return [...findings.values()];
}

/** The tests of Rust compare the order and the type of all fields with these bytes, so every packet needs some */
export function compareJavaBytes(javaSource: string, bytes: string): RegistrationFinding[] {
  const known = new Set(bytes.split("\n").map((line) => line.split(" ", 3).join(" ")));
  return [...readJavaCodec(javaSource)].flatMap(([state, packets]) => (["clientbound", "serverbound"] as const).flatMap((direction) =>
    packets[direction].flatMap((name, id): RegistrationFinding[] => {
      if (known.has(`${state.toLowerCase()}-${direction} ${id} ${name}`) || name in NO_BYTES) return [];
      return [{
        check: "java-bytes", subject: `${name} in ${state}`,
        problem: "no test compares it with bytes that Java wrote (tools/java-wire-vectors/Vectors.java makes them)", java: JAVA_CODEC, rust: JAVA_BYTES,
      }];
    })));
}

/** The same for every version of Bedrock, so what a version changes is compared too */
export function compareBedrockBytes(codecs: Map<string, string>, bytes: string): RegistrationFinding[] {
  // `2168_hotfix4` is what Geyser takes for 2168
  const known = new Set(bytes.split("\n").map((line) => line.split("\t", 3)).map(([version, name, id]) => `${version!.replace(/_hotfix\d+$/, "")} ${id} ${name}`));
  return [...readBedrockCodecs(codecs)].flatMap(([version, packets]): RegistrationFinding[] => {
    if (Number(version) < OLDEST_BEDROCK) return [];
    const missing = [...packets].filter(([id, { name }]) => !known.has(`${version} ${id} ${name}`)).map(([, { name }]) => name);
    if (missing.length === 0) return [];
    return [{
      check: "bedrock-bytes", subject: `Bedrock ${version}`,
      problem: `no test compares ${missing.length > 5 ? `${missing.length} of ${packets.size} packets` : missing.join(", ")} with bytes that Java wrote (tools/java-wire-vectors/BedrockVectors.java makes them)`,
      java: `${BEDROCK_CODECS}v${version}/Bedrock_v${version}.java`, rust: BEDROCK_BYTES,
    }];
  });
}
