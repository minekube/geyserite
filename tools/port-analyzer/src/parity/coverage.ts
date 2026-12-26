/**
 * What has shown that the port of a class works, in `data/coverage.json`
 *
 * The levels go from strong to weak. `real client`: seen in the Bedrock app. `compared`: the same scene through
 * Java Geyser. `live` and `servers`: our client plays against Paper, with and without a proxy. `unit`: only tests
 * of the code itself. An empty list: nobody has seen it run. A class that isn't listed was never looked at.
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

export const readCoverage = Effect.promise(async () => new Coverage(await Bun.file(join(import.meta.dir, "../../data/coverage.json")).json()));
