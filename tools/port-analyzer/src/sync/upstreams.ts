/**
 * The upstream repositories, which part of them counts, and which commit of them a Geyser commit needs
 */

import { Effect } from "effect";
import { OUT_OF_SCOPE } from "../config.js";
import { git, GitError, listFiles } from "../git.js";

export interface Upstream {
  name: string;
  /** From the root of this repository */
  path: string;
  /** The entry in `gradle/libs.versions.toml` that says which build Geyser uses */
  version?: string;
  /** The path of the submodule in Geyser */
  submodule?: string;
  /** The Java sources that count */
  sources?: RegExp;
}

export const GEYSER: Upstream = { name: "Geyser", path: "upstream/GeyserMC/Geyser", sources: /^(?:core|api|common|ap|bootstrap)\/.*\.java$/ };

/** In the order in which their changes have to be ported, Geyser comes after all of them */
export const DEPENDENCIES: Upstream[] = [
  { name: "math", path: "upstream/CloudburstMC/math", version: "math", sources: /\/src\/main\/java\/.*\.java$/ },
  {
    name: "adventure", path: "upstream/KyoriPowered/adventure", version: "adventure",
    sources: /^(?:api|key|nbt|text-serializer-(?:gson|json|legacy|plain|commons))\/src\/main\/java\/.*\.java$/,
  },
  { name: "MinecraftAuth", path: "upstream/RaphiMC/MinecraftAuth", version: "minecraftauth", sources: /^src\/main\/java\/.*\.java$/ },
  { name: "MCProtocolLib", path: "upstream/GeyserMC/MCProtocolLib", version: "mcprotocollib", sources: /^protocol\/src\/main\/java\/.*\.java$/ },
  { name: "Protocol", path: "upstream/CloudburstMC/Protocol", version: "protocol-codec", sources: /\/src\/main\/java\/.*\.java$/ },
  { name: "Network", path: "upstream/CloudburstMC/Network", version: "network", sources: /^(?!codec-query|codec-rcon).*\/src\/main\/java\/.*\.java$/ },
  { name: "mappings", path: "upstream/GeyserMC/mappings", submodule: "core/src/main/resources/mappings" },
  { name: "languages", path: "upstream/GeyserMC/Geyser/core/src/main/resources/languages", submodule: "core/src/main/resources/languages" },
];

/** Entries that were called differently in older versions of Geyser */
const OLD_VERSION_NAMES: Record<string, string[]> = { network: ["raknet"] };

export type HowFound = "submodule" | "tag" | "build time" | "not found";

export interface Revision {
  name: string;
  version: string | null;
  commit: string | null;
  how: HowFound;
}

export function readVersions(toml: string): Map<string, string> {
  const versions = new Map([...toml.matchAll(/^([\w-]+)\s*=\s*"([^"]+)"/gm)].map((it) => [it[1]!, it[2]!] as const));
  // `math = { group = "...", name = "...", version = "2.0" }`
  for (const it of toml.matchAll(/^([\w-]+)\s*=\s*\{[^}\n]*\bversion\s*=\s*"([^"]+)"/gm)) if (!versions.has(it[1]!)) versions.set(it[1]!, it[2]!);
  return versions;
}

/** When a snapshot like `3.0.0-20261129.211426-8` was built, in UTC */
export function buildTime(version: string): string | null {
  const match = /-(\d{4})(\d\d)(\d\d)\.(\d\d)(\d\d)(\d\d)-\d+$/.exec(version);
  return match ? `${match[1]}-${match[2]}-${match[3]}T${match[4]}:${match[5]}:${match[6]}Z` : null;
}

const findCommit = Effect.fn("findCommit")(function* (repository: string, version: string) {
  const time = buildTime(version);
  if (time) {
    // The build server builds what was pushed right before
    const commit = yield* git(repository, "log", "--remotes=origin", `--before=${time}`, "-1", "--format=%H");
    return { commit: commit || null, how: commit ? "build time" : "not found" } as const;
  }
  for (const tag of [`v${version}`, version]) {
    const commit = yield* git(repository, "rev-parse", "--verify", "--quiet", `refs/tags/${tag}^{commit}`).pipe(Effect.orElseSucceed(() => ""));
    if (commit) return { commit, how: "tag" } as const;
  }
  return { commit: null, how: "not found" } as const;
});

/** What a commit of Geyser builds with */
export const findRevisions = Effect.fn("findRevisions")(function* (root: string, geyserCommit: string) {
  const geyser = `${root}/${GEYSER.path}`;
  const versions = readVersions(yield* git(geyser, "show", `${geyserCommit}:gradle/libs.versions.toml`));
  return yield* Effect.forEach(DEPENDENCIES, Effect.fnUntraced(function* (it): Effect.fn.Return<Revision, GitError> {
    if (it.submodule) {
      const commit = (yield* listFiles(geyser, geyserCommit, [it.submodule])).get(it.submodule) ?? null;
      return { name: it.name, version: null, commit, how: commit ? "submodule" : "not found" };
    }
    const names = [it.version!, ...(OLD_VERSION_NAMES[it.version!] ?? [])];
    const version = names.map((name) => versions.get(name)).find(Boolean) ?? null;
    if (!version) return { name: it.name, version, commit: null, how: "not found" };
    return { name: it.name, version, ...(yield* findCommit(`${root}/${it.path}`, version)) };
  }), { concurrency: 4 });
});

/** Files that only describe a package or module */
const DESCRIPTION = /\/(?:package|module)-info\.java$/;

/** Why a file needs no port, before anybody has read it */
export function outOfScope({ name, sources }: Upstream, path: string): string | null {
  if (DESCRIPTION.test(path)) return "only document a package";
  if (name !== GEYSER.name) return path.endsWith(".java") && !sources?.test(path) ? "belong to parts that Standalone doesn't use, or to tests" : null;
  const rule = OUT_OF_SCOPE.find(({ pattern }) => pattern.test(path));
  if (rule) return rule.reason;
  if (/(?:^|\/)src\/(?:test|testFixtures)\//.test(path)) return "are tests, port those of ported classes with them";
  return null;
}
