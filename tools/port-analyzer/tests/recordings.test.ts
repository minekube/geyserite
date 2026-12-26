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
/** Code and guides have examples of it */
const SOURCE = /\.(?:rs|ts|js|java|kts|go|py|sh|md)$/;
const CONTENT: [string, RegExp][] = [
  ["has packets with their direction", /"dir"\s*:\s*"[CPS](?:→|->|\\u2192)[CPS]"/],
  ["has the bytes of packets", /"(?:framed|payload)_base64"\s*:/],
  ["has a signed login", /eyJ[\w-]{16,}\.eyJ[\w-]{16,}\.[\w-]{16,}/],
];
/** Of pcap in both byte orders, with micro- and nanoseconds, and of pcapng */
const PCAP = ["a1b2c3d4", "d4c3b2a1", "a1b23c4d", "4d3cb2a1", "0a0d0d0a"];

function unpack(bytes: Uint8Array<ArrayBuffer>): Uint8Array {
  const start = Buffer.from(bytes.subarray(0, 4)).toString("hex");
  if (start.startsWith("1f8b")) return Bun.gunzipSync(bytes);
  return start === "28b52ffd" ? Bun.zstdDecompressSync(bytes) : bytes;
}

/** Why the file looks like a recording */
function recordingIn(path: string, packed: Uint8Array<ArrayBuffer>): string | null {
  if (NAME.test(path)) return "has the name of one";
  if (SOURCE.test(path)) return null;
  const bytes = Buffer.from(unpack(packed));
  if (PCAP.includes(bytes.subarray(0, 4).toString("hex"))) return "is a pcap";
  const text = bytes.toString();
  return CONTENT.find(([, pattern]) => pattern.test(text))?.[0] ?? null;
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

  expect(recordingIn("src/login.rs", bytes(`const TOKEN: &str = "${token}";`))).toBeNull();
  expect(recordingIn("tests/fixtures/cloudburst.tsv", bytes("924\tLoginPacket\t1\t0000039c"))).toBeNull();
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
