#!/usr/bin/env bun
// functions.ts <program> <list> <folder of record.sh>...: makes the list for the linker, and says how much memory it can save.
// The list has readable names without hashes, first those used while playing, then those of the health check.
// The program has to be built with `-C symbol-mangling-version=v0`, or a name stands for all copies of a generic function.
import { readFileSync } from "node:fs";
import { join } from "node:path";

type Code = { address: number; size: number; name: string };
const [program, list, ...folders] = Bun.argv.slice(2);
if (!folders.length) throw new Error("functions.ts <program> <list> <folder>...");

/** All functions of a 64-bit ELF file, by their address */
function functionsOf(path: string): Code[] {
  const file = readFileSync(path);
  const view = new DataView(file.buffer, file.byteOffset, file.length);
  const long = (at: number) => Number(view.getBigUint64(at, true)), int = (at: number) => view.getUint32(at, true);
  const section = (index: number) => {
    const at = long(40) + index * view.getUint16(58, true);
    return { type: int(at + 4), offset: long(at + 24), size: long(at + 32), link: int(at + 40) };
  };
  const sections = Array.from({ length: view.getUint16(60, true) }, (_, index) => section(index));
  const symbols = sections.find(it => it.type === 2);
  if (!symbols) throw new Error(`${path} has no symbols`);
  const found = new Map<number, Code>();
  for (let at = symbols.offset; at < symbols.offset + symbols.size; at += 24) {
    const address = long(at + 8), size = long(at + 16);
    if ((file[at + 4] & 15) !== 2 || !size || !address) continue;
    const start = sections[symbols.link].offset + int(at);
    found.set(address, { address, size, name: file.toString("latin1", start, file.indexOf(0, start)) });
  }
  return [...found.values()].sort((a, b) => a.address - b.address);
}

const functions = functionsOf(program);
function functionAt(address: number): Code | undefined {
  let low = 0, high = functions.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (functions[middle].address <= address) low = middle + 1;
    else high = middle;
  }
  const code = functions[low - 1];
  return code && address < code.address + code.size ? code : undefined;
}

const instructions = new Set<number>();
function used(file: "play" | "health" | "start"): Code[] {
  const all = folders.flatMap(folder => {
    const base = Number.parseInt(readFileSync(join(folder, "base.txt"), "latin1"), 16);
    return readFileSync(join(folder, `${file}.txt`), "latin1").split("\n").filter(Boolean).map(line => Number(line) - base);
  });
  const found = new Set<Code>();
  for (const address of all) {
    const code = functionAt(address);
    if (!code) continue; // A library
    instructions.add(address);
    found.add(code);
  }
  return [...found].sort((a, b) => a.address - b.address);
}

const groups = new Map<Code, string>();
for (const [group, file] of [["p", "play"], ["h", "health"], ["s", "start"]] as const) {
  for (const code of used(file)) if (!groups.has(code)) groups.set(code, group);
}
const after = (group: string) => [...groups].filter(it => it[1] === group).map(it => it[0].name).join("\n") + "\n";
/** As `ordering-cc.sh` makes them. Needs GNU c++filt, which knows the names of Rust: the one of macOS doesn't. */
function readable(mangled: string): string[] {
  const input = Buffer.from(mangled.replace(/\.llvm\.\d+$/gm, ""));
  const { stdout, success } = Bun.spawnSync(["c++filt"], { stdin: input });
  const names = stdout.toString().replace(/::h[0-9a-f]{16}$/gm, "").replace(/\[[0-9a-f]{1,16}\]/g, "").trim().split("\n");
  if (!success || names.some(name => name.startsWith("_R"))) throw new Error("c++filt can't read the names of Rust, use the one of GNU binutils");
  return names;
}
const names = new Set([...readable(after("p")), ...readable(after("h"))]);
await Bun.write(list, [...names].map(name => `${name}\n`).join(""));

const megabytes = (bytes: number) => `${(bytes / 1e6).toFixed(2)} MB`;
const size = (codes: Iterable<Code>) => [...codes].reduce((sum, code) => sum + code.size, 0);
const pages = (bytes: number) => new Set([...instructions].map(address => Math.floor(address / bytes))).size * bytes;
console.log(`${functions.length} functions with ${megabytes(size(functions))}`);
for (const [group, name] of [["p", "while playing"], ["h", "health check"], ["s", "start"]]) {
  const codes = [...groups].filter(it => it[1] === group).map(it => it[0]);
  console.log(`${name}: ${codes.length} functions with ${megabytes(size(codes))}`);
}
console.log(`Used pages of this program: ${megabytes(pages(4096))} with 4 KB, ${megabytes(pages(65536))} with 64 KB`);
