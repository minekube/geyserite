/**
 * Generate the v1001 SoundEvent wire-name table from the bundled Cloudburst source.
 *
 * This deliberately interprets Cloudburst's TypeMap builder operations instead of assuming
 * enum declaration order: insertions, replacements, removals, and shifts make those differ.
 */
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";

const root = resolve(import.meta.dir, "..");
const codecRoot = join(
  root,
  "upstream/CloudburstMC/Protocol/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock",
);

const enumSource = await readFile(join(codecRoot, "data/SoundEvent.java"), "utf8");
const serializeNames = new Map<string, string>();
for (const match of enumSource.matchAll(/^\s*([A-Z][A-Z0-9_]*)\("([^"]+)"\)/gm)) {
  serializeNames.set(match[1], match[2]);
}

const versionFiles: Array<{ version: number; path: string }> = [];
for await (const relative of new Bun.Glob("v*/Bedrock_v*.java").scan(join(codecRoot, "codec"))) {
  const match = relative.match(/^v(\d+)\/Bedrock_v\d+\.java$/);
  if (match) versionFiles.push({ version: Number(match[1]), path: relative });
}
versionFiles.sort((a, b) => a.version - b.version);

const maps = new Map<number, Map<number, string>>();
for (const { version, path } of versionFiles) {
  const source = await readFile(join(codecRoot, "codec", path), "utf8");
  const parentVersion = source.match(/class Bedrock_v\d+ extends Bedrock_v(\d+)/)?.[1];
  const declaration = source.match(
    /TypeMap<SoundEvent> SOUND_EVENTS\s*=([\s\S]*?)\.build\(\);/,
  );
  if (!declaration) {
    if (parentVersion && maps.has(Number(parentVersion))) {
      maps.set(version, new Map(maps.get(Number(parentVersion))!));
    }
    continue;
  }

  const expression = declaration[1];
  const baseVersion = expression.match(/Bedrock_v(\d+)\.SOUND_EVENTS/)?.[1];
  const map = baseVersion
    ? new Map(maps.get(Number(baseVersion)) ?? fail(`missing v${baseVersion} sound map for v${version}`))
    : new Map<number, string>();

  const operationPattern = /\.(insert|replace|remove|shift)\((\d+)(?:,\s*(?:(?:SoundEvent\.)?([A-Z][A-Z0-9_]*)|(-?\d+)))?\)/g;
  for (const operation of expression.matchAll(operationPattern)) {
    const [, kind, firstText, event, secondText] = operation;
    const first = Number(firstText);
    if (kind === "shift") {
      const amount = Number(secondText);
      const shifted = [...map.entries()]
        .filter(([id]) => id >= first)
        .sort(([left], [right]) => amount >= 0 ? right - left : left - right);
      for (const [id, value] of shifted) {
        map.delete(id);
        map.set(id + amount, value);
      }
    } else if (kind === "remove") {
      map.delete(first);
    } else if (kind === "insert") {
      if (!event) fail(`v${version}: insert(${first}) has no SoundEvent`);
      if (map.has(first)) fail(`v${version}: insert(${first}) is not empty`);
      map.set(first, event);
    } else {
      if (!event) fail(`v${version}: replace(${first}) has no SoundEvent`);
      if (!map.has(first)) fail(`v${version}: replace(${first}) is empty`);
      map.set(first, event);
    }
  }
  maps.set(version, map);
}

const v1001 = maps.get(1001) ?? fail("Cloudburst v1001 did not define SOUND_EVENTS");
const maxId = Math.max(...v1001.keys());
const output: Array<string | null> = Array(maxId + 1).fill(null);
for (const [id, event] of v1001) {
  output[id] = serializeNames.get(event) ?? fail(`SoundEvent.${event} has no serialize name`);
}

const outputPath = join(root, "resources/bedrock/sound_events.26_30.json");
await mkdir(dirname(outputPath), { recursive: true });
await writeFile(outputPath, `${JSON.stringify(output, null, 2)}\n`);
console.log(`wrote ${output.length} v1001 sound slots to ${outputPath}`);

function fail(message: string): never {
  throw new Error(message);
}
