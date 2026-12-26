/**
 * Reads everything that a plan needs, for `sync.ts` and `report.ts`
 */

import { Effect } from "effect";
import { readCoverage } from "../parity/coverage.js";
import { checkUpstreams, fetchUpstreams, findGeyserCommit, readExplanations, readPins, readRustSources, ROOT } from "../workspace.js";
import { readLedger } from "./ledger.js";
import { makePlan } from "./plan.js";

export interface Range {
  from: string;
  to: string;
  pins: Map<string, string>;
}

/** Without `from` it starts at our pin. Both can be `newest` or `target` as well. */
export const readRange = Effect.fn("readRange")(function* (input: { from?: string | undefined; to: string; fetch: boolean }) {
  yield* checkUpstreams;
  if (input.fetch) yield* fetchUpstreams;
  const { geyser, pins } = yield* readPins;
  const [from, to] = yield* Effect.all([findGeyserCommit(input.from ?? geyser), findGeyserCommit(input.to)]);
  return { from, to, pins } satisfies Range;
});

export const readPlan = Effect.fn("readPlan")(function* ({ from, to, pins }: Range, rustCommit?: string) {
  const [rust, ledger, explained, coverage] = yield* Effect.all([readRustSources(rustCommit), readLedger, readExplanations, readCoverage], { concurrency: 4 });
  return { plan: yield* makePlan({ root: ROOT, from, to, rust, ledger, explained, coverage, pins }), rust, ledger, explained, coverage };
});
