/**
 * How many mistakes the comparison of texts finds, as `bun run parity --measure` has counted it the last time
 */

import { join } from "path";
import { Effect } from "effect";
import type { Measured } from "./page.js";

const FILE = join(import.meta.dir, "../../data/measured.json");

export const readMeasured = Effect.promise(async () => ((await Bun.file(FILE).exists()) ? ((await Bun.file(FILE).json()) as Measured) : null));
export const writeMeasured = (it: Measured) => Effect.promise(() => Bun.write(FILE, `${JSON.stringify(it, null, 1)}\n`));
