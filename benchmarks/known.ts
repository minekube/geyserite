// Why scenarios fail with a proxy, as somebody has found out by looking at it. The scenarios were written for Geyserite, so a
// failure of another proxy is not its fault before that. outcomes.ts explains the verdicts.
import type { Verdict } from "./outcomes.ts"

interface Known {
  readonly scenes: ReadonlyArray<string>
  readonly systems: ReadonlyArray<string>
  /** What the scenario says. With another problem, somebody has to look again. */
  readonly problem: RegExp
  readonly verdict: Exclude<Verdict, "unknown">
  readonly why: string
}

export const KNOWN: ReadonlyArray<Known> = []
