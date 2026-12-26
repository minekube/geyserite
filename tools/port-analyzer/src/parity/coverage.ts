/**
 * What has shown that the port of a class works, in `data/coverage.json` and `data/oracle.json`
 *
 * The levels go from strong to weak. `real client`: seen in the Bedrock app. `compared`: the same scene through
 * Java Geyser. `live` and `servers`: our client plays against Paper, with and without a proxy. `unit`: only tests
 * of the code itself. An empty list: nobody has seen it run. A class that isn't listed was never looked at.
 *
 * `tools/java-oracle` runs classes of Geyser itself and compares what they return. It writes `oracle.json`.
 */

import { basename, join } from "path";
import { Effect } from "effect";

const LEVELS = ["real client", "compared", "live", "servers", "unit"] as const;
export const NOTHING = "only read";

export class Coverage {
  constructor(private readonly classes: Record<string, string[]>) {
    for (const [name, levels] of Object.entries(classes)) {
      const unknown = levels.find((it) => !LEVELS.some((level) => it === level || it === `${level}, partly`));
      if (unknown) throw new Error(`${name} has the unknown level ${unknown}`);
    }
  }

  /** Every level that a class has, as `live` or `live, partly` */
  levelsOf(javaPath: string): string[] {
    return this.classes[basename(javaPath, ".java")] ?? [];
  }

  /** The strongest level, or null for a class that isn't listed */
  proofOf(javaPath: string): string | null {
    const levels = this.classes[basename(javaPath, ".java")];
    if (!levels) return null;
    const rank = (it: string) => LEVELS.findIndex((level) => it.startsWith(level)) + (it.endsWith("partly") ? 0.5 : 0);
    return [...levels].sort((a, b) => rank(a) - rank(b))[0] ?? NOTHING;
  }

  /** Classes that Java doesn't have any more */
  unknown(javaPaths: Iterable<string>): string[] {
    const names = new Set([...javaPaths].map((it) => basename(it, ".java")));
    return Object.keys(this.classes).filter((it) => !names.has(it));
  }
}

/** People write the first, a tool the second. A class has the levels of both, the whole one if one is only partly. */
export function mergeLevels(...lists: Record<string, string[]>[]): Record<string, string[]> {
  const all: Record<string, string[]> = {};
  for (const [name, levels] of lists.flatMap((it) => Object.entries(it))) all[name] = [...new Set([...(all[name] ?? []), ...levels])];
  return Object.fromEntries(Object.entries(all).map(([name, levels]) => [name, levels.filter((it) => !levels.includes(it.replace(/, partly$/, "")) || !it.endsWith(", partly"))]));
}

const readLevels = async (name: string): Promise<Record<string, string[]> | null> => {
  const file = Bun.file(join(import.meta.dir, "../../data", name));
  return (await file.exists()) ? await file.json() : null;
};

/** `scenes` is what people have seen, `oracle` what the comparison with the classes of Geyser says, if it has run */
export const readEvidence = Effect.promise(async () => {
  const [scenes, oracle] = await Promise.all([readLevels("coverage.json"), readLevels("oracle.json")]);
  return { scenes: new Coverage(scenes ?? {}), oracle: oracle && new Coverage(oracle), all: new Coverage(mergeLevels(scenes ?? {}, oracle ?? {})) };
});

export const readCoverage = Effect.map(readEvidence, (it) => it.all);
