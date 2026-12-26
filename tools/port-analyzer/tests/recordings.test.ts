/**
 * Recorded packets have the logins, names, addresses, chat and skins of real people in them, so none may get into the
 * repository. This looks at every file that git knows, not only at those of a single directory.
 * What a trace may contain instead is in crates/geyserite-debug/README.md.
 */

import { expect, test } from "bun:test";
import { Effect } from "effect";
import { join } from "path";
import { git } from "../src/git.js";
import { ROOT } from "../src/workspace.js";

const NAME = /\.(?:jsonl|ndjson|pcapng|pcap|cap|har|log|hprof|dmp)(?:\.(?:gz|zst|xz|bz2|zip))?$/i;
const CODE = /\.(?:rs|ts|js|java|kts|go|py|sh)$/;
const CODE_AND_GUIDES = /\.(?:rs|ts|js|java|kts|go|py|sh|md)$/;
/** What a recording has in it, and the files that have examples of it */
const CONTENT: [problem: string, pattern: RegExp, except?: RegExp][] = [
  ["has packets with their direction", /"dir"\s*:\s*"[CPS](?:\u2192|->|\\u2192)[CPS]"/, CODE_AND_GUIDES],
  ["has the bytes of packets", /"(?:framed|payload)_base64"\s*:/, CODE_AND_GUIDES],
  ["has a signed login", /eyJ[\w-]{16,}\.eyJ[\w-]{16,}\.[\w-]{16,}/, CODE],
  // The same eyJ...eyJ with a dot in between, as the bytes of a packet are written. No fixture of ours has a signed one.
  ["has a signed login in hex", /65\s?79\s?4a(?:\s?[0-9a-f]{2}){16,4000}?\s?2e\s?65\s?79\s?4a/i],
  ["has a signed login in numbers", /\b101,\s*121,\s*74,\s*(?:\d+,\s*){16,4000}?46,\s*101,\s*121,\s*74\b/],
  // It looks different after 0, 1 and 2 other bytes
  ["has a signed login in base64", /(?:ZXlK|V5S[g-v]|leU[op])[\w+/\r\n-]{20,8000}?(?:LmV5S|5leU[op]|uZXlK)/],
];
/** Of pcap in both byte orders, with micro- and nanoseconds, and of pcapng */
const PCAP = /^(?:a1b2c3d4|d4c3b2a1|a1b23c4d|4d3cb2a1|0a0d0d0a)/;
/** Of zip, 7z, xz and bz2 */
const CLOSED = /^(?:504b0[357]0[468]|377abcaf271c|fd377a585a00|425a683)/;

const startOf = (bytes: Uint8Array) => Buffer.from(bytes.subarray(0, 6)).toString("hex");

function unpack(bytes: Uint8Array<ArrayBuffer>): Uint8Array<ArrayBuffer> {
  const start = startOf(bytes);
  if (start.startsWith("1f8b")) return unpack(Bun.gunzipSync(bytes));
  return start.startsWith("28b52ffd") ? unpack(new Uint8Array(Bun.zstdDecompressSync(bytes))) : bytes;
}

/** Why the file looks like a recording */
function recordingIn(path: string, packed: Uint8Array<ArrayBuffer>): string | null {
  if (NAME.test(path)) return "has the name of one";
  const bytes = unpack(packed);
  if (PCAP.test(startOf(bytes))) return "is a pcap";
  if (CLOSED.test(startOf(bytes)) && !/\.(?:jar|mcpack)$/.test(path)) return "is packed, so nobody sees what is in it";
  const text = Buffer.from(bytes).toString();
  return CONTENT.find(([, pattern, except]) => !except?.test(path) && pattern.test(text))?.[0] ?? null;
}

test("recordings are found by their name, and by what is in them", () => {
  const bytes = (text: string) => new Uint8Array(Buffer.from(text));
  const packet = bytes('{"ts":1,"dir":"C→P","proto":"Bedrock","id":1,"name":"Login","data":[1,2]}');
  const token = `${"eyJhbGciOiJFUzM4NCIsIng1dSI6"}.${"eyJleHRyYURhdGEiOnsiWFVJRCI6"}.${"c2lnbmF0dXJlIG9mIG5vYm9keQ"}`;
  expect(recordingIn("e2e/a/session.jsonl", bytes(""))).toBe("has the name of one");
  expect(recordingIn("crates/a/tests/full_session.jsonl.gz", bytes(""))).toBe("has the name of one");
  expect(recordingIn("tests/fixture.json", packet)).toBe("has packets with their direction");
  expect(recordingIn("tests/fixture.bin", Bun.gzipSync(packet))).toBe("has packets with their direction");
  expect(recordingIn("tests/fixture.bin", new Uint8Array(Bun.zstdCompressSync(packet)))).toBe("has packets with their direction");
  expect(recordingIn("tests/packets.txt", bytes('{"payload_base64": "AAEC"}'))).toBe("has the bytes of packets");
  expect(recordingIn("tests/login.tsv", bytes(`924\tLoginPacket\t${token}`))).toBe("has a signed login");
  expect(recordingIn("tests/network", new Uint8Array([0xd4, 0xc3, 0xb2, 0xa1, 2, 0]))).toBe("is a pcap");

  expect(recordingIn("docs/login.md", bytes(token))).toBe("has a signed login");
  expect(recordingIn("tests/fixture.bin", Bun.gzipSync(Bun.gzipSync(packet)))).toBe("has packets with their direction");
  for (const start of ["504b0304", "377abcaf271c", "fd377a585a00", "425a6839"]) {
    expect(recordingIn("tests/fixture", new Uint8Array(Buffer.from(start, "hex")))).toBe("is packed, so nobody sees what is in it");
  }

  expect(recordingIn("src/login.rs", bytes(`const TOKEN: &str = "${token}";`))).toBeNull();
  expect(recordingIn("gradle/gradle-wrapper.jar", bytes("PK\x03\x04"))).toBeNull();
  expect(recordingIn("docs/trace.md", packet)).toBeNull();
  expect(recordingIn("tests/fixtures/cloudburst.tsv", bytes("924\tLoginPacket\t1\t0000039c"))).toBeNull();
});

test("a signed login is found in the bytes of a packet, however they are written", () => {
  const wrapped = (text: string, width: number) => text.replaceAll(new RegExp(`.{${width}}`, "g"), "$&\n");
  // The second header starts with x5u, so there is a digit after eyJ
  for (const header of ['{"alg":"ES384","x5u":"a key"}', '{"x5u":"a key","alg":"ES384"}']) {
    const token = [header, '{"extraData":{"displayName":"Nobody"}}', "a signature of nobody"].map((it) => Buffer.from(it).toString("base64url")).join(".");
    for (const before of ["", "a", "ab", "abc"]) {
      const packet = Buffer.from(`${before}{"chain":["${token}"]}`);
      const hex = packet.toString("hex");
      const base64 = packet.toString("base64");
      for (const text of [hex, hex.toUpperCase(), wrapped(hex, 60), wrapped(hex, 4).replaceAll("\n", " ")]) {
        expect(recordingIn("tests/packets.tsv", new Uint8Array(Buffer.from(text)))).toBe("has a signed login in hex");
      }
      for (const text of [base64, wrapped(base64, 76)]) {
        expect(recordingIn("src/packets.rs", new Uint8Array(Buffer.from(text)))).toBe("has a signed login in base64");
      }
      for (const text of [[...packet].join(","), JSON.stringify([...packet], null, 2)]) {
        expect(recordingIn("tests/packets.json", new Uint8Array(Buffer.from(text)))).toBe("has a signed login in numbers");
      }
    }
  }
});

test("the repository has no recorded packets", async () => {
  const files = (await Effect.runPromise(git(ROOT, "ls-files", "-z"))).split("\0").filter(Boolean);
  const found = await Promise.all(files.map(async (path) => {
    const file = Bun.file(join(ROOT, path));
    // A submodule is a directory, and what was just deleted is still in the list
    if (!(await file.exists())) return [];
    const problem = recordingIn(path, await file.bytes());
    return problem ? [`${path} ${problem}`] : [];
  }));
  expect(files.length).toBeGreaterThan(1000);
  expect(found.flat()).toEqual([]);
});
