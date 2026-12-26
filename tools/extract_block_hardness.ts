/**
 * Extract per-block destroy time / correct-tool-for-drops / push reaction / block-registry-ID data
 * from the pinned Geyser upstream's Blocks.java, and write it as resources/mappings/block_hardness.json.
 *
 * Blocks.java has no machine-readable equivalent (it is a 1000+-entry hand-written static
 * registration file), so this reads it directly rather than guessing values. javaId is each
 * block's 0-indexed declaration order, which Blocks.java's own `register()` helper assigns as
 * the block's registry ID (`block.setJavaId(BlockRegistries.JAVA_BLOCKS.get().size())`) -
 * confirmed by reading that method, not assumed.
 *
 * Usage: bun tools/extract_block_hardness.ts [directory with the upstream repositories] [output file]
 */
import { readFile, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dir, "..");
const [upstream = join(root, "upstream"), output] = process.argv.slice(2);
const blocksJavaPath = join(
  upstream,
  "GeyserMC/Geyser/core/src/main/java/org/geysermc/geyser/level/block/Blocks.java",
);

const source = await readFile(blocksJavaPath, "utf8");

type Entry = { javaId: number; destroyTime: number; requiresCorrectTool: boolean; pushReaction?: string };
const entries: Record<string, Entry> = {};

// `Blocks.java`'s private `register(T block)` helper assigns `block.javaId =
// BlockRegistries.JAVA_BLOCKS.get().size()` - i.e. the 0-indexed declaration order below IS
// the block (not block-state) registry ID Java uses for `Block.is(session, HolderSet)` tag
// membership checks. Confirmed by reading that exact method, not assumed.
let nextJavaId = 0;

// Find every `register(` call, then walk forward tracking paren depth to find its matching
// close paren - this correctly handles multi-line statements and nested calls (e.g.
// `.pushReaction(PistonBehavior.DESTROY)`).
const registerRe = /\bregister\(/g;
let match: RegExpExecArray | null;
let count = 0;
while ((match = registerRe.exec(source)) !== null) {
  const start = match.index + match[0].length; // position right after "register("
  let depth = 1;
  let j = start;
  while (j < source.length && depth > 0) {
    if (source[j] === "(") depth++;
    else if (source[j] === ")") depth--;
    j++;
  }
  if (depth !== 0) continue; // unbalanced, skip (shouldn't happen)
  const statement = source.slice(start, j - 1);

  // First string literal in the statement is the java identifier.
  const idMatch = statement.match(/"((?:[^"\\]|\\.)*)"/);
  if (!idMatch) continue; // not a `register(new Block("id", ...))` call
  const identifier = idMatch[1];

  const javaId = nextJavaId++;
  if (identifier in entries) continue;

  const destroyTimeMatch = statement.match(/\.destroyTime\(\s*(-?[0-9]+(?:\.[0-9]+)?)f?\s*\)/);
  // Java's `Block.Builder.destroyTime` field is a primitive float with no explicit
  // initializer - its default is 0.0 (instant break) when `.destroyTime(...)` is never called.
  const destroyTime = destroyTimeMatch ? parseFloat(destroyTimeMatch[1]) : 0.0;
  const requiresCorrectTool = /\.requiresCorrectToolForDrops\(\)/.test(statement);

  // Left out where the block keeps the builder's default, PUSH_PULL.
  const pushReaction = statement.match(/\.pushReaction\(PistonBehavior\.(\w+)\)/)?.[1];

  entries[identifier] = { javaId, destroyTime, requiresCorrectTool, pushReaction };
  count++;
}

console.error(`Extracted ${count} block entries`);

const outputPath = output ?? join(root, "resources/mappings/block_hardness.json");
await writeFile(outputPath, `${JSON.stringify(entries, null, 2)}\n`);
console.error(`Wrote ${outputPath}`);
