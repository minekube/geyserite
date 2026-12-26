#!/usr/bin/env bun
/**
 * Makes the list for the linker, and says how much memory it can save:
 * `functions.ts <program> <list> <folder of record.sh>...`
 *
 * The list has readable names without hashes, first those used while playing, then those of the health check. The program
 * has to be built with `-C symbol-mangling-version=v0`, or a name stands for all copies of a generic function.
 */

import { join } from "node:path";
import { Console, Data, Effect } from "effect";

class UsageError extends Data.TaggedError("UsageError")<{ message: string }> {}
class FileError extends Data.TaggedError("FileError")<{ message: string }> {}
class NameError extends Data.TaggedError("NameError")<{ message: string }> {}

type Code = { address: number; size: number; name: string };
const PHASES = [["play", "while playing"], ["health", "health check"], ["start", "start"]] as const;
type Phase = (typeof PHASES)[number][0];

const file = <A>(path: string, use: (file: Bun.BunFile) => Promise<A>) =>
  Effect.tryPromise({ try: () => use(Bun.file(path)), catch: (error) => new FileError({ message: `${path}: ${error}` }) });

/** All functions of a 64-bit ELF file, by their address */
const functionsOf = Effect.fn("functionsOf")(function* (path: string) {
  const program = Buffer.from(yield* file(path, (it) => it.arrayBuffer()));
  const long = (at: number) => Number(program.readBigUInt64LE(at)), int = (at: number) => program.readUInt32LE(at);
  const sections = Array.from({ length: program.readUInt16LE(60) }, (_, index) => {
    const at = long(40) + index * program.readUInt16LE(58);
    return { type: int(at + 4), offset: long(at + 24), size: long(at + 32), link: int(at + 40) };
  });
  const symbols = sections.find((it) => it.type === 2);
  const names = symbols && sections[symbols.link];
  if (!names) return yield* new FileError({ message: `${path} has no symbols` });
  const found = new Map<number, Code>();
  for (let at = symbols.offset; at < symbols.offset + symbols.size; at += 24) {
    const address = long(at + 8), size = long(at + 16), isFunction = (program.readUInt8(at + 4) & 15) === 2;
    if (!isFunction || !size || !address) continue;
    const start = names.offset + int(at);
    found.set(address, { address, size, name: program.toString("latin1", start, program.indexOf(0, start)) });
  }
  return [...found.values()].sort((a, b) => a.address - b.address);
});

function functionAt(functions: Code[], address: number): Code | undefined {
  let low = 0, high = functions.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (functions[middle]!.address <= address) low = middle + 1;
    else high = middle;
  }
  const code = functions[low - 1];
  return code && address < code.address + code.size ? code : undefined;
}

/** The addresses that ran in a phase, as they are in the file of the program */
const recorded = Effect.fn("recorded")(function* (folder: string, phase: Phase) {
  const base = Number.parseInt(yield* file(join(folder, "base.txt"), (it) => it.text()), 16);
  const lines = yield* file(join(folder, `${phase}.txt`), (it) => it.text());
  return lines.split("\n").filter(Boolean).map((line) => Number(line) - base);
});

/** As `ordering-cc.sh` makes them. Needs GNU c++filt, as the one of macOS doesn't know the names of Rust. */
const readable = Effect.fn("readable")(function* (mangled: string[]) {
  const input = mangled.map((name) => `${name.replace(/\.llvm\.\d+$/, "")}\n`).join("");
  const output = yield* Effect.tryPromise({
    try: async () => {
      const child = Bun.spawn(["c++filt"], { stdin: new Blob([input]), stdout: "pipe" });
      const [text, code] = await Promise.all([new Response(child.stdout).text(), child.exited]);
      if (code !== 0) throw new Error(`exit code ${code}`);
      return text;
    },
    catch: (error) => new NameError({ message: `c++filt: ${error}` }),
  });
  const names = output.split("\n").filter(Boolean)
    .map((name) => name.replace(/::h[0-9a-f]{16}$/, "").replace(/\[[0-9a-f]{1,16}\]/g, ""));
  if (names.some((name) => name.startsWith("_R"))) {
    return yield* new NameError({ message: "c++filt can't read the names of Rust, use the one of GNU binutils" });
  }
  return names;
});

const megabytes = (bytes: number) => `${(bytes / 1e6).toFixed(2)} MB`;
const size = (codes: Code[]) => megabytes(codes.reduce((sum, code) => sum + code.size, 0));

const main = Effect.gen(function* () {
  const [program, list, ...folders] = Bun.argv.slice(2);
  if (!program || !list || !folders.length) {
    return yield* new UsageError({ message: "functions.ts <program> <list> <folder>..." });
  }
  const functions = yield* functionsOf(program);
  yield* Console.log(`${functions.length} functions with ${size(functions)}`);

  const instructions = new Set<number>(), known = new Set<Code>();
  const codes = { play: [] as Code[], health: [] as Code[], start: [] as Code[] };
  for (const [phase, title] of PHASES) {
    const addresses = (yield* Effect.forEach(folders, (folder) => recorded(folder, phase))).flat();
    for (const address of addresses) {
      const code = functionAt(functions, address);
      if (!code) continue; // A library
      instructions.add(address);
      if (known.has(code)) continue;
      known.add(code);
      codes[phase].push(code);
    }
    yield* Console.log(`${title}: ${codes[phase].length} functions with ${size(codes[phase])}`);
  }
  const pages = (bytes: number) =>
    megabytes(new Set([...instructions].map((address) => Math.floor(address / bytes))).size * bytes);
  yield* Console.log(`Used pages of this program: ${pages(4096)} with 4 KB, ${pages(65536)} with 64 KB`);

  const used = [...codes.play, ...codes.health].map((code) => code.name);
  const withTypes = used.filter((name) => name.startsWith("_R")).length;
  const withoutTypes = used.filter((name) => name.startsWith("_ZN")).length;
  // The standard library can have a few old ones
  if (withTypes <= withoutTypes) {
    return yield* new NameError({
      message: used.length === 0
        ? "nothing of this program was recorded, is it the one that ran?"
        : `${withoutTypes} of ${used.length} names have no types, build the program with -C symbol-mangling-version=v0`,
    });
  }

  const names = new Set(yield* readable(used));
  const text = ["# The functions that run while players join, walk and leave, see README.md", ...names, ""].join("\n");
  yield* file(list, (it) => it.write(text));
  yield* Console.log(`${names.size} names are in ${list}`);
});

await Effect.runPromise(main.pipe(Effect.catch((error) =>
  Console.error(`${error._tag}: ${error.message}`).pipe(Effect.andThen(Effect.sync(() => void (process.exitCode = 1)))))));
