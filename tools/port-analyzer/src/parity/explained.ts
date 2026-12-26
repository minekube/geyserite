/**
 * The differences that somebody has looked at, with the reason why they are none
 *
 * They are in `data/explained.json`. A reason is about what Java does and where Rust does it. It counts for
 * the fields that are given: a class, one of its members, a kind of fact, or a single value.
 * With `gap` it says the opposite: this is missing in Rust. The checks fail until it is ported.
 */

import { basename } from "path";
import type { FactKind } from "./java-facts.js";
import type { ParityFinding } from "./compare.js";

export interface Explanation {
  /** Name of the Java class, or of several */
  class: string | string[];
  member?: string;
  kind?: FactKind;
  /** The value, or several of them */
  value?: string | string[];
  reason: string;
  gap?: true;
}

const asList = (it: string | string[] | undefined) => (it === undefined ? null : [it].flat());

export class Explanations {
  private readonly used = new Set<Explanation>();
  private readonly byClass = new Map<string, Explanation[]>();

  constructor(private readonly all: Explanation[]) {
    for (const it of all) {
      if (!it.reason?.trim()) throw new Error(`An explanation for ${it.class} has no reason`);
      for (const name of [it.class].flat()) this.byClass.set(name, [...(this.byClass.get(name) ?? []), it]);
    }
  }

  find(finding: ParityFinding): Explanation | null {
    const found = this.byClass.get(basename(finding.javaPath, ".java"))?.find((it) =>
      (!it.member || it.member === finding.member) && (!it.kind || it.kind === finding.kind) &&
      (asList(it.value)?.includes(finding.value) ?? true));
    if (found) this.used.add(found);
    return found ?? null;
  }

  /** Those that explain nothing any more, as the code or Java has changed */
  unused(): Explanation[] {
    return this.all.filter((it) => !this.used.has(it));
  }
}
