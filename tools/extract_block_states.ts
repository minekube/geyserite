/**
 * Extract every block's state properties from the pinned Geyser upstream's Blocks.java and
 * write them as resources/mappings/block_states.json.
 *
 * The file is an array in declaration order, because Java numbers block states by walking the
 * blocks in that order and, inside a block, its properties with the last one changing fastest
 * (`Block.Builder.build()`). Each entry is `[identifier, [[property, [values...]], ...]]`.
 */
import { join, resolve } from "node:path";

const root = resolve(import.meta.dir, "..");
const level = join(root, "upstream/GeyserMC/Geyser/core/src/main/java/org/geysermc/geyser/level");
const read = (path: string) => Bun.file(join(level, path)).text();

/** The arguments of the call whose opening parenthesis is at `open`, split at its own commas. */
function args(source: string, open: number): { list: string[]; end: number } {
  const list: string[] = [];
  let depth = 0;
  let text = "";
  for (let i = open; i < source.length; i++) {
    const c = source[i];
    if (c === '"') {
      const close = source.indexOf('"', i + 1);
      text += source.slice(i, close + 1);
      i = close;
      continue;
    }
    if (c === "(" && depth++ === 0) continue;
    if (c === ")" && --depth === 0) {
      if (text.trim()) list.push(text.trim());
      return { list, end: i };
    }
    if (c === "," && depth === 1) {
      list.push(text.trim());
      text = "";
    } else text += c;
  }
  throw new Error(`Unclosed call at ${open}`);
}

/** The constants of a Java enum in declaration order. */
async function constants(path: string): Promise<string[]> {
  const source = await read(path);
  const body = source.slice(source.indexOf("{", source.search(/\benum\b/)) + 1);
  const names: string[] = [];
  for (let i = 0; i < body.length; ) {
    const name = body.slice(i).match(/^\s*,?\s*([A-Z_0-9]+)/);
    if (!name) break;
    names.push(name[1].toLowerCase());
    i += name[0].length;
    if (body[i] === "(") i = args(body, i).end + 1;
  }
  if (names.length === 0) throw new Error(`No constants in ${path}`);
  return names;
}

const enums: Record<string, string[]> = {
  Axis: await constants("physics/Axis.java"),
  Direction: await constants("physics/Direction.java"),
  ChestType: await constants("block/property/ChestType.java"),
  FrontAndTop: await constants("block/property/FrontAndTop.java"),
};

/** `Direction.NORTH, Direction.SOUTH`, `Axis.VALUES` or string literals. */
const values = (list: string[]) =>
  list.flatMap((value) => {
    if (value.startsWith('"')) return [value.slice(1, -1)];
    const [type, name] = value.split(".");
    if (!enums[type]) throw new Error(`Unknown enum value ${value}`);
    return name === "VALUES" ? enums[type] : [name.toLowerCase()];
  });

const properties = new Map<string, { name: string; values: string[] }>();
const propertySource = await read("block/property/Properties.java");
for (const found of propertySource.matchAll(/(\w+)(?:<\w+>)? (\w+) = (\w+)\.create\(/g)) {
  const [, , constant, type] = found;
  const { list } = args(propertySource, found.index + found[0].length - 1);
  const name = list[0].slice(1, -1);
  if (type === "BooleanProperty") properties.set(constant, { name, values: ["true", "false"] });
  else if (type === "IntegerProperty") {
    const [low, high] = [Number(list[1]), Number(list[2])];
    properties.set(constant, { name, values: Array.from({ length: high - low + 1 }, (_, i) => String(low + i)) });
  } else properties.set(constant, { name, values: values(list.slice(1)) });
}

const blocks: [string, [string, string[]][]][] = [];
const source = await read("block/Blocks.java");
for (const found of source.matchAll(/= register\(/g)) {
  const { list } = args(source, found.index + found[0].length - 1);
  const statement = list.join(", ");
  const identifier = statement.match(/"([^"]*)"/)?.[1];
  if (!identifier) throw new Error(`Block without an identifier: ${statement.slice(0, 80)}`);
  const states: [string, string[]][] = [];
  for (const state of statement.matchAll(/\.(enum|boolean|int)State\(/g)) {
    const [constant, ...rest] = args(statement, state.index + state[0].length - 1).list;
    const property = properties.get(constant);
    if (!property) throw new Error(`Unknown property ${constant} of ${identifier}`);
    // An enum property may be narrowed to, or reordered as, the values a block really has.
    states.push([property.name, rest.length ? values(rest) : property.values]);
  }
  blocks.push([identifier, states]);
}

const count = blocks.reduce((sum, [, states]) => sum + states.reduce((n, [, v]) => n * v.length, 1), 0);
const output = join(root, "resources/mappings/block_states.json");
await Bun.write(output, `[\n${blocks.map((block) => JSON.stringify(block)).join(",\n")}\n]\n`);
console.error(`Wrote ${blocks.length} blocks with ${count} states to ${output}`);
