/**
 * Compares two states of our code, and measures with that how much the comparison finds
 */

import { Comparison, indexRust, type ParityFinding, type RustIndex } from "./compare.js";
import { findLosses, type Loss, type PortedClass } from "./losses.js";
import { makeMistakes, MISTAKES, type Mistake } from "./mutations.js";
import { findReordered } from "./order.js";
import { describe } from "./unread.js";

type Sources = Map<string, string>;

const keyOf = (it: ParityFinding) => `${it.javaPath} ${describe(it)}`;

export interface Change {
  losses: Loss[];
  /** Files with a list that has the same names in another order */
  orders: { file: string; values: string[] }[];
  findings: ParityFinding[];
  /** What is weak on its own is worth a look if a change has brought it */
  weak: ParityFinding[];
}

class State {
  readonly index: RustIndex;
  private readonly comparison: Comparison;
  readonly classes: Map<string, PortedClass>;
  readonly findings: ParityFinding[] = [];
  readonly weak: ParityFinding[] = [];
  /** `file:line` of the Rust functions that belong to a Java method */
  readonly ofMethods = new Set<string>();

  constructor(java: Sources, private readonly rust: Sources) {
    this.index = indexRust(rust, java.keys());
    this.comparison = new Comparison(java, this.index);
    this.classes = this.comparison.portedClasses();
    for (const path of java.keys()) {
      const { findings, weak, methods } = this.comparison.compareClass(path);
      this.findings.push(...findings);
      this.weak.push(...weak);
      for (const it of methods) for (const place of it.rust) this.ofMethods.add(place);
    }
  }

  since(before: State): Change {
    const known = new Set([...before.findings, ...before.weak].map(keyOf));
    const isNew = (it: ParityFinding) => !known.has(keyOf(it));
    const files = [...new Set([...before.index.ports.values()].flat())].filter((it) => this.index.facts.has(it) && this.rust.get(it) !== before.rust.get(it));
    const orders = files.map((file) => ({ file, values: findReordered(before.index.listsOf(file), this.index.listsOf(file)) })).filter((it) => it.values.length > 0);
    return { losses: findLosses(before.classes, this.classes), orders, findings: this.findings.filter(isNew), weak: this.weak.filter(isNew) };
  }
}

export const compareChange = (java: Sources, before: Sources, after: Sources) => new State(java, after).since(new State(java, before));

export interface Shares {
  all: number;
  /** Found by comparing Java with the wrong code */
  compared: number;
  /** Found by that, or by comparing the wrong code with the right one */
  changed: number;
}

/** Makes one mistake of each kind in each ported file, and counts which files stand out */
export function* measure(java: Sources, rust: Sources, seed = 1): Generator<{ mistake: Mistake; inPorts: Shares; inMethods: Shares }> {
  const right = new State(java, rust);
  const ported = new Set([...right.index.ports.values()].flat());
  const files = new Map([...rust].filter(([path]) => ported.has(path)));
  for (const mistake of Object.keys(MISTAKES) as Mistake[]) {
    const mistakes = makeMistakes(files, mistake, seed);
    const { losses, orders, findings, weak } = new State(java, new Map([...rust, ...mistakes.map((it) => [it.file, it.source] as const)])).since(right);
    const compared = new Set(findings.flatMap((it) => it.rustFiles));
    const changed = new Set([...compared, ...orders.map((it) => it.file), ...weak.flatMap((it) => it.rustFiles), ...losses.flatMap((it) => it.rust.map((place) => place.replace(/:\d+$/, "")))]);
    const count = (list: typeof mistakes): Shares => ({
      all: list.length, compared: list.filter((it) => compared.has(it.file)).length, changed: list.filter((it) => changed.has(it.file)).length,
    });
    yield { mistake, inPorts: count(mistakes), inMethods: count(mistakes.filter((it) => right.ofMethods.has(`${it.item.file}:${it.item.line}`))) };
  }
}
