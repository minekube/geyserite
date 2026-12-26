/**
 * The files that are copied or generated from an upstream repository, and what they should contain
 */

import { mkdtemp, rm } from "fs/promises";
import { tmpdir } from "os";
import { dirname, join } from "path";
import { Data, Effect } from "effect";
import { type GitError, listFiles, readBlobs } from "../git.js";
import { DEPENDENCIES, GEYSER, type Revision } from "./upstreams.js";

export class ResourceError extends Data.TaggedError("ResourceError")<{ message: string }> {}

interface Copy {
  from: string;
  /** A file, or a directory with everything in it */
  source: string;
  target: string;
  /** What is in the directory, but not copied */
  except?: RegExp;
}

const COPIES: Copy[] = [
  // The geometries have their own rule. The text file lists a directory, as Java can't list one in a jar. Java
  // loads biome_definitions.dat into `Registries.BIOMES_NBT`, which nobody reads: clients get the stripped ones.
  { from: "Geyser", source: "core/src/main/resources/bedrock/", target: "resources/bedrock/", except: /^(?:geometries\/|(?:skull_resource_pack_files\.txt|biome_definitions\.dat)$)/ },
  { from: "Geyser", source: "core/src/main/resources/bedrock/geometries/", target: "crates/geyserite-core/resources/bedrock/geometries/" },
  { from: "Geyser", source: "core/src/main/resources/assets/geyser/icon.png", target: "resources/bedrock/skull_resource_pack/pack_icon.png" },
  { from: "Geyser", source: "core/src/main/resources/permissions.yml", target: "resources/permissions.yml" },
  { from: "mappings", source: "", target: "resources/mappings/", except: /^(?!.*\.(?:json|nbt)$)/ },
  { from: "languages", source: "texts/", target: "resources/languages/texts/" },
  { from: "MCProtocolLib", source: "protocol/src/main/resources/", target: "crates/geyserite-core/resources/" },
];

/** Files of these directories that no upstream has, and where they are from */
const OWN_FILES: Record<string, string> = {
  "resources/bedrock/entity_properties.dat": "sent by a Bedrock server, no upstream has it",
};

interface Generator {
  script: string;
  output: string;
  needs: { from: string; paths: string[] };
}

const GEYSER_SOURCE = "core/src/main/java/org/geysermc/geyser";
const GENERATORS: Generator[] = [
  { script: "tools/extract_item_ids.ts", output: "crates/geyserite-core/src/registry/populator/item_id_order.rs", needs: { from: "Geyser", paths: [`${GEYSER_SOURCE}/item`, `${GEYSER_SOURCE}/level`] } },
  { script: "tools/extract_block_hardness.ts", output: "resources/mappings/block_hardness.json", needs: { from: "Geyser", paths: [`${GEYSER_SOURCE}/level`] } },
  { script: "tools/extract_block_states.ts", output: "resources/mappings/block_states.json", needs: { from: "Geyser", paths: [`${GEYSER_SOURCE}/item`, `${GEYSER_SOURCE}/level`] } },
  { script: "tools/generate-bedrock-sound-map.ts", output: "crates/bedrock-protocol-rs/src/packet/sound_events.rs", needs: { from: "Protocol", paths: ["bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock"] } },
];

export interface ResourceDifference {
  path: string;
  problem: "missing" | "different" | "not in upstream";
  source: string;
  /** What the file should contain, nothing if it has to go */
  content: Uint8Array | null;
}

/** How git names a file with this content */
export function blobId(content: Uint8Array): string {
  return new Bun.CryptoHasher("sha1").update(`blob ${content.length}\0`).update(content).digest("hex");
}

const readOwn = (path: string) => Effect.promise(async () => {
  const file = Bun.file(path);
  return (await file.exists()) ? await file.bytes() : null;
});

const pathOf = (name: string) => (name === GEYSER.name ? GEYSER : DEPENDENCIES.find((it) => it.name === name)!).path;

const compareCopies = Effect.fn("compareCopies")(function* (root: string, commits: Map<string, string>) {
  const differences: ResourceDifference[] = [];
  const generated = new Set(GENERATORS.map((it) => it.output));
  const expected = new Set<string>();
  for (const { from, source, target, except } of COPIES) {
    const commit = commits.get(from);
    if (!commit) return yield* new ResourceError({ message: `Don't know which commit of ${from} is needed` });
    const repository = join(root, pathOf(from));
    const files = [...(yield* listFiles(repository, commit, source ? [source] : []))]
      .map(([path, id]) => ({ path, id, name: source.endsWith("/") || !source ? path.slice(source.length) : "" }))
      .filter(({ name }) => !except?.test(name));
    if (files.length === 0) return yield* new ResourceError({ message: `${from} has no ${source} any more, tell resources.ts where it is now` });
    const changed: { path: string; id: string; source: string; problem: "missing" | "different" }[] = [];
    for (const { path, id, name } of files) {
      const own = target + name;
      expected.add(own);
      const content = yield* readOwn(join(root, own));
      if (!content || blobId(content) !== id) changed.push({ path: own, id, source: `${from}: ${path}`, problem: content ? "different" : "missing" });
    }
    const contents = yield* readBlobs(repository, changed.map((it) => it.id));
    differences.push(...changed.map((it) => ({ path: it.path, problem: it.problem, source: it.source, content: contents.get(it.id)! })));
  }
  for (const directory of new Set(COPIES.filter((it) => it.target.endsWith("/")).map((it) => it.target))) {
    const own = yield* Effect.promise(() => Array.fromAsync(new Bun.Glob("**/*").scan({ cwd: join(root, directory), dot: false })));
    for (const path of own.map((it) => directory + it)) {
      if (expected.has(path) || generated.has(path) || path in OWN_FILES || differences.some((it) => it.path === path)) continue;
      differences.push({ path, problem: "not in upstream", source: "", content: null });
    }
  }
  return differences;
});

const run = (command: string[], cwd: string) => Effect.tryPromise({
  try: async () => {
    const child = Bun.spawn(command, { cwd, stdout: "ignore", stderr: "pipe" });
    const [error, code] = await Promise.all([new Response(child.stderr).text(), child.exited]);
    if (code !== 0) throw new Error(error);
  },
  catch: (error) => new ResourceError({ message: `${command.join(" ")}: ${error}` }),
});

/** Runs the generators on the sources of the wanted commits, in a directory of their own */
const compareGenerated = Effect.fn("compareGenerated")(function* (root: string, commits: Map<string, string>) {
  const directory = yield* Effect.acquireRelease(
    Effect.promise(() => mkdtemp(join(tmpdir(), "geyserite-sync-"))),
    (it) => Effect.promise(() => rm(it, { recursive: true, force: true })),
  );
  for (const from of new Set(GENERATORS.map((it) => it.needs.from))) {
    const commit = commits.get(from);
    if (!commit) return yield* new ResourceError({ message: `Don't know which commit of ${from} is needed` });
    const repository = join(root, pathOf(from));
    const files = yield* listFiles(repository, commit, [...new Set(GENERATORS.filter((it) => it.needs.from === from).flatMap((it) => it.needs.paths))]);
    const contents = yield* readBlobs(repository, files.values());
    yield* Effect.forEach(files, ([path, id]) =>
      Effect.promise(() => Bun.write(join(directory, pathOf(from).replace(/^upstream\//, ""), path), contents.get(id)!)), { concurrency: 32 });
  }
  return yield* Effect.forEach(GENERATORS, Effect.fnUntraced(function* ({ script, output, needs }) {
    const file = join(directory, "output", output);
    yield* Effect.promise(() => Bun.$`mkdir -p ${dirname(file)}`.quiet());
    yield* run(["bun", join(root, script), directory, file], root);
    const [wanted, own] = [yield* readOwn(file), yield* readOwn(join(root, output))];
    if (!wanted) return yield* new ResourceError({ message: `${script} wrote nothing` });
    if (own && blobId(own) === blobId(wanted)) return [];
    return [{ path: output, problem: own ? "different" : "missing", source: `${needs.from}: ${script}`, content: wanted } satisfies ResourceDifference];
  }), { concurrency: 4 }).pipe(Effect.map((it) => it.flat()));
});

/** The files that aren't what the given commits have */
export const compareResources = (root: string, geyser: string, revisions: Revision[]): Effect.Effect<ResourceDifference[], GitError | ResourceError> => {
  const commits = new Map([[GEYSER.name, geyser], ...revisions.flatMap((it) => (it.commit ? [[it.name, it.commit] as const] : []))]);
  return Effect.all([compareCopies(root, commits), Effect.scoped(compareGenerated(root, commits))], { concurrency: 2 }).pipe(Effect.map((it) => it.flat()));
};

export const writeResources = (root: string, differences: ResourceDifference[]) =>
  Effect.forEach(differences, ({ path, content }) =>
    Effect.promise(async () => void (content ? await Bun.write(join(root, path), content) : await rm(join(root, path)))), { concurrency: 16, discard: true });
